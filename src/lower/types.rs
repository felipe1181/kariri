//! Gives a type of the source its place in the intermediate representation.

use super::{cannot_run_yet, mistake};
use crate::check::ty::Ty;
use crate::check::Facts;
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::ir::{Local, Record, RecordId, Type};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Values that one record can have, with those of the records inside it. They
/// go through the stack together, and records can double in size at each step.
const MAX_VALUES: usize = 1_000;

/// Records that can be one inside the other.
const MAX_DEPTH: usize = 100;

/// The records that the program uses, in the order in which they are needed.
pub struct Types<'a> {
    facts: &'a Facts,
    known: RefCell<Known>,
}

#[derive(Default)]
struct Known {
    ids: BTreeMap<String, RecordId>,
    records: Vec<Record>,
    /// How many values each record has.
    sizes: Vec<usize>,
}

impl<'a> Types<'a> {
    pub fn new(facts: &'a Facts) -> Self {
        Self {
            facts,
            known: RefCell::default(),
        }
    }

    pub fn records(self) -> Vec<Record> {
        self.known.into_inner().records
    }

    pub fn of(&self, ty: &Ty, position: Position) -> Result<Type> {
        self.within(ty, position, MAX_DEPTH)
    }

    fn within(&self, ty: &Ty, position: Position, depth: usize) -> Result<Type> {
        match ty {
            Ty::Int => Ok(Type::Int),
            Ty::Float => Ok(Type::Float),
            Ty::Bool => Ok(Type::Bool),
            Ty::Str | Ty::Email => Ok(Type::Text),
            Ty::Named(name) if self.facts.record(name).is_some() => {
                self.record(name, position, depth).map(Type::Record)
            }
            _ => Err(cannot_run_yet(position, &format!("a value of type {ty}"))),
        }
    }

    /// Adds the records inside a record before the record itself.
    fn record(&self, name: &str, position: Position, depth: usize) -> Result<RecordId> {
        if let Some(id) = self.known.borrow().ids.get(name) {
            return Ok(*id);
        }
        let Some(signature) = self.facts.record(name) else {
            return Err(mistake(position, "a record was not declared"));
        };
        let Some(depth) = depth.checked_sub(1) else {
            return Err(too_large(name, position));
        };
        let mut fields = Vec::new();
        for param in &signature.params {
            fields.push(Local {
                name: Some(param.name.clone()),
                ty: self.within(&param.ty, position, depth)?,
            });
        }
        let mut known = self.known.borrow_mut();
        let size = fields.iter().map(|field| known.size(field.ty)).sum();
        if size > MAX_VALUES {
            return Err(too_large(name, position));
        }
        let id = RecordId(known.records.len());
        known.sizes.push(size);
        known.records.push(Record {
            name: name.to_string(),
            fields,
        });
        known.ids.insert(name.to_string(), id);
        Ok(id)
    }
}

impl Known {
    fn size(&self, ty: Type) -> usize {
        match ty {
            Type::Record(RecordId(at)) => self.sizes.get(at).copied().unwrap_or_default(),
            Type::Int | Type::Float | Type::Bool | Type::Text => 1,
        }
    }
}

fn too_large(name: &str, position: Position) -> Diagnostic {
    Diagnostic::new(position, format!("the record `{name}` is too large")).with_help(
        "it can have 1,000 values, with those of the records inside it, and never itself",
    )
}
