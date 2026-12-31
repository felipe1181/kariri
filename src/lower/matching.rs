//! Lowers `match`, `is` and their patterns.

use super::expressions::Computed;
use super::{cannot_run_yet, mistake, Label, Lowerer};
use crate::ast::{Expr, ExprKind, Pattern};
use crate::check::ty::Ty;
use crate::diagnostic::{Position, Result};
use crate::ir::{BinaryOperator, Ending, Operand, Operation, Place, Step, Type};

/// A value, or a part of it, that a pattern looks at.
struct Subject {
    place: Place,
    ty: Ty,
}

impl<'a> Lowerer<'a> {
    /// Tries each line in order and gives the value of the first that matches.
    pub(super) fn match_value(
        &mut self,
        expr: &Expr,
        value: &'a Expr,
        arms: &'a [(Pattern, Expr)],
    ) -> Result<Computed> {
        let subject = self.subject(value)?;
        let result = self.ty(expr.id, expr.position)?;
        let result = result.map(|ty| self.builder.local(None, ty));
        let after = self.builder.label();
        for (at, (pattern, body)) in arms.iter().enumerate() {
            let next = self.builder.label();
            // The checker confirmed that no value is left out, so what arrives
            // at the last line always matches it.
            let is_last = at + 1 == arms.len();
            let other = (!is_last).then_some(next);
            self.scoped(|lowerer| {
                lowerer.pattern(body.position, pattern, &subject, other)?;
                let value = lowerer.value(body)?;
                lowerer.arrive(result, value, after);
                Ok(())
            })?;
            self.builder.begin(next);
        }
        self.builder.goto(after);
        self.builder.begin(after);
        Ok(result.map_or(Computed::Nothing, |local| {
            Computed::Operand(self.builder.read(local))
        }))
    }

    /// Goes to `yes` with the names of the pattern declared, or to `no`.
    pub(super) fn branch_is(
        &mut self,
        value: &'a Expr,
        pattern: &'a Pattern,
        yes: Label,
        no: Label,
    ) -> Result<()> {
        let subject = self.subject(value)?;
        self.pattern(value.position, pattern, &subject, Some(no))?;
        self.builder.goto(yes);
        Ok(())
    }

    fn subject(&mut self, value: &'a Expr) -> Result<Subject> {
        let Some(ty) = self.facts.ty(value.id) else {
            return Err(mistake(value.position, "a value has no type"));
        };
        let place = self.whole(value)?;
        let ty = ty.clone();
        Ok(Subject { place, ty })
    }

    /// Continues if the value matches, and goes to `no` if it does not. Without
    /// a `no`, the value is known to match.
    fn pattern(
        &mut self,
        position: Position,
        pattern: &'a Pattern,
        subject: &Subject,
        no: Option<Label>,
    ) -> Result<()> {
        match pattern {
            Pattern::Any => Ok(()),
            Pattern::Literal(literal) => self.literal_pattern(literal, subject, no),
            Pattern::Name { name, inner } => {
                let cases = self.facts.cases(&subject.ty);
                if let Some(at) = cases.iter().position(|(case, _)| case == name) {
                    return self.case_pattern(position, at, inner, subject, no);
                }
                let ty = self.types.of(&subject.ty, position)?;
                let value = self.compute_part(&subject.place);
                let local = self.declare(name, ty);
                self.store(local, value);
                Ok(())
            }
        }
    }

    fn literal_pattern(
        &mut self,
        literal: &'a Expr,
        subject: &Subject,
        no: Option<Label>,
    ) -> Result<()> {
        if literal.kind == ExprKind::None {
            return Err(cannot_run_yet(literal.position, "`none`"));
        }
        let ty = self.types.of(&subject.ty, literal.position)?;
        let Some(no) = no else {
            return Ok(());
        };
        let found = self.part(&subject.place, ty);
        let wanted = self.operand(literal)?;
        self.go_on_if_equal(found, wanted, no);
        Ok(())
    }

    fn case_pattern(
        &mut self,
        position: Position,
        at: usize,
        inner: &'a [Pattern],
        subject: &Subject,
        no: Option<Label>,
    ) -> Result<()> {
        // Refuses a type that has no place yet.
        self.types.of(&subject.ty, position)?;
        if let Some(no) = no {
            let case = with(&subject.place, &[Step::Field(0)]);
            let case = self.part(&case, Type::Int);
            let Ok(wanted) = i64::try_from(at) else {
                return Err(mistake(position, "a type has too many variants"));
            };
            self.go_on_if_equal(case, Operand::Int(wanted), no);
        }
        let Some((_, signature)) = self.facts.cases(&subject.ty).get(at) else {
            return Err(mistake(position, "a variant was not declared"));
        };
        for (field, (pattern, param)) in inner.iter().zip(&signature.params).enumerate() {
            let part = Subject {
                place: with(&subject.place, &[Step::Case(at), Step::Field(field)]),
                ty: param.ty.clone(),
            };
            self.pattern(position, pattern, &part, no)?;
        }
        Ok(())
    }

    fn go_on_if_equal(&mut self, found: Operand, wanted: Operand, no: Label) {
        let equal = Operation::Binary(BinaryOperator::Equal, found, wanted);
        let condition = self.keep(Computed::Operation(equal, None), Type::Bool);
        let then = self.builder.label();
        self.builder.end(Ending::If {
            condition,
            then,
            otherwise: no,
        });
        self.builder.begin(then);
    }

    fn part(&mut self, place: &Place, ty: Type) -> Operand {
        let part = self.compute_part(place);
        self.keep(part, ty)
    }

    /// Reads what a pattern looks at. No item of a list is in the way, so it
    /// never stops the program.
    fn compute_part(&self, place: &Place) -> Computed {
        if place.path.is_empty() {
            return Computed::Operand(self.builder.read(place.local));
        }
        Computed::Operation(Operation::Get(place.clone()), None)
    }
}

fn with(place: &Place, steps: &[Step]) -> Place {
    let mut place = place.clone();
    place.path.extend(steps);
    place
}
