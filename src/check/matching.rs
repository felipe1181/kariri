//! Checks `match`, `is` and their patterns.

use super::symbols::unknown;
use super::ty::Ty;
use super::{Checker, Want};
use crate::ast::{Expr, ExprKind, Pattern};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::Symbol;

impl Checker<'_> {
    /// Checks a condition and leaves the names it finds in the open scope, so
    /// that `if x is some(y) && y > 0 { ... }` can use `y`.
    pub(super) fn condition(&mut self, condition: &Expr) -> Result<()> {
        self.facts.set_type(condition.id, &Ty::Bool);
        match &condition.kind {
            ExprKind::Binary {
                operator: Symbol::And,
                left,
                right,
            } => {
                self.condition(left)?;
                self.condition(right)
            }
            ExprKind::Is { value, pattern } => {
                let ty = self.value(value, None)?;
                self.pattern(condition.position, pattern, &ty, false)
            }
            _ => self.expect(condition, &Ty::Bool).map(drop),
        }
    }

    pub(super) fn match_value(
        &mut self,
        value: &Expr,
        arms: &[(Pattern, Expr)],
        want: Want,
    ) -> Result<Ty> {
        let ty = self.value(value, None)?;
        let mut result = Ty::Never;
        for (pattern, body) in arms {
            self.scopes.open();
            self.pattern(body.position, pattern, &ty, false)?;
            let arm = self.branch(body, want)?;
            self.scopes.close();
            result = self.join(body.position, result, arm)?;
        }
        for (_, body) in arms {
            self.complete(body, &result);
        }
        if let Some(missing) = self.missing(&ty, arms) {
            return Err(Diagnostic::new(
                value.position,
                format!("`match` does not cover {missing}"),
            )
            .with_help("add the missing lines, or `_ => ...` for the rest"));
        }
        Ok(result)
    }

    /// Checks a pattern and declares its names. A name on its own is a mistake
    /// at the top of a pattern, unless the type has no variants.
    fn pattern(
        &mut self,
        position: Position,
        pattern: &Pattern,
        ty: &Ty,
        nested: bool,
    ) -> Result<()> {
        match pattern {
            Pattern::Any => Ok(()),
            Pattern::Literal(literal) => {
                let found = self.value(literal, Some(ty))?;
                if found.fits(ty) {
                    return Ok(());
                }
                Err(Diagnostic::new(
                    literal.position,
                    format!("{ty} is never equal to this value"),
                ))
            }
            Pattern::Name { name, inner } => {
                if let Some(parts) = self.parts(name, ty) {
                    return self.inner_patterns(position, name, inner, &parts);
                }
                let known = self.pattern_names(ty);
                if inner.is_empty() && (nested || known.is_empty()) {
                    return self.scopes.declare(position, name, ty.clone(), false);
                }
                let known = known.iter().map(|(name, _)| *name);
                Err(self.unknown_pattern(position, name, ty, known))
            }
        }
    }

    fn unknown_pattern<'n>(
        &self,
        position: Position,
        name: &str,
        ty: &Ty,
        known: impl Iterator<Item = &'n str> + Clone,
    ) -> Diagnostic {
        let error = unknown("pattern", name, position, known.clone());
        if error.help.is_some() {
            return error;
        }
        let known: Vec<&str> = known.collect();
        error.with_help(format!("{ty} is matched by {}", known.join(", ")))
    }

    fn inner_patterns(
        &mut self,
        position: Position,
        name: &str,
        inner: &[Pattern],
        parts: &[Ty],
    ) -> Result<()> {
        if inner.len() != parts.len() {
            return Err(Diagnostic::new(
                position,
                format!("`{name}` has {} values, not {}", parts.len(), inner.len()),
            ));
        }
        for (pattern, ty) in inner.iter().zip(parts) {
            self.pattern(position, pattern, ty, true)?;
        }
        Ok(())
    }

    fn parts(&self, name: &str, ty: &Ty) -> Option<Vec<Ty>> {
        self.pattern_names(ty)
            .into_iter()
            .find(|(known, _)| *known == name)
            .map(|(_, parts)| parts)
    }

    /// The names that match a value of this type and what each one holds.
    fn pattern_names(&self, ty: &Ty) -> Vec<(&str, Vec<Ty>)> {
        match ty {
            Ty::Optional(inner) => vec![("some", vec![Ty::clone(inner)])],
            Ty::Fallible(inner) => {
                vec![("ok", vec![Ty::clone(inner)]), ("err", vec![Ty::Error])]
            }
            Ty::Named(name) => self
                .symbols
                .variants(name)
                .iter()
                .map(|variant| {
                    let signature = self.symbols.by_field(&variant.fields, Ty::Unit);
                    let parts = signature.params.into_iter().map(|param| param.ty);
                    (variant.name.as_str(), parts.collect())
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// What the arms leave out, if anything.
    fn missing(&self, ty: &Ty, arms: &[(Pattern, Expr)]) -> Option<String> {
        let patterns = || arms.iter().map(|(pattern, _)| pattern);
        if patterns().any(|pattern| self.matches_all(pattern, ty)) {
            return None;
        }
        let has_literal = |wanted: &ExprKind| {
            patterns().any(|p| matches!(p, Pattern::Literal(found) if found.kind == *wanted))
        };
        let named = self
            .pattern_names(ty)
            .into_iter()
            .filter(|(name, parts)| !patterns().any(|pattern| self.covers(pattern, name, parts)));
        let mut missing: Vec<String> = named.map(|(name, _)| format!("`{name}`")).collect();
        let literals = match ty {
            Ty::Optional(_) => vec![("`none`", ExprKind::None)],
            Ty::Bool => vec![
                ("`true`", ExprKind::Bool(true)),
                ("`false`", ExprKind::Bool(false)),
            ],
            _ => Vec::new(),
        };
        let is_open = literals.is_empty() && self.pattern_names(ty).is_empty();
        for (name, literal) in literals {
            if !has_literal(&literal) {
                missing.push(name.to_string());
            }
        }
        if is_open {
            return Some("every value".to_string());
        }
        (!missing.is_empty()).then(|| missing.join(", "))
    }

    fn covers(&self, pattern: &Pattern, wanted: &str, parts: &[Ty]) -> bool {
        matches!(pattern, Pattern::Name { name, inner } if name == wanted
            && inner.iter().zip(parts).all(|(inner, ty)| self.matches_all(inner, ty)))
    }

    /// Whether the pattern accepts any value: `_` or a new name.
    fn matches_all(&self, pattern: &Pattern, ty: &Ty) -> bool {
        match pattern {
            Pattern::Any => true,
            Pattern::Name { name, .. } => self.parts(name, ty).is_none(),
            Pattern::Literal(_) => false,
        }
    }
}
