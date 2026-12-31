//! Lowers blocks and the statements in them.

use super::expressions::Computed;
use super::{cannot_run_yet, mistake, Loop, Lowerer};
use crate::ast::{Binding, Block, Expr, ExprKind, Stmt, StmtKind};
use crate::diagnostic::{Position, Result};
use crate::ir::{BinaryOperator, Ending, Operand, Operation, Place, Step, Type};
use crate::token::{Keyword, Symbol};

impl<'a> Lowerer<'a> {
    /// Lowers a block and gives the value of its last line, if it has one.
    pub(super) fn block(&mut self, block: &'a Block) -> Result<Option<Operand>> {
        self.scoped(|lowerer| {
            let mut value = None;
            for statement in block {
                value = lowerer.statement(statement)?;
            }
            Ok(value)
        })
    }

    fn statement(&mut self, statement: &'a Stmt) -> Result<Option<Operand>> {
        let position = statement.position;
        self.check_size(position)?;
        match &statement.kind {
            StmtKind::Expr(expr) => return self.value(expr),
            StmtKind::Bind(binding) => self.bind(position, binding)?,
            StmtKind::Assign {
                target,
                operator,
                value,
            } => self.assign(target, *operator, value)?,
            StmtKind::Return(value) => {
                let value = match value {
                    Some(value) => self.value(value)?,
                    None => None,
                };
                self.give_back(value);
            }
            StmtKind::Jump(keyword) => self.jump(position, *keyword)?,
            StmtKind::For {
                names,
                values,
                body,
            } => self.for_loop(names, values, body)?,
            StmtKind::While { condition, body } => self.while_loop(condition, body)?,
            StmtKind::Assert(_) => return Err(cannot_run_yet(position, "`assert`")),
            StmtKind::Mock { .. } => return Err(cannot_run_yet(position, "`mock`")),
        }
        Ok(None)
    }

    fn bind(&mut self, position: Position, binding: &'a Binding) -> Result<()> {
        let [name] = binding.names.as_slice() else {
            return Err(cannot_run_yet(position, "a tuple"));
        };
        let value = self.compute(&binding.value)?;
        let Some(ty) = self.ty(binding.value.id, position)? else {
            return Err(cannot_run_yet(position, "a variable without a value"));
        };
        // Declared after its value, which can use an outer variable of this name.
        let local = self.declare(name, ty);
        if binding.mutable {
            self.mutable.insert(local);
        }
        self.store(local, value);
        Ok(())
    }

    fn assign(&mut self, target: &'a Expr, operator: Symbol, value: &'a Expr) -> Result<()> {
        let position = target.position;
        let operator = match operator {
            Symbol::Assign => None,
            Symbol::PlusAssign => Some(Symbol::Plus),
            Symbol::MinusAssign => Some(Symbol::Minus),
            Symbol::StarAssign => Some(Symbol::Star),
            Symbol::SlashAssign => Some(Symbol::Slash),
            _ => return Err(mistake(position, "this does not assign")),
        };
        let ExprKind::Name(name) = &target.kind else {
            return self.change_part(target, operator, value);
        };
        let local = self.variable(name, position)?;
        let value = match operator {
            None => self.compute(value)?,
            Some(operator) => self.binary(target, operator, value)?,
        };
        self.store(local, value);
        Ok(())
    }

    fn jump(&mut self, position: Position, keyword: Keyword) -> Result<()> {
        let Some(Loop { next, after }) = self.loops.last().copied() else {
            return Err(mistake(position, "there is no loop to leave"));
        };
        let destination = if keyword == Keyword::Break {
            after
        } else {
            next
        };
        self.builder.goto(destination);
        Ok(())
    }

    fn while_loop(&mut self, condition: &'a Expr, body: &'a Block) -> Result<()> {
        let test = self.builder.label();
        let inside = self.builder.label();
        let after = self.builder.label();
        self.builder.goto(test);
        self.builder.begin(test);
        self.loops.push(Loop { next: test, after });
        // The body can use the names that the condition finds.
        self.scoped(|lowerer| {
            lowerer.branch(condition, inside, after)?;
            lowerer.builder.begin(inside);
            lowerer.block(body)
        })?;
        self.loops.pop();
        self.builder.goto(test);
        self.builder.begin(after);
        Ok(())
    }

    /// A loop over `a..b` counts, without creating a list.
    fn for_loop(&mut self, names: &'a [String], values: &'a Expr, body: &'a Block) -> Result<()> {
        let position = values.position;
        let ExprKind::Binary {
            operator: Symbol::Range,
            left,
            right,
        } = &values.kind
        else {
            return self.for_items(names, values, body);
        };
        let first = self.compute(left)?;
        let [name] = names else {
            return Err(mistake(position, "a number does not have parts"));
        };
        self.scoped(|lowerer| {
            // The end is lowered before the name exists, because `i` in
            // `for i in 0..i` is an outer variable.
            let counter = lowerer.new_local(name, Type::Int);
            lowerer.store(counter, first);
            let end = lowerer.operand(right)?;
            let end = lowerer.settled(end, right)?;
            lowerer.name_local(name, counter);
            let counter = Operand::Local(counter);
            lowerer.count(position, counter, end, |lowerer| {
                lowerer.block(body).map(drop)
            })
        })
    }

    /// A loop over a list visits the items that it has now.
    fn for_items(&mut self, names: &'a [String], values: &'a Expr, body: &'a Block) -> Result<()> {
        let position = values.position;
        let Some(ty @ Type::List(list)) = self.ty(values.id, position)? else {
            return Err(mistake(position, "a loop needs a list"));
        };
        let [name] = names else {
            return Err(cannot_run_yet(position, "a tuple"));
        };
        let list = self.types.item(list);
        self.scoped(|lowerer| {
            let items = lowerer.compute(values)?;
            let local = lowerer.builder.local(None, ty);
            lowerer.store(local, items);
            let place = |path| Place { local, path };
            let end = Computed::Operation(Operation::Length(place(Vec::new())), None);
            let end = lowerer.keep(end, Type::Int);
            let counter = lowerer.builder.local(None, Type::Int);
            lowerer.builder.assign(counter, Operand::Int(0));
            let counter = Operand::Local(counter);
            lowerer.count(position, counter, end, |lowerer| {
                let item = lowerer.declare(name, list);
                let get = Operation::Get(place(vec![Step::Item(counter)]));
                lowerer.builder.emit(Some(item), get, Some(position));
                lowerer.block(body).map(drop)
            })
        })
    }

    /// Runs the body while the counter is below `end`.
    fn count(
        &mut self,
        position: Position,
        counter: Operand,
        end: Operand,
        body: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let test = self.builder.label();
        let inside = self.builder.label();
        let next = self.builder.label();
        let after = self.builder.label();
        self.builder.goto(test);
        self.builder.begin(test);
        let condition = self.keep(
            Computed::Operation(Operation::Binary(BinaryOperator::Less, counter, end), None),
            Type::Bool,
        );
        self.builder.end(Ending::If {
            condition,
            then: inside,
            otherwise: after,
        });
        self.builder.begin(inside);
        self.loops.push(Loop { next, after });
        body(self)?;
        self.loops.pop();
        self.builder.goto(next);
        self.builder.begin(next);
        if let Operand::Local(local) = counter {
            let add = Operation::Binary(BinaryOperator::Add, counter, Operand::Int(1));
            self.builder.emit(Some(local), add, Some(position));
        }
        self.builder.goto(test);
        self.builder.begin(after);
        Ok(())
    }
}
