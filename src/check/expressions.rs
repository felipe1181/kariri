//! Checks expressions and works out their types.

use super::mismatch::{mismatch, unwrapping};
use super::symbols::nested_tuple;
use super::ty::Ty;
use super::{Checker, Want};
use crate::ast::{Argument, Block, Expr, ExprKind, Path, StmtKind};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::{Keyword, Symbol};

/// A type, and whether a `?.` before it can skip the rest of the chain.
type Link = (Ty, bool);

impl Checker<'_> {
    /// Checks a value that must have the given type.
    pub(super) fn expect(&mut self, expr: &Expr, ty: &Ty) -> Result<Ty> {
        let found = self.value(expr, Some(ty))?;
        if found.fits(ty) {
            self.complete(expr, wanted_for(&found, ty));
            return Ok(found);
        }
        Err(mismatch(expr.position, ty, &found))
    }

    /// Checks a value. The wanted type is a hint for literals and variants.
    pub(super) fn value(&mut self, expr: &Expr, want: Option<&Ty>) -> Result<Ty> {
        self.expression(expr, Want::Value(want))
    }

    /// Keeps the type of a value such as `[]`, which only the code around it
    /// tells, in the value and in the parts that give it.
    pub(super) fn complete(&mut self, expr: &Expr, ty: &Ty) {
        let known = self.facts.ty(expr.id);
        // Code that never ends, such as a `return`, gives no value.
        let is_open = known.is_some_and(|known| *known != Ty::Never && known.is_incomplete());
        if !is_open || ty.is_incomplete() {
            return;
        }
        self.facts.set_type(expr.id, ty);
        match (&expr.kind, ty) {
            (ExprKind::List(items), Ty::List(item)) => {
                items.iter().for_each(|value| self.complete(value, item));
            }
            (ExprKind::Block(block), _) => self.complete_last(block, ty),
            (
                ExprKind::If {
                    then, otherwise, ..
                },
                _,
            ) => {
                self.complete_last(then, ty);
                if let Some(otherwise) = otherwise {
                    self.complete(otherwise, ty);
                }
            }
            (ExprKind::Match { arms, .. }, _) => {
                arms.iter().for_each(|(_, body)| self.complete(body, ty));
            }
            (ExprKind::Binary { left, right, .. }, _) => {
                self.complete(left, ty);
                self.complete(right, ty);
            }
            _ => {}
        }
    }

    fn complete_last(&mut self, block: &Block, ty: &Ty) {
        if let Some(StmtKind::Expr(last)) = block.last().map(|last| &last.kind) {
            self.complete(last, ty);
        }
    }

    pub(super) fn expression(&mut self, expr: &Expr, want: Want) -> Result<Ty> {
        match self.link(expr, want)? {
            (ty, true) => {
                let ty = Ty::optional(ty);
                self.facts.set_type(expr.id, &ty);
                Ok(ty)
            }
            (ty, false) => Ok(ty),
        }
    }

    /// Checks one step of a chain such as `a?.b.c()` and keeps its type, without
    /// the absence that an earlier `?.` adds to the whole chain.
    fn link(&mut self, expr: &Expr, want: Want) -> Result<Link> {
        let link = self.step(expr, want)?;
        self.facts.set_type(expr.id, &link.0);
        Ok(link)
    }

    fn step(&mut self, expr: &Expr, want: Want) -> Result<Link> {
        let position = expr.position;
        let hint = match want {
            Want::Value(hint) => hint,
            Want::Nothing => None,
        };
        match &expr.kind {
            ExprKind::Field { value, name, safe } => {
                let (owner, skips) = self.receiver(value, *safe)?;
                Ok((self.field(position, &owner, name)?, skips))
            }
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Name(name) => {
                    let ty = self.call_name(callee, name, args, hint)?;
                    Ok((ty, false))
                }
                ExprKind::Field { value, name, safe } => {
                    let (owner, skips) = self.receiver(value, *safe)?;
                    let ty = self.call_method(value, &owner, name, args, hint)?;
                    Ok((ty, skips))
                }
                _ => Err(Diagnostic::new(position, "this is not a function")),
            },
            ExprKind::Index { value, index } => {
                let (owner, skips) = self.link(value, Want::Value(None))?;
                Ok((self.index(position, &owner, index)?, skips))
            }
            ExprKind::Try(value) => {
                let hint = hint.map(|ty| Ty::fallible(ty.clone()));
                let (ty, skips) = self.link(value, Want::Value(hint.as_ref()))?;
                Ok((self.hand_over(position, ty)?, skips))
            }
            _ => Ok((self.whole(expr, want, hint)?, false)),
        }
    }

    /// Checks what comes before a dot.
    fn receiver(&mut self, value: &Expr, safe: bool) -> Result<Link> {
        let (ty, skips) = self.link(value, Want::Value(None))?;
        match ty {
            _ if !safe => Ok((ty, skips)),
            Ty::Optional(inner) => Ok((*inner, true)),
            Ty::Fallible(_) | Ty::Query(_) => Ok((self.hand_over(value.position, ty)?, skips)),
            _ => Err(Diagnostic::new(
                value.position,
                format!("{ty} is always present: use `.` instead of `?.`"),
            )),
        }
    }

    /// Takes the value out of `T!`, as `?` does.
    fn hand_over(&mut self, position: Position, ty: Ty) -> Result<Ty> {
        let value = match ty {
            Ty::Fallible(value) => *value,
            Ty::Query(table) => Ty::list(Ty::Named(table)),
            Ty::Optional(_) => {
                return Err(
                    Diagnostic::new(position, "`?` is for failures, and this is absent")
                        .with_help("use `.or(value)`, or `.or_fail(\"message\")?` to make it fail"),
                )
            }
            _ => {
                return Err(Diagnostic::new(
                    position,
                    format!("`?` is not needed: {ty} cannot fail"),
                ))
            }
        };
        self.require_can_fail(position)?;
        Ok(value)
    }

    pub(super) fn require_can_fail(&self, position: Position) -> Result<()> {
        if self.can_fail {
            return Ok(());
        }
        Err(
            Diagnostic::new(position, "the failure has nowhere to go from here")
                .with_help("add `!` to the result of the function, as in `-> Int!`"),
        )
    }

    /// Checks an expression that is not a step of a chain.
    fn whole(&mut self, expr: &Expr, want: Want, hint: Option<&Ty>) -> Result<Ty> {
        let position = expr.position;
        match &expr.kind {
            ExprKind::Name(name) => self.name(expr, name, hint),
            ExprKind::List(items) => self.list(items, hint),
            ExprKind::Map(entries) => self.map(position, entries, hint),
            ExprKind::Tuple(items) => self.tuple(items, hint),
            ExprKind::Unary { operator, value } => self.unary(*operator, value, hint),
            ExprKind::Is { .. }
            | ExprKind::Binary {
                operator: Symbol::And,
                ..
            } => {
                self.scopes.open();
                self.condition(expr)?;
                self.scopes.close();
                Ok(Ty::Bool)
            }
            ExprKind::Binary {
                operator,
                left,
                right,
            } => self.binary(left, *operator, right),
            ExprKind::Lambda { .. } => Err(Diagnostic::new(
                position,
                "a function written with `=>` is not a value",
            )
            .with_help("pass it to a method, as in `list.map(x => x + 1)`")),
            ExprKind::Block(block) => self.block(block, want),
            ExprKind::Atomic(block) => self.atomic(position, block, hint),
            ExprKind::If {
                condition,
                then,
                otherwise,
            } => self.if_value(condition, then, otherwise.as_deref(), want),
            ExprKind::Match { value, arms } => self.match_value(value, arms, want),
            ExprKind::Request { method, path, args } => self.request(position, *method, path, args),
            _ => literal(expr, hint),
        }
    }

    /// Checks a transaction. When two of them conflict, one runs again, so it
    /// can change nothing but the database.
    fn atomic(&mut self, position: Position, block: &Block, hint: Option<&Ty>) -> Result<Ty> {
        if self.in_atomic {
            return Err(Diagnostic::new(
                position,
                "this code is already inside `atomic`",
            ));
        }
        self.in_atomic = true;
        let can_fail = std::mem::replace(&mut self.can_fail, true);
        let result = self.result.take();
        let in_loop = std::mem::replace(&mut self.in_loop, false);
        let shared = self.scopes.start_task();
        let found = self.block(block, Want::Value(hint))?;
        self.scopes.end_task(shared);
        self.in_loop = in_loop;
        self.result = result;
        self.can_fail = can_fail;
        self.in_atomic = false;
        Ok(match found {
            Ty::Query(table) => Ty::fallible(Ty::list(Ty::Named(table))),
            _ => Ty::fallible(found),
        })
    }

    fn list(&mut self, items: &[Expr], hint: Option<&Ty>) -> Result<Ty> {
        let hint = match hint.map(Ty::core) {
            // An empty list beside this one says nothing about the items.
            Some(Ty::List(item)) if !item.is_incomplete() => Some(Ty::clone(item)),
            _ => None,
        };
        let mut result = Ty::Never;
        for item in items {
            result = self.element(item, result, hint.as_ref())?;
        }
        for item in items {
            self.complete(item, &result);
        }
        Ok(Ty::list(result))
    }

    fn map(
        &mut self,
        position: Position,
        entries: &[(Expr, Expr)],
        hint: Option<&Ty>,
    ) -> Result<Ty> {
        let (key_hint, value_hint) = match hint.map(Ty::core) {
            Some(Ty::Map(key, value)) => (Some(Ty::clone(key)), Some(Ty::clone(value))),
            _ => (None, None),
        };
        let mut key_type = Ty::Never;
        let mut value_type = Ty::Never;
        for (key, value) in entries {
            key_type = self.element(key, key_type, key_hint.as_ref())?;
            value_type = self.element(value, value_type, value_hint.as_ref())?;
        }
        if !entries.is_empty() && !self.symbols.can_be_key(&key_type) {
            let message = format!("{key_type} cannot be the key of a map");
            return Err(Diagnostic::new(position, message));
        }
        Ok(Ty::Map(Box::new(key_type), Box::new(value_type)))
    }

    /// Checks one more element of a list or map, given the type of the others.
    fn element(&mut self, expr: &Expr, others: Ty, hint: Option<&Ty>) -> Result<Ty> {
        let ty = match hint {
            Some(hint) => self.expect(expr, hint)?,
            None => self.value(expr, Some(&others))?,
        };
        self.join(expr.position, others, ty)
    }

    fn tuple(&mut self, items: &[Expr], hint: Option<&Ty>) -> Result<Ty> {
        let hints = match hint.map(Ty::core) {
            Some(Ty::Tuple(hints)) => hints.as_slice(),
            _ => &[],
        };
        let mut types = Vec::new();
        for (at, item) in items.iter().enumerate() {
            let ty = self.value(item, hints.get(at))?;
            if ty.holds_tuple() {
                return Err(nested_tuple(item.position));
            }
            types.push(ty);
        }
        Ok(Ty::Tuple(types))
    }

    fn if_value(
        &mut self,
        condition: &Expr,
        then: &Block,
        otherwise: Option<&Expr>,
        want: Want,
    ) -> Result<Ty> {
        self.scopes.open();
        self.condition(condition)?;
        let want = if otherwise.is_none() {
            Want::Nothing
        } else {
            want
        };
        let result = self.block(then, want)?;
        self.scopes.close();
        match otherwise {
            None => Ok(Ty::Unit),
            Some(otherwise) => {
                let other = self.branch(otherwise, want)?;
                let result = self.join(otherwise.position, result, other)?;
                self.complete_last(then, &result);
                self.complete(otherwise, &result);
                Ok(result)
            }
        }
    }

    /// Checks one of the possible results of `if` or `match`.
    pub(super) fn branch(&mut self, body: &Expr, want: Want) -> Result<Ty> {
        match want {
            Want::Nothing => self.discard(body),
            Want::Value(Some(ty)) => self.expect(body, ty),
            Want::Value(None) => self.value(body, None),
        }
    }

    pub(super) fn join(&self, position: Position, first: Ty, second: Ty) -> Result<Ty> {
        let error = mismatch(position, &first, &second);
        first.join(second).ok_or(error)
    }

    pub(super) fn index(&mut self, position: Position, owner: &Ty, index: &Expr) -> Result<Ty> {
        match owner {
            Ty::List(item) => {
                self.expect(index, &Ty::Int)?;
                Ok(Ty::clone(item))
            }
            Ty::Map(key, value) => {
                self.expect(index, key)?;
                Ok(Ty::optional(Ty::clone(value)))
            }
            Ty::Str => {
                self.expect(index, &Ty::Int)?;
                Ok(Ty::Str)
            }
            _ => {
                let error = Diagnostic::new(position, format!("{owner} has no items"));
                Err(match unwrapping(owner) {
                    Some(help) => error.with_help(help),
                    None => error,
                })
            }
        }
    }

    fn request(
        &mut self,
        position: Position,
        method: Keyword,
        path: &Path,
        args: &[Argument],
    ) -> Result<Ty> {
        if !self.in_test {
            return Err(Diagnostic::new(position, "routes are called only in tests")
                .with_help("move the code to a function and call it"));
        }
        let Some(endpoint) = self.symbols.endpoint(method, path) else {
            return Err(Diagnostic::new(
                position,
                "no route has this method and path",
            ));
        };
        let route = endpoint.route;
        let result = self.symbols.result(route.result.as_ref(), route.position)?;
        let signature = self.symbols.by_field(&route.params, Ty::fallible(result));
        self.arguments(position, "the route", &signature, args)
    }
}

