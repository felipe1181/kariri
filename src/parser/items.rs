//! Top-level declarations.

use super::types::starts_uppercase;
use super::Parser;
use crate::ast::{
    Access, Actor, Ai, Api, Expr, Field, Function, Item, ItemKind, Queue, Route, TypeBody, Variant,
};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::{Keyword, Symbol, TokenKind};

impl Parser {
    pub(super) fn program(&mut self) -> Result<Vec<Item>> {
        let mut items = Vec::new();
        self.skip_newlines();
        while *self.peek() != TokenKind::End {
            let position = self.position();
            let kind = self.item()?;
            self.links = 0;
            items.push(Item { position, kind });
            self.end_of_line()?;
        }
        Ok(items)
    }

    fn item(&mut self) -> Result<ItemKind> {
        if self.eat_keyword(Keyword::Fn) {
            return self.function().map(ItemKind::Function);
        }
        let start = self.position();
        let word = match self.peek() {
            TokenKind::Name(word) => word.clone(),
            _ => String::new(),
        };
        let rule = match word.as_str() {
            "type" => Self::type_item,
            "table" => Self::table,
            "ai" => Self::ai,
            "api" => Self::api,
            "queue" => Self::queue,
            "cron" => Self::cron,
            "actor" => Self::actor,
            "test" => Self::test,
            _ => {
                return Err(self.unexpected("a declaration").with_help(
                    "a file holds type, table, fn, ai, api, queue, cron, actor and test",
                ))
            }
        };
        self.advance();
        rule(self, start)
    }

    fn type_item(&mut self, _: Position) -> Result<ItemKind> {
        let name = self.expect_name("a type name")?;
        self.expect(Symbol::Assign)?;
        let has_variants =
            matches!(self.peek(), TokenKind::Name(first) if !starts_uppercase(first));
        let body = if has_variants {
            TypeBody::Variants(self.variants()?)
        } else {
            TypeBody::Alias(self.ty()?)
        };
        Ok(ItemKind::Type { name, body })
    }

    fn variants(&mut self) -> Result<Vec<Variant>> {
        let mut variants = vec![self.variant()?];
        while self.eat(Symbol::Pipe) {
            self.skip_newlines();
            variants.push(self.variant()?);
        }
        Ok(variants)
    }

    fn variant(&mut self) -> Result<Variant> {
        let name = self.expect_name("a variant")?;
        let fields = if self.at(Symbol::OpenParen) {
            self.params()?
        } else {
            Vec::new()
        };
        Ok(Variant { name, fields })
    }

    fn table(&mut self, _: Position) -> Result<ItemKind> {
        let name = self.expect_name("a table name")?;
        let fields = self.lines(Self::column)?;
        Ok(ItemKind::Table { name, fields })
    }

    fn column(&mut self) -> Result<Field> {
        let mut field = self.field()?;
        field.unique = self.eat_word("unique");
        Ok(field)
    }

    pub(super) fn function(&mut self) -> Result<Function> {
        Ok(Function {
            name: self.expect_name("a function name")?,
            params: self.params()?,
            result: self.result()?,
            body: self.block()?,
        })
    }

    fn params(&mut self) -> Result<Vec<Field>> {
        self.expect(Symbol::OpenParen)?;
        self.comma_separated(Symbol::CloseParen, Self::field)
    }

    fn result(&mut self) -> Result<Option<crate::ast::Type>> {
        if self.eat(Symbol::Arrow) {
            return self.ty().map(Some);
        }
        Ok(None)
    }

    fn ai(&mut self, start: Position) -> Result<ItemKind> {
        let name = self.expect_name("a name for the ai function")?;
        let params = self.params()?;
        let Some(result) = self.result()? else {
            return Err(self
                .unexpected("`->`")
                .with_help("an ai function always says what it returns"));
        };
        let mut settings = Vec::new();
        let mut instruction = None;
        self.lines(|p| {
            if matches!(p.peek(), TokenKind::Text(_)) && instruction.is_none() {
                instruction = Some(p.expect_text("the instruction")?);
            } else {
                settings.push(p.setting()?);
            }
            Ok(())
        })?;
        let Some(instruction) = instruction else {
            return Err(
                Diagnostic::new(start, format!("ai function `{name}` has no instruction"))
                    .with_help("write the instruction as text inside the braces"),
            );
        };
        Ok(ItemKind::Ai(Ai {
            name,
            params,
            result,
            settings,
            instruction,
        }))
    }

    fn setting(&mut self) -> Result<(String, Expr)> {
        let name = self.expect_name("a setting or the instruction")?;
        self.expect(Symbol::Colon)?;
        Ok((name, self.expression()?))
    }

    fn api(&mut self, _: Position) -> Result<ItemKind> {
        let path = self.path()?;
        let access = self.access()?;
        let routes = self.lines(Self::route)?;
        Ok(ItemKind::Api(Api {
            path,
            access,
            routes,
        }))
    }

    fn access(&mut self) -> Result<Access> {
        if self.eat_word("public") {
            return Ok(Access::Public);
        }
        if self.eat_word("auth") {
            return self.expect_name("the name of a check").map(Access::Auth);
        }
        Err(self
            .unexpected("`auth` or `public`")
            .with_help("say who can call this api: `auth name` or `public`"))
    }

    fn route(&mut self) -> Result<Route> {
        let position = self.position();
        let Some(method) = self.http_method() else {
            return Err(self.unexpected("get, post, put, patch or delete"));
        };
        self.advance();
        Ok(Route {
            position,
            method,
            path: self.path()?,
            params: self.params()?,
            result: self.result()?,
            body: self.block()?,
        })
    }

    pub(super) fn http_method(&self) -> Option<Keyword> {
        match self.peek() {
            TokenKind::Keyword(
                method @ (Keyword::Get
                | Keyword::Post
                | Keyword::Put
                | Keyword::Patch
                | Keyword::Delete),
            ) => Some(*method),
            _ => None,
        }
    }

    fn queue(&mut self, _: Position) -> Result<ItemKind> {
        let name = self.expect_name("a queue name")?;
        let params = self.params()?;
        let retry = if self.eat_word("retry") {
            Some(self.expect_integer("how many times to retry")?)
        } else {
            None
        };
        Ok(ItemKind::Queue(Queue {
            name,
            params,
            retry,
            body: self.block()?,
        }))
    }

    fn cron(&mut self, _: Position) -> Result<ItemKind> {
        let schedule = self.expect_text("a schedule, such as \"0 3 * * *\"")?;
        let body = self.block()?;
        Ok(ItemKind::Cron { schedule, body })
    }

    fn actor(&mut self, _: Position) -> Result<ItemKind> {
        let name = self.expect_name("an actor name")?;
        let mut state = Vec::new();
        let mut functions = Vec::new();
        self.lines(|p| {
            if p.eat_keyword(Keyword::Fn) {
                functions.push(p.function()?);
            } else if p.eat_keyword(Keyword::Var) {
                state.push(p.binding(true)?);
            } else {
                return Err(p.unexpected("`var` or `fn`"));
            }
            Ok(())
        })?;
        Ok(ItemKind::Actor(Actor {
            name,
            state,
            functions,
        }))
    }

    fn test(&mut self, _: Position) -> Result<ItemKind> {
        let name = self.expect_text("what the test checks, as text")?;
        let body = self.block()?;
        Ok(ItemKind::Test { name, body })
    }
}
