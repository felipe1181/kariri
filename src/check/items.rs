//! Checks each kind of declaration.

use super::mismatch::mismatch;
use super::symbols::unknown;
use super::ty::Ty;
use super::{Checker, Want};
use crate::ast::{
    Access, Actor, Ai, Api, Binding, Block, Expr, ExprKind, Field, Function, Item, ItemKind, Route,
    Segment, StmtKind, TypeBody,
};

use crate::diagnostic::{Diagnostic, Position, Result};
use std::collections::BTreeSet;

const SETTINGS: &[&str] = &["model", "tools", "budget"];
const MODELS: &[&str] = &["fast", "smart"];

impl Checker<'_> {
    pub(super) fn item(&mut self, item: &Item) -> Result<()> {
        let position = item.position;
        match &item.kind {
            ItemKind::Type { body, .. } => self.type_body(body, position),
            ItemKind::Table { name, fields } => self.table(position, name, fields),
            ItemKind::Function(function) => self.function(function, position),
            ItemKind::Ai(ai) => self.ai(ai, position),
            ItemKind::Api(api) => self.api(api),
            ItemKind::Queue(queue) => {
                self.params(&queue.params)?;
                self.body(&queue.body, position, &Ty::fallible(Ty::Unit))
            }
            ItemKind::Cron { schedule, body } => {
                check_schedule(schedule, position)?;
                self.body(body, position, &Ty::fallible(Ty::Unit))
            }
            ItemKind::Actor(actor) => self.actor(actor, position),
            ItemKind::Test { body, .. } => {
                self.in_test = true;
                self.body(body, position, &Ty::fallible(Ty::Unit))
            }
        }
    }

    fn type_body(&mut self, body: &TypeBody, position: Position) -> Result<()> {
        match body {
            TypeBody::Alias(crate::ast::Type::Record(fields)) => self.fields(fields),
            TypeBody::Alias(ty) => self.symbols.resolve(ty, position).map(drop),
            TypeBody::Variants(variants) => {
                let mut names = BTreeSet::new();
                for variant in variants {
                    if !names.insert(&variant.name) {
                        let message = format!("variant `{}` appears twice", variant.name);
                        return Err(Diagnostic::new(position, message));
                    }
                    self.fields(&variant.fields)?;
                }
                Ok(())
            }
        }
    }

    fn table(&mut self, position: Position, name: &str, fields: &[Field]) -> Result<()> {
        self.fields(fields)?;
        for field in fields.iter().filter(|field| field.unique) {
            let ty = self.symbols.resolve(&field.ty, field.position)?;
            if !self.symbols.can_be_key(ty.core()) {
                let message = format!("{ty} cannot be unique");
                return Err(Diagnostic::new(field.position, message));
            }
        }
        let id = fields.iter().find(|field| field.name == "id");
        let id = id.map(|field| self.symbols.resolve(&field.ty, field.position));
        if !matches!(id, Some(Ok(Ty::Id))) {
            return Err(
                Diagnostic::new(position, format!("table `{name}` needs an id"))
                    .with_help("add the line `id: Id`"),
            );
        }
        Ok(())
    }

    /// Checks fields that nothing in the file reads as variables.
    fn fields(&mut self, fields: &[Field]) -> Result<()> {
        self.scopes.open();
        self.params(fields)?;
        self.scopes.close();
        Ok(())
    }

    /// Checks parameters and makes them visible to the body.
    fn params(&mut self, fields: &[Field]) -> Result<()> {
        for field in fields {
            let ty = self.symbols.resolve(&field.ty, field.position)?;
            if let Some(default) = &field.default {
                self.expect(default, &ty)?;
            }
            self.scopes
                .declare(field.position, &field.name, ty, false)?;
        }
        Ok(())
    }

    fn function(&mut self, function: &Function, position: Position) -> Result<()> {
        self.params(&function.params)?;
        let result = self.symbols.result(function.result.as_ref(), position)?;
        self.body(&function.body, position, &result)
    }

    /// Checks code that must end with a value of type `result`.
    fn body(&mut self, body: &Block, position: Position, result: &Ty) -> Result<()> {
        self.result = Some(result.clone());
        self.can_fail = matches!(result, Ty::Fallible(_));
        if *result.core() == Ty::Unit {
            return self.unit_body(body, position);
        }
        let found = self.block(body, Want::Value(Some(result)))?;
        if found == Ty::Unit {
            let place = body.last().map_or(position, |last| last.position);
            return Err(Diagnostic::new(
                place,
                format!("the last line must give the result, of type {result}"),
            ));
        }
        Ok(())
    }

    /// The last line may be a call whose failure is passed on, without `?`.
    fn unit_body(&mut self, body: &Block, position: Position) -> Result<()> {
        if !(self.can_fail && ends_in_call(body)) {
            return self.block(body, Want::Nothing).map(drop);
        }
        let found = self.block(body, Want::Value(None))?;
        let unit = Ty::fallible(Ty::Unit);
        let may_fail = matches!(found, Ty::Fallible(_) | Ty::Query(_));
        if may_fail && found != unit {
            let place = body.last().map_or(position, |last| last.position);
            return Err(mismatch(place, &unit, &found));
        }
        Ok(())
    }

    fn ai(&mut self, ai: &Ai, position: Position) -> Result<()> {
        self.effects.leaves_database = true;
        self.params(&ai.params)?;
        for param in self.symbols.params(&ai.params)? {
            if self.symbols.holds_secret(&param.ty) {
                return Err(Diagnostic::new(
                    position,
                    format!(
                        "`{}` holds a Secret and cannot be sent to a model",
                        param.name
                    ),
                ));
            }
        }
        for (name, value) in &ai.settings {
            match name.as_str() {
                "model" => self.model(value)?,
                "tools" => self.tools(value)?,
                "budget" => self.expect(value, &Ty::Money).map(drop)?,
                _ => {
                    let known = SETTINGS.iter().copied();
                    return Err(unknown("setting", name, value.position, known));
                }
            }
        }
        Ok(())
    }

    fn model(&mut self, value: &Expr) -> Result<()> {
        match &value.kind {
            ExprKind::Name(name) if MODELS.contains(&name.as_str()) => Ok(()),
            ExprKind::Text(_) => Ok(()),
            _ => Err(Diagnostic::new(value.position, "unknown model")
                .with_help("use `fast`, `smart` or the name of a model as text")),
        }
    }

    fn tools(&mut self, value: &Expr) -> Result<()> {
        let ExprKind::List(tools) = &value.kind else {
            return Err(Diagnostic::new(
                value.position,
                "expected a list of functions",
            ));
        };
        for tool in tools {
            let is_known = match &tool.kind {
                ExprKind::Name(name) => self.symbols.functions.contains_key(name.as_str()),
                ExprKind::Field { value, name, .. } => {
                    matches!(&value.kind, ExprKind::Name(table) if self.symbols.is_table(table))
                        && matches!(name.as_str(), "find" | "insert")
                }
                _ => false,
            };
            if !is_known {
                return Err(
                    Diagnostic::new(tool.position, "this is not a tool").with_help(
                        "a tool is a function of this file, or `find` or `insert` of a table",
                    ),
                );
            }
        }
        Ok(())
    }

    fn api(&mut self, api: &Api) -> Result<()> {
        for route in &api.routes {
            self.scopes.open();
            if let Access::Auth(check) = &api.access {
                if let Some(caller) = self.symbols.mocks.get(check.as_str()) {
                    self.scopes
                        .declare(route.position, check, caller.clone(), false)?;
                }
            }
            self.scopes.open();
            self.route(api, route)?;
            self.scopes.close();
            self.scopes.close();
        }
        Ok(())
    }

    fn route(&mut self, api: &Api, route: &Route) -> Result<()> {
        for segment in api.path.iter().chain(&route.path) {
            let Segment::Param(name) = segment else {
                continue;
            };
            if !route.params.iter().any(|param| param.name == *name) {
                return Err(Diagnostic::new(
                    route.position,
                    format!("the path has `:{name}`, but the parameters do not"),
                )
                .with_help(format!("add it to the parameters, as in `({name}: Id)`")));
            }
        }
        self.params(&route.params)?;
        let result = self.symbols.result(route.result.as_ref(), route.position)?;
        if self.symbols.holds_secret(&result) {
            return Err(Diagnostic::new(
                route.position,
                format!("{result} holds a Secret and cannot be sent in a response"),
            )
            .with_help("return a record with only the fields the caller needs"));
        }
        self.body(&route.body, route.position, &result)
    }

    fn actor(&mut self, actor: &Actor, position: Position) -> Result<()> {
        for Binding {
            names, ty, value, ..
        } in &actor.state
        {
            self.bind(position, names, ty.as_ref(), value, true)?;
        }
        for function in &actor.functions {
            self.scopes.open();
            self.function(function, position)?;
            self.scopes.close();
        }
        Ok(())
    }
}

/// A schedule has minute, hour, day, month and day of the week.
fn check_schedule(schedule: &str, position: Position) -> Result<()> {
    let is_part = |part: &str| {
        part.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '*' | '/' | ',' | '-'))
    };
    let parts: Vec<&str> = schedule.split_whitespace().collect();
    if parts.len() == 5 && parts.into_iter().all(is_part) {
        return Ok(());
    }
    Err(Diagnostic::new(position, "this is not a cron schedule")
        .with_help("write minute, hour, day, month and weekday, as in \"0 3 * * *\""))
}

/// Whether the block ends in a call, whose failure can be passed on.
fn ends_in_call(block: &Block) -> bool {
    let last = block.last().map(|last| &last.kind);
    matches!(last, Some(StmtKind::Expr(expr)) if matches!(expr.kind, ExprKind::Call { .. } | ExprKind::Atomic(_)))
}
