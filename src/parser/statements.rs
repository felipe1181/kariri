//! Statements, one per line.

use super::Parser;
use crate::ast::{Binding, Block, Expr, ExprKind, Stmt, StmtKind};
use crate::diagnostic::{Diagnostic, Result};
use crate::token::{Keyword, Symbol, TokenKind};

const ASSIGNMENTS: &[Symbol] = &[
    Symbol::Assign,
    Symbol::PlusAssign,
    Symbol::MinusAssign,
    Symbol::StarAssign,
    Symbol::SlashAssign,
];

impl Parser {
    pub(super) fn block(&mut self) -> Result<Block> {
        self.nested(|p| p.lines(Self::statement))
    }

    fn statement(&mut self) -> Result<Stmt> {
        let position = self.position();
        let TokenKind::Keyword(keyword) = *self.peek() else {
            return self.expression_or_assignment();
        };
        let rule = match keyword {
            Keyword::Let => |p: &mut Self| p.binding(false).map(StmtKind::Bind),
            Keyword::Var => |p: &mut Self| p.binding(true).map(StmtKind::Bind),
            Keyword::Break => |_: &mut Self| Ok(StmtKind::Jump(Keyword::Break)),
            Keyword::Continue => |_: &mut Self| Ok(StmtKind::Jump(Keyword::Continue)),
            Keyword::Return => Self::return_statement,
            Keyword::For => Self::for_loop,
            Keyword::While => Self::while_loop,
            Keyword::Assert => |p: &mut Self| p.expression().map(StmtKind::Assert),
            Keyword::Mock => Self::mock,
            _ => return self.expression_or_assignment(),
        };
        self.advance();
        let kind = rule(self)?;
        Ok(Stmt { position, kind })
    }

    /// Reads what follows `let` or `var`.
    pub(super) fn binding(&mut self, mutable: bool) -> Result<Binding> {
        let names = self.names()?;
        let ty = if self.eat(Symbol::Colon) {
            Some(self.ty()?)
        } else {
            None
        };
        self.expect(Symbol::Assign)?;
        self.skip_newlines();
        Ok(Binding {
            mutable,
            names,
            ty,
            value: self.expression()?,
        })
    }

    fn return_statement(&mut self) -> Result<StmtKind> {
        let is_empty = *self.peek() == TokenKind::Newline || self.at(Symbol::CloseBrace);
        if is_empty {
            return Ok(StmtKind::Return(None));
        }
        Ok(StmtKind::Return(Some(self.expression()?)))
    }

    fn for_loop(&mut self) -> Result<StmtKind> {
        let names = self.names()?;
        if !self.eat_keyword(Keyword::In) {
            return Err(self.unexpected("`in`"));
        }
        Ok(StmtKind::For {
            names,
            values: self.expression()?,
            body: self.block()?,
        })
    }

    fn while_loop(&mut self) -> Result<StmtKind> {
        Ok(StmtKind::While {
            condition: self.expression()?,
            body: self.block()?,
        })
    }

    fn mock(&mut self) -> Result<StmtKind> {
        let name = self.expect_name("the ai function to replace")?;
        self.expect(Symbol::FatArrow)?;
        Ok(StmtKind::Mock {
            name,
            value: self.expression()?,
        })
    }

    fn expression_or_assignment(&mut self) -> Result<Stmt> {
        let position = self.position();
        let target = self.expression()?;
        let Some(operator) = ASSIGNMENTS.iter().copied().find(|s| self.at(*s)) else {
            let kind = StmtKind::Expr(target);
            return Ok(Stmt { position, kind });
        };
        if !can_be_assigned(&target) {
            return Err(Diagnostic::new(position, "this cannot be assigned to")
                .with_help("assign to a variable, a field or an item, as in `list[0] = 1`"));
        }
        self.advance();
        self.skip_newlines();
        let value = self.expression()?;
        let kind = StmtKind::Assign {
            target,
            operator,
            value,
        };
        Ok(Stmt { position, kind })
    }
}

fn can_be_assigned(target: &Expr) -> bool {
    match &target.kind {
        ExprKind::Name(_) => true,
        ExprKind::Index { value, .. }
        | ExprKind::Field {
            value, safe: false, ..
        } => can_be_assigned(value),
        _ => false,
    }
}
