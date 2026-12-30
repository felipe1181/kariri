//! Finds what a bare name means: a variable, a variant, a table or a module.

use super::builtins::{module, FUNCTIONS};
use super::symbols::{unknown, Declared};
use super::ty::Ty;
use super::{Checker, Meaning};
use crate::ast::Expr;
use crate::diagnostic::{Diagnostic, Position, Result};

impl Checker<'_> {
    pub(super) fn name(&mut self, expr: &Expr, name: &str, want: Option<&Ty>) -> Result<Ty> {
        let (ty, meaning) = self.look_up(expr.position, name, want)?;
        self.facts.set_meaning(expr.id, meaning);
        Ok(ty)
    }

    fn look_up(&self, position: Position, name: &str, want: Option<&Ty>) -> Result<(Ty, Meaning)> {
        if let Some(ty) = self.scopes.get(name) {
            return Ok((ty.clone(), Meaning::Variable));
        }
        if let Some(owner) = self.variant_owner(position, name, want)? {
            let needs_values = self
                .symbols
                .variants(owner)
                .iter()
                .any(|variant| variant.name == name && !variant.fields.is_empty());
            if needs_values {
                let message = format!("`{name}` needs its values in parentheses");
                return Err(Diagnostic::new(position, message));
            }
            let ty = Ty::Named(owner.to_string());
            return Ok((ty, Meaning::Variant(owner.to_string())));
        }
        if let Some(module) = module(name) {
            return Ok((Ty::Module(module), Meaning::Module));
        }
        match self.symbols.types.get(name) {
            Some(Declared::Table(_)) => Ok((Ty::Table(name.to_string()), Meaning::Table)),
            Some(Declared::Actor(_)) => Ok((Ty::Actors(name.to_string()), Meaning::Actor)),
            Some(_) => Err(Diagnostic::new(
                position,
                format!("`{name}` is a type, not a value"),
            )),
            None if self.is_function(name) => Err(Diagnostic::new(
                position,
                format!("`{name}` is a function: call it with `{name}(...)`"),
            )),
            None => Err(self.unknown_name(position, name)),
        }
    }

    pub(super) fn is_function(&self, name: &str) -> bool {
        self.symbols.functions.contains_key(name) || FUNCTIONS.contains(&name)
    }

    pub(super) fn unknown_name(&self, position: Position, name: &str) -> Diagnostic {
        let functions = self.symbols.functions.keys().copied();
        let types = self.symbols.types.keys().copied();
        let variants = self
            .symbols
            .types
            .keys()
            .flat_map(|ty| self.symbols.variants(ty))
            .map(|variant| variant.name.as_str());
        let known = self
            .scopes
            .names()
            .chain(functions)
            .chain(types)
            .chain(variants)
            .chain(FUNCTIONS.iter().copied());
        unknown("name", name, position, known)
    }

    /// The type a variant belongs to. The expected type settles a tie.
    pub(super) fn variant_owner(
        &self,
        position: Position,
        variant: &str,
        want: Option<&Ty>,
    ) -> Result<Option<&str>> {
        let owners: Vec<&str> = self.symbols.types_with_variant(variant).collect();
        if let Some(Ty::Named(wanted)) = want.map(Ty::core) {
            if let Some(owner) = owners.iter().find(|owner| *owner == wanted) {
                return Ok(Some(owner));
            }
        }
        match owners.as_slice() {
            [] => Ok(None),
            [owner] => Ok(Some(owner)),
            _ => Err(Diagnostic::new(
                position,
                format!("`{variant}` could be of {}", owners.join(" or ")),
            )
            .with_help("write the type of the variable that receives it")),
        }
    }
}
