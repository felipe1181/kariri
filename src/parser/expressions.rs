//! Expressions.

use super::Parser;
use crate::ast::{Argument, Expr, ExprId, ExprKind, Pattern};
use crate::diagnostic::{Position, Result};
use crate::token::{Keyword, Symbol, TokenKind};

/// Binding strength of each binary operator. Higher binds tighter.
const fn strength(symbol: Symbol) -> Option<u8> {
    match symbol {
        Symbol::Or => Some(1),
        Symbol::And => Some(2),
        Symbol::Equal
        | Symbol::NotEqual
        | Symbol::Less
        | Symbol::Greater
        | Symbol::LessEqual
        | Symbol::GreaterEqual => Some(COMPARISON),
        Symbol::Range => Some(4),
        Symbol::Plus | Symbol::Minus => Some(5),
        Symbol::Star | Symbol::Slash | Symbol::Percent => Some(6),
        _ => None,
    }
}

const COMPARISON: u8 = 3;

impl Parser {
    /// Builds an expression with a number that no other one has.
    fn numbered(&mut self, position: Position, kind: ExprKind) -> Expr {
        let id = ExprId(self.expressions);
        self.expressions += 1;
        Expr { id, position, kind }
    }

    pub(super) fn expression(&mut self) -> Result<Expr> {
        self.nested(|p| p.binary(0))
    }

