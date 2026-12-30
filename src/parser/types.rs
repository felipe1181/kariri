//! Types: `Int`, `Str(1..4000)`, `[T]`, `{K: V}`, `{ name: T }`, `T?`, `T!`.

use super::Parser;
use crate::ast::{Field, Limits, Type};
use crate::diagnostic::Result;
use crate::token::{Symbol, TokenKind};

impl Parser {
    pub(super) fn ty(&mut self) -> Result<Type> {
        self.nested(|p| {
            let mut ty = p.base_type()?;
            if p.eat(Symbol::Question) {
                ty = Type::Optional(Box::new(ty));
            }
            if p.eat(Symbol::Bang) {
                ty = Type::Fallible(Box::new(ty));
            }
            Ok(ty)
        })
    }

    fn base_type(&mut self) -> Result<Type> {
        if self.eat(Symbol::OpenBracket) {
            let element = self.ty()?;
            self.expect(Symbol::CloseBracket)?;
            return Ok(Type::List(Box::new(element)));
        }
        if self.eat(Symbol::OpenBrace) {
            return self.map_or_record();
        }
        if self.eat(Symbol::OpenParen) {
            return self.tuple();
        }
        self.check_type_name()?;
        let name = self.expect_name("a type")?;
        let limits = self.limits()?;
        Ok(Type::Named { name, limits })
    }

    fn tuple(&mut self) -> Result<Type> {
        let mut parts = self.comma_separated(Symbol::CloseParen, Self::ty)?;
        match parts.len() {
            0 => Err(self.unexpected("a type inside the parentheses")),
            1 => Ok(parts.remove(0)),
            _ => Ok(Type::Tuple(parts)),
        }
    }

    fn check_type_name(&self) -> Result<()> {
        match self.peek() {
            TokenKind::Name(name) if !starts_uppercase(name) => Err(self
                .unexpected("a type")
                .with_help("type names start with a capital letter")),
            _ => Ok(()),
        }
    }

    fn limits(&mut self) -> Result<Option<Limits>> {
        if !self.eat(Symbol::OpenParen) {
            return Ok(None);
        }
        let min = self.expect_integer("the smallest value")?;
        self.expect(Symbol::Range)?;
        let max = self.expect_integer("the largest value")?;
        self.expect(Symbol::CloseParen)?;
        Ok(Some(Limits { min, max }))
    }

    /// A field name starts in lower case and a type in upper case, which is
    /// what tells `{ name: Str }` from `{Str: Int}`.
    fn map_or_record(&mut self) -> Result<Type> {
        self.skip_newlines();
        let is_record = match self.peek() {
            TokenKind::Name(name) => !starts_uppercase(name),
            _ => false,
        };
        if is_record {
            let fields = self.comma_separated(Symbol::CloseBrace, Self::field)?;
            return Ok(Type::Record(fields));
        }
        let key = self.ty()?;
        self.expect(Symbol::Colon)?;
        let value = self.ty()?;
        self.expect(Symbol::CloseBrace)?;
        Ok(Type::Map(Box::new(key), Box::new(value)))
    }

    /// Reads `name: Type`, with an optional `= default`.
    pub(super) fn field(&mut self) -> Result<Field> {
        let position = self.position();
        let name = self.expect_name("a field name")?;
        self.expect(Symbol::Colon)?;
        let ty = self.ty()?;
        let default = if self.eat(Symbol::Assign) {
            Some(self.expression()?)
        } else {
            None
        };
        Ok(Field {
            position,
            name,
            ty,
            default,
            unique: false,
        })
    }
}

pub(super) fn starts_uppercase(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}
