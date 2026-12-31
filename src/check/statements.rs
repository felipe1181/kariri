//! Checks blocks and the statements in them.

use super::mismatch::mismatch;
use super::operators::{arithmetic, wrong_operands};
use super::ty::Ty;
use super::{Checker, Want};
use crate::ast::{Binding, Block, Expr, ExprKind, Stmt, StmtKind, Type};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::Symbol;

impl Checker<'_> {
    /// Checks a block. Its value is the one of the last line.
    pub(super) fn block(&mut self, block: &Block, want: Want) -> Result<Ty> {
        self.scopes.open();
        let mut result = Ty::Unit;
        for (at, statement) in block.iter().enumerate() {
            if result == Ty::Never {
                return Err(Diagnostic::new(statement.position, "this line never runs"));
            }
            let is_last = at + 1 == block.len();
            result = match (&statement.kind, want) {
                (StmtKind::Expr(expr), Want::Value(Some(ty))) if is_last => {
                    self.expect(expr, ty)?
                }
                (StmtKind::Expr(expr), Want::Value(None)) if is_last => self.value(expr, None)?,
                _ => self.statement(statement)?,
            };
        }
        self.scopes.close();
        Ok(result)
    }

    /// Gives `Never` if the code after the statement cannot run.
    fn statement(&mut self, statement: &Stmt) -> Result<Ty> {
        let position = statement.position;
        match &statement.kind {
            StmtKind::Bind(Binding {
                mutable,
                names,
                ty,
                value,
            }) => {
                self.bind(position, names, ty.as_ref(), value, *mutable)?;
            }
            StmtKind::Assign {
                target,
                operator,
                value,
            } => {
                self.assign(target, *operator, value)?;
            }
            StmtKind::Return(value) => {
                self.return_value(position, value.as_ref())?;
                return Ok(Ty::Never);
            }
            StmtKind::Jump(_) if self.in_loop => return Ok(Ty::Never),
            StmtKind::Jump(keyword) => {
                let message = format!("`{}` works only inside a loop", keyword.text());
                return Err(Diagnostic::new(position, message));
            }
            StmtKind::For {
                names,
                values,
                body,
            } => self.for_loop(names, values, body)?,
            StmtKind::While { condition, body } => {
                self.scopes.open();
                self.condition(condition)?;
                self.loop_body(body)?;
                self.scopes.close();
            }
            StmtKind::Assert(condition) => self.condition(condition)?,
            StmtKind::Mock { name, value } => self.mock(position, name, value)?,
            StmtKind::Expr(expr) => return self.discard(expr),
        }
        Ok(Ty::Unit)
    }

    /// Checks an expression whose value nobody uses.
    pub(super) fn discard(&mut self, expr: &Expr) -> Result<Ty> {
        match self.expression(expr, Want::Nothing)? {
            Ty::Never => Ok(Ty::Never),
            Ty::Fallible(_) | Ty::Query(_) => Err(Diagnostic::new(
                expr.position,
                "this failure would be lost",
            )
            .with_help("add `?` to hand it to the caller, or `.ok()` in a `let` to ignore it")),
            _ => Ok(Ty::Unit),
        }
    }

    pub(super) fn bind(
        &mut self,
        position: Position,
        names: &[String],
        ty: Option<&Type>,
        value: &Expr,
        mutable: bool,
    ) -> Result<()> {
        let ty = match ty {
            Some(ty) => {
                let ty = self.symbols.resolve(ty, position)?;
                self.expect(value, &ty)?;
                ty
            }
            None => self.value(value, None)?,
        };
        if ty.is_incomplete() {
            return Err(
                Diagnostic::new(position, "the type of this value is not known")
                    .with_help("write it, as in `var names: [Str] = []`"),
            );
        }
        self.declare_all(position, names, &ty, mutable)
    }

    /// Declares one name, or one for each part of a tuple.
    pub(super) fn declare_all(
        &mut self,
        position: Position,
        names: &[String],
        ty: &Ty,
        mutable: bool,
    ) -> Result<()> {
        let parts = match (names, ty) {
            ([_], _) => std::slice::from_ref(ty),
            (_, Ty::Tuple(parts)) if parts.len() == names.len() => parts,
            _ => {
                let message = format!("{ty} does not have {} parts", names.len());
                return Err(Diagnostic::new(position, message));
            }
        };
        for (name, part) in names.iter().zip(parts) {
            if name != "_" {
                self.scopes.declare(position, name, part.clone(), mutable)?;
            }
        }
        Ok(())
    }

    fn assign(&mut self, target: &Expr, operator: Symbol, value: &Expr) -> Result<()> {
        let ty = self.place(target, operator != Symbol::Assign)?;
        let operator = match operator {
            Symbol::PlusAssign => Symbol::Plus,
            Symbol::MinusAssign => Symbol::Minus,
            Symbol::StarAssign => Symbol::Star,
            Symbol::SlashAssign => Symbol::Slash,
            _ => return self.expect(value, &ty).map(drop),
        };
        let right = self.value(value, Some(&ty))?;
        self.complete(value, &ty);
        let result = arithmetic(operator, &ty, &right)
            .ok_or_else(|| wrong_operands(target.position, operator, &ty, &right))?;
        if !result.fits(&ty) {
            return Err(mismatch(value.position, &ty, &result));
        }
        Ok(())
    }

    /// Checks something that is about to change and gives its type. An entry of
    /// a map can be created, but reading it first may find nothing.
    fn place(&mut self, target: &Expr, reads: bool) -> Result<Ty> {
        let ty = self.place_type(target, reads)?;
        self.facts.set_type(target.id, &ty);
        Ok(ty)
    }

    fn place_type(&mut self, target: &Expr, reads: bool) -> Result<Ty> {
        match &target.kind {
            ExprKind::Name(name) => {
                self.scopes.check_mutable(target.position, name)?;
                self.value(target, None)
            }
            ExprKind::Field { value, name, .. } => {
                let owner = self.place(value, true)?;
                if matches!(&owner, Ty::Named(name) if self.symbols.is_table(name)) {
                    return Err(Diagnostic::new(
                        target.position,
                        "a row changes only through the database",
                    )
                    .with_help(format!("use `row.update({name}: value)?`")));
                }
                self.field(target.position, &owner, name)
            }
            ExprKind::Index { value, index } => match self.place(value, true)? {
                Ty::Map(key, value) => {
                    self.expect(index, &key)?;
                    Ok(if reads { Ty::optional(*value) } else { *value })
                }
                list => self.index(target.position, &list, index),
            },
            _ => Err(cannot_change(target.position)),
        }
    }

    /// Checks that a method may change the list or map it is called on.
    pub(super) fn check_can_change(&self, receiver: &Expr) -> Result<()> {
        match &receiver.kind {
            ExprKind::Name(name) => self.scopes.check_mutable(receiver.position, name),
            ExprKind::Field { value, .. } | ExprKind::Index { value, .. } => {
                self.check_can_change(value)
            }
            _ => Err(cannot_change(receiver.position)),
        }
    }

    fn return_value(&mut self, position: Position, value: Option<&Expr>) -> Result<()> {
        let Some(result) = self.result.clone() else {
            return Err(Diagnostic::new(
                position,
                "`return` cannot leave `atomic` or a function written with `=>`",
            )
            .with_help("make the last line the result"));
        };
        match value {
            Some(value) => self.expect(value, &result).map(drop),
            None if *result.core() == Ty::Unit => Ok(()),
            None => Err(mismatch(position, &result, &Ty::Unit)),
        }
    }

    fn for_loop(&mut self, names: &[String], values: &Expr, body: &Block) -> Result<()> {
        let item = match self.value(values, None)? {
            Ty::List(item) => *item,
            Ty::Map(key, value) => Ty::Tuple(vec![*key, *value]),
            other => {
                let list = Ty::list(Ty::Never);
                return Err(mismatch(values.position, &list, &other));
            }
        };
        self.scopes.open();
        self.declare_all(values.position, names, &item, false)?;
        self.loop_body(body)?;
        self.scopes.close();
        Ok(())
    }

    fn loop_body(&mut self, body: &Block) -> Result<()> {
        let outer = std::mem::replace(&mut self.in_loop, true);
        self.block(body, Want::Nothing)?;
        self.in_loop = outer;
        Ok(())
    }

    fn mock(&mut self, position: Position, name: &str, value: &Expr) -> Result<()> {
        if !self.in_test {
            return Err(Diagnostic::new(position, "`mock` exists only in tests"));
        }
        let Some(ty) = self.symbols.mocks.get(name) else {
            return Err(
                Diagnostic::new(position, format!("`{name}` cannot be replaced"))
                    .with_help("only ai functions and the checks named by `auth` can"),
            );
        };
        self.expect(value, ty).map(drop)
    }
}

fn cannot_change(position: Position) -> Diagnostic {
    Diagnostic::new(position, "this value cannot change").with_help("put it in a `var` first")
}
