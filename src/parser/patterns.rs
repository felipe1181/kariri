//! Patterns, used by `match` and `is`.

use super::Parser;
use crate::ast::Pattern;
use crate::diagnostic::Result;
use crate::token::{Symbol, TokenKind};

impl Parser {
    pub(super) fn pattern(&mut self) -> Result<Pattern> {
        self.nested(|p| {
            let TokenKind::Name(name) = p.peek().clone() else {
                return p.literal_pattern();
            };
            p.advance();
            if name == "_" {
                return Ok(Pattern::Any);
            }
            let inner = if p.eat(Symbol::OpenParen) {
                p.comma_separated(Symbol::CloseParen, Self::pattern)?
            } else {
                Vec::new()
            };
            Ok(Pattern::Name { name, inner })
        })
    }

    fn literal_pattern(&mut self) -> Result<Pattern> {
        match self.literal() {
            Some(literal) => Ok(Pattern::Literal(Box::new(literal))),
            None => Err(self.unexpected("a pattern")),
        }
    }
}
