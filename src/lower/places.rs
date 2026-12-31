//! Lowers the parts of a value: fields, items, and changes to them.

use super::expressions::{is_simple, Computed};
use super::{cannot_run_yet, mistake, Lowerer};
use crate::ast::{Argument, Expr, ExprKind};
use crate::check::ty::Ty;
use crate::diagnostic::{Position, Result};
use crate::ir::{Operand, Operation, Place, Step};
use crate::token::Symbol;

/// What to copy on the way to a part, when code that runs later can change a
/// variable.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    Nothing,
    /// The positions, to change the variable that is there in the end.
    Positions,
    /// Also the value, to read it as it was.
    All,
}

impl<'a> Lowerer<'a> {
    /// Copies a field or an item.
    pub(super) fn get(&mut self, expr: &'a Expr) -> Result<Computed> {
        let place = self.read_place(expr)?;
        Ok(at_place(expr.position, place, Operation::Get))
    }

    fn read_place(&mut self, expr: &'a Expr) -> Result<Place> {
        let keep = if is_simple(expr) {
            Keep::Nothing
        } else {
            Keep::All
        };
        self.place(expr, keep)
    }

    fn place_to_change(&mut self, expr: &'a Expr, value: &Expr) -> Result<Place> {
        let keep = if is_simple(expr) && is_simple(value) {
            Keep::Nothing
        } else {
            Keep::Positions
        };
        self.place(expr, keep)
    }

    /// Finds where a value is, without copying what holds it.
    fn place(&mut self, expr: &'a Expr, keep: Keep) -> Result<Place> {
        match &expr.kind {
            ExprKind::Field {
                value,
                name,
                safe: false,
            } => {
                let at = self.field_position(value, name)?;
                let mut place = self.place(value, keep)?;
                place.path.push(Step::Field(at));
                Ok(place)
            }
            ExprKind::Index { value, index } => {
                if !matches!(self.facts.ty(value.id), Some(Ty::List(_))) {
                    return Err(cannot_run_yet(expr.position, "an item of this value"));
                }
                let mut place = self.place(value, keep)?;
                let mut at = self.operand(index)?;
                if keep != Keep::Nothing {
                    at = self.settled(at, index)?;
                }
                place.path.push(Step::Item(at));
                Ok(place)
            }
            _ => self.kept(expr, keep),
        }
    }

    fn kept(&mut self, expr: &'a Expr, keep: Keep) -> Result<Place> {
        let mut place = self.whole(expr)?;
        if keep == Keep::All {
            let value = self.builder.read(place.local);
            let value = self.settled(value, expr)?;
            place.local = value.local().unwrap_or(place.local);
        }
        Ok(place)
    }

    /// Finds where a whole value is.
    pub(super) fn whole(&mut self, expr: &'a Expr) -> Result<Place> {
        let value = self.operand(expr)?;
        let Some(ty) = self.ty(expr.id, expr.position)? else {
            return Err(mistake(expr.position, "a value is missing"));
        };
        let local = value.local().unwrap_or_else(|| {
            let local = self.builder.local(None, ty);
            self.builder.assign(local, value);
            local
        });
        let path = Vec::new();
        Ok(Place { local, path })
    }

    /// The position of a field in the record that has it.
    fn field_position(&self, owner: &Expr, name: &str) -> Result<usize> {
        let record = match self.facts.ty(owner.id) {
            Some(Ty::Named(record)) => self.facts.record(record),
            _ => None,
        };
        let Some(record) = record else {
            return Err(cannot_run_yet(owner.position, &format!("`.{name}`")));
        };
        let at = record.params.iter().position(|param| param.name == name);
        at.ok_or_else(|| mistake(owner.position, "a field was not declared"))
    }

    /// Counts the items of a list.
    pub(super) fn length(&mut self, list: &'a Expr) -> Result<Computed> {
        let place = self.read_place(list)?;
        Ok(at_place(list.position, place, Operation::Length))
    }

    /// Adds an item to the list in a variable, or in a part of one.
    fn push(&mut self, list: &'a Expr, item: &'a Expr) -> Result<Computed> {
        let place = self.place_to_change(list, item)?;
        let item = self.operand(item)?;
        self.change(list.position, place, item, Operation::Push);
        Ok(Computed::Nothing)
    }

    /// Gives a new value to a field or to an item. `operator` is the one before
    /// the `=`, as in `a.b += 1`.
    pub(super) fn change_part(
        &mut self,
        target: &'a Expr,
        operator: Option<Symbol>,
        value: &'a Expr,
    ) -> Result<()> {
        let position = target.position;
        let place = self.place_to_change(target, value)?;
        let Some(ty) = self.ty(target.id, position)? else {
            return Err(mistake(position, "a part has no value"));
        };
        let value = match operator {
            None => self.operand(value)?,
            Some(operator) => {
                let before = at_place(position, place.clone(), Operation::Get);
                let before = self.keep(before, ty);
                let value = self.operand(value)?;
                let result = self.combine(position, operator, ty, before, value)?;
                self.keep(result, ty)
            }
        };
        self.change(position, place, value, Operation::Set);
        Ok(())
    }

    fn change(
        &mut self,
        position: Position,
        place: Place,
        value: Operand,
        operation: fn(Place, Operand) -> Operation,
    ) {
        // In `a.items.push(a)`, the item is the value from before the change.
        let value = match value {
            Operand::Copy(local) if local == place.local => {
                let before = self.builder.apart(local);
                self.builder.read(before)
            }
            _ => value,
        };
        let position = place.has_items().then_some(position);
        self.builder.emit(None, operation(place, value), position);
    }

    /// Calls a method of a value.
    pub(super) fn method(
        &mut self,
        receiver: &'a Expr,
        name: &str,
        args: &'a [Argument],
    ) -> Result<Computed> {
        let is_list = matches!(self.facts.ty(receiver.id), Some(Ty::List(_)));
        match (name, args) {
            ("to_str", []) => self.text_of(receiver),
            ("push", [item]) if is_list => self.push(receiver, &item.value),
            _ => Err(cannot_run_yet(receiver.position, &format!("`.{name}()`"))),
        }
    }
}

fn at_place(
    position: Position,
    place: Place,
    operation: impl FnOnce(Place) -> Operation,
) -> Computed {
    let position = place.has_items().then_some(position);
    Computed::Operation(operation(place), position)
}