/// The part of a wanted type that a value has by itself. A list is not absent,
/// even where an absence would be accepted.
fn wanted_for<'t>(found: &Ty, wanted: &'t Ty) -> &'t Ty {
    match (found, wanted) {
        (Ty::Optional(_), Ty::Optional(_)) | (Ty::Fallible(_), Ty::Fallible(_)) => wanted,
        (_, Ty::Optional(inner) | Ty::Fallible(inner)) => wanted_for(found, inner),
        _ => wanted,
    }
}

fn literal(expr: &Expr, hint: Option<&Ty>) -> Result<Ty> {
    let hint = hint.map(Ty::core);
    let ty = match &expr.kind {
        ExprKind::Integer(_) if hint == Some(&Ty::Float) => Ty::Float,
        ExprKind::Integer(digits) => {
            if digits.parse::<i64>().is_err() {
                return Err(Diagnostic::new(
                    expr.position,
                    "this number does not fit in Int",
                ));
            }
            Ty::Int
        }
        ExprKind::Text(text) if hint == Some(&Ty::Email) => {
            if !text.contains('@') {
                return Err(Diagnostic::new(
                    expr.position,
                    "this is not an email address",
                ));
            }
            Ty::Email
        }
        ExprKind::Decimal(_) => Ty::Float,
        ExprKind::Duration(_) => Ty::Duration,
        ExprKind::Money(_) => Ty::Money,
        ExprKind::Text(_) => Ty::Str,
        ExprKind::Bool(_) => Ty::Bool,
        _ => Ty::optional(Ty::Never),
    };
    Ok(ty)
}
