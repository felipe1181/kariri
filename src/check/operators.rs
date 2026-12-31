//! Checks unary and binary operators.

use super::methods::is_number;
use super::mismatch::{mismatch, unwrapping};
use super::ty::Ty;
use super::Checker;
use crate::ast::{Expr, ExprKind};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::Symbol;

impl Checker<'_> {
    /// Checks both sides. A whole number takes the type of the other side.
    pub(super) fn operands(&mut self, left: &Expr, right: &Expr) -> Result<(Ty, Ty)> {
        if matches!(left.kind, ExprKind::Integer(_)) {
            let right = self.value(right, None)?;
            return Ok((self.value(left, Some(&right))?, right));
        }
        let left = self.value(left, None)?;
        let right = self.value(right, Some(&left))?;
        Ok((left, right))
    }

    pub(super) fn binary(&mut self, left: &Expr, operator: Symbol, right: &Expr) -> Result<Ty> {
        if operator == Symbol::Or {
            self.expect(left, &Ty::Bool)?;
            return self.expect(right, &Ty::Bool);
        }
        let position = left.position;
        let (first, second) = (left, right);
        let (left, right) = self.operands(left, right)?;
        self.complete(first, &right);
        self.complete(second, &left);
        let result = match operator {
            Symbol::Equal | Symbol::NotEqual => {
                return equality(position, left, right);
            }
            Symbol::Less | Symbol::Greater | Symbol::LessEqual | Symbol::GreaterEqual => {
                let is_ordered = left.has_order() && right.has_order();
                is_ordered
                    .then(|| left.clone().join(right.clone()))
                    .flatten()
                    .map(|_| Ty::Bool)
            }
            Symbol::Range => (left == Ty::Int && right == Ty::Int).then(|| Ty::list(Ty::Int)),
            _ => arithmetic(operator, &left, &right),
        };
        result.ok_or_else(|| wrong_operands(position, operator, &left, &right))
    }

    pub(super) fn unary(
        &mut self,
        operator: Symbol,
        value: &Expr,
        want: Option<&Ty>,
    ) -> Result<Ty> {
        if operator == Symbol::Bang {
            return self.expect(value, &Ty::Bool);
        }
        let ty = self.value(value, want)?;
        if is_number(&ty) {
            return Ok(ty);
        }
        Err(mismatch(value.position, &Ty::Int, &ty))
    }
}

fn equality(position: Position, left: Ty, right: Ty) -> Result<Ty> {
    if *left.core() == Ty::Secret || *right.core() == Ty::Secret {
        return Err(
            Diagnostic::new(position, "`==` on a Secret leaks it through timing")
                .with_help("use `secret.matches(text)`"),
        );
    }
    let error = wrong_operands(position, Symbol::Equal, &left, &right);
    let may_fail = |ty: &Ty| matches!(ty, Ty::Fallible(_) | Ty::Query(_));
    if may_fail(&left) || may_fail(&right) || left.join(right).is_none() {
        return Err(error);
    }
    Ok(Ty::Bool)
}

pub fn arithmetic(operator: Symbol, left: &Ty, right: &Ty) -> Option<Ty> {
    let same = left == right;
    let result = match (operator, left, right) {
        (Symbol::Plus, Ty::Str | Ty::Email, Ty::Str | Ty::Email) => Ty::Str,
        (Symbol::Plus, Ty::List(_), Ty::List(_)) => return left.clone().join(right.clone()),
        (Symbol::Plus | Symbol::Minus, Ty::Time, Ty::Duration) => Ty::Time,
        (Symbol::Minus, Ty::Time, Ty::Time) => Ty::Duration,
        (Symbol::Plus | Symbol::Minus, _, _) if same && is_number(left) => left.clone(),
        (_, Ty::Int | Ty::Float, _) if same => left.clone(),
        (Symbol::Star | Symbol::Slash, Ty::Money | Ty::Duration, Ty::Int | Ty::Float) => {
            left.clone()
        }
        (Symbol::Star, Ty::Int | Ty::Float, Ty::Money | Ty::Duration) => right.clone(),
        (Symbol::Slash, Ty::Money | Ty::Duration, _) if same => Ty::Float,
        _ => return None,
    };
    Some(result)
}

pub fn wrong_operands(position: Position, operator: Symbol, left: &Ty, right: &Ty) -> Diagnostic {
    let message = format!("`{}` does not work on {left} and {right}", operator.text());
    let error = Diagnostic::new(position, message);
    let help = unwrapping(left).or(unwrapping(right));
    let joins_text = operator == Symbol::Plus && (*left == Ty::Str || *right == Ty::Str);
    match help {
        Some(help) => error.with_help(help),
        None if joins_text => error.with_help("turn the other side into text with `.to_str()`"),
        None => error,
    }
}