    /// Reads operators that bind tighter than `outer`.
    fn binary(&mut self, outer: u8) -> Result<Expr> {
        let mut left = self.unary()?;
        loop {
            let position = left.position;
            if outer < COMPARISON && self.eat_keyword(Keyword::Is) {
                self.link()?;
                let kind = ExprKind::Is {
                    value: Box::new(left),
                    pattern: self.pattern()?,
                };
                left = self.numbered(position, kind);
                continue;
            }
            let TokenKind::Symbol(operator) = *self.peek() else {
                return Ok(left);
            };
            let Some(strength) = strength(operator).filter(|s| *s > outer) else {
                return Ok(left);
            };
            self.link()?;
            self.advance();
            self.skip_newlines();
            let kind = ExprKind::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(self.binary(strength)?),
            };
            left = self.numbered(position, kind);
        }
    }

    fn unary(&mut self) -> Result<Expr> {
        let position = self.position();
        let operator = if self.at(Symbol::Minus) {
            Symbol::Minus
        } else if self.at(Symbol::Bang) {
            Symbol::Bang
        } else {
            return self.postfix();
        };
        self.advance();
        let value = Box::new(self.nested(Self::unary)?);
        let kind = ExprKind::Unary { operator, value };
        Ok(self.numbered(position, kind))
    }

    fn postfix(&mut self) -> Result<Expr> {
        let mut expr = self.primary()?;
        loop {
            self.join_method_line();
            let TokenKind::Symbol(symbol) = *self.peek() else {
                return Ok(expr);
            };
            let position = expr.position;
            let value = Box::new(expr);
            let kind = match symbol {
                Symbol::OpenParen => ExprKind::Call {
                    callee: value,
                    args: self.arguments()?,
                },
                Symbol::OpenBracket => ExprKind::Index {
                    value,
                    index: Box::new(self.index()?),
                },
                Symbol::Dot | Symbol::SafeDot => ExprKind::Field {
                    value,
                    name: self.member()?,
                    safe: symbol == Symbol::SafeDot,
                },
                Symbol::Question => {
                    self.advance();
                    ExprKind::Try(value)
                }
                _ => return Ok(*value),
            };
            self.link()?;
            expr = self.numbered(position, kind);
        }
    }

    /// A line that starts with a dot continues the one above it.
    fn join_method_line(&mut self) {
        let continues = *self.peek() == TokenKind::Newline
            && matches!(
                self.peek_at(1),
                TokenKind::Symbol(Symbol::Dot | Symbol::SafeDot)
            );
        if continues {
            self.advance();
        }
    }

    fn index(&mut self) -> Result<Expr> {
        self.advance();
        let index = self.expression()?;
        self.expect(Symbol::CloseBracket)?;
        Ok(index)
    }

    /// Reads the name after a dot, where keywords are ordinary names.
    fn member(&mut self) -> Result<String> {
        self.advance();
        if let TokenKind::Keyword(keyword) = *self.peek() {
            self.advance();
            return Ok(keyword.text().to_string());
        }
        self.expect_name("a field or method name")
    }

    fn arguments(&mut self) -> Result<Vec<Argument>> {
        self.expect(Symbol::OpenParen)?;
        self.comma_separated(Symbol::CloseParen, |p| {
            let is_named = matches!(p.peek(), TokenKind::Name(_))
                && *p.peek_at(1) == TokenKind::Symbol(Symbol::Colon);
            let name = if is_named {
                let name = p.expect_name("an argument name")?;
                p.expect(Symbol::Colon)?;
                Some(name)
            } else {
                None
            };
            Ok(Argument {
                name,
                value: p.expression()?,
            })
        })
    }

    fn primary(&mut self) -> Result<Expr> {
        if let Some(literal) = self.literal() {
            return Ok(literal);
        }
        let position = self.position();
        let kind = match *self.peek() {
            TokenKind::Name(_) => self.name_or_lambda()?,
            TokenKind::Symbol(Symbol::OpenParen) => self.parenthesized()?,
            TokenKind::Symbol(Symbol::OpenBracket) => {
                self.advance();
                ExprKind::List(self.comma_separated(Symbol::CloseBracket, Self::expression)?)
            }
            TokenKind::Symbol(Symbol::OpenBrace) => {
                self.advance();
                ExprKind::Map(self.comma_separated(Symbol::CloseBrace, Self::map_entry)?)
            }
            TokenKind::Keyword(Keyword::If) => self.if_expression()?,
            TokenKind::Keyword(Keyword::Atomic) => {
                self.advance();
                ExprKind::Atomic(self.block()?)
            }
            TokenKind::Keyword(Keyword::Match) => self.match_expression()?,
            _ => self.request()?,
        };
        Ok(self.numbered(position, kind))
    }

    /// Consumes a literal if one comes next.
    pub(super) fn literal(&mut self) -> Option<Expr> {
        let position = self.position();
        let mut kind = match self.peek() {
            TokenKind::Integer(digits) => ExprKind::Integer(digits.clone()),
            TokenKind::Decimal(digits) => ExprKind::Decimal(digits.clone()),
            TokenKind::Duration(text) => ExprKind::Duration(text.clone()),
            TokenKind::Text(text) => ExprKind::Text(text.clone()),
            TokenKind::Keyword(Keyword::True) => ExprKind::Bool(true),
            TokenKind::Keyword(Keyword::False) => ExprKind::Bool(false),
            TokenKind::Keyword(Keyword::None) => ExprKind::None,
            _ => return None,
        };
        self.advance();
        if let ExprKind::Integer(amount) | ExprKind::Decimal(amount) = &kind {
            let amount = amount.clone();
            if self.eat_word("usd") {
                kind = ExprKind::Money(amount);
            }
        }
        Some(self.numbered(position, kind))
    }

    fn name_or_lambda(&mut self) -> Result<ExprKind> {
        let name = self.expect_name("a name")?;
        if self.at(Symbol::FatArrow) {
            return self.lambda(vec![name]);
        }
        Ok(ExprKind::Name(name))
    }

    /// Reads `=> body` after the parameters of a lambda.
    fn lambda(&mut self, params: Vec<String>) -> Result<ExprKind> {
        self.expect(Symbol::FatArrow)?;
        let body = Box::new(self.arrow_body()?);
        Ok(ExprKind::Lambda { params, body })
    }

    /// After `=>`, a brace opens a block. A map goes in parentheses.
    fn arrow_body(&mut self) -> Result<Expr> {
        if !self.at(Symbol::OpenBrace) {
            return self.expression();
        }
        let position = self.position();
        let kind = ExprKind::Block(self.block()?);
        Ok(self.numbered(position, kind))
    }

    /// Reads a grouped expression, a tuple or the parameters of a lambda.
    fn parenthesized(&mut self) -> Result<ExprKind> {
        self.advance();
        let mut values = self.comma_separated(Symbol::CloseParen, Self::expression)?;
        if self.at(Symbol::FatArrow) {
            let params = self.lambda_params(values)?;
            return self.lambda(params);
        }
        if values.len() > 1 {
            return Ok(ExprKind::Tuple(values));
        }
        match values.pop() {
            Some(value) => Ok(value.kind),
            None => Err(self.unexpected("a value inside the parentheses")),
        }
    }

    fn lambda_params(&self, values: Vec<Expr>) -> Result<Vec<String>> {
        values
            .into_iter()
            .map(|value| match value.kind {
                ExprKind::Name(name) => Ok(name),
                _ => Err(self
                    .unexpected("a value")
                    .with_help("only names can come before `=>`")),
            })
            .collect()
    }

    fn map_entry(&mut self) -> Result<(Expr, Expr)> {
        let key = self.expression()?;
        self.expect(Symbol::Colon)?;
        Ok((key, self.expression()?))
    }

    fn if_expression(&mut self) -> Result<ExprKind> {
        self.advance();
        let condition = Box::new(self.expression()?);
        let then = self.block()?;
        self.join_else_line();
        let otherwise = if self.eat_keyword(Keyword::Else) {
            Some(Box::new(self.else_branch()?))
        } else {
            None
        };
        Ok(ExprKind::If {
            condition,
            then,
            otherwise,
        })
    }

    /// `else` can start the line below the `}`.
    fn join_else_line(&mut self) {
        let continues = *self.peek() == TokenKind::Newline
            && *self.peek_at(1) == TokenKind::Keyword(Keyword::Else);
        if continues {
            self.advance();
        }
    }

    fn else_branch(&mut self) -> Result<Expr> {
        let position = self.position();
        let kind = if *self.peek() == TokenKind::Keyword(Keyword::If) {
            self.nested(Self::if_expression)?
        } else {
            ExprKind::Block(self.block()?)
        };
        Ok(self.numbered(position, kind))
    }

    fn match_expression(&mut self) -> Result<ExprKind> {
        self.advance();
        let value = Box::new(self.expression()?);
        let arms = self.lines(Self::match_arm)?;
        Ok(ExprKind::Match { value, arms })
    }

    fn match_arm(&mut self) -> Result<(Pattern, Expr)> {
        let pattern = self.pattern()?;
        self.expect(Symbol::FatArrow)?;
        Ok((pattern, self.arrow_body()?))
    }

    fn request(&mut self) -> Result<ExprKind> {
        let Some(method) = self.http_method() else {
            return Err(self.unexpected("a value"));
        };
        self.advance();
        Ok(ExprKind::Request {
            method,
            path: self.path()?,
            args: self.arguments()?,
        })
    }
}
