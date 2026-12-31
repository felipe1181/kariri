//! Gives a type of the source its place in the intermediate representation.

use super::{cannot_run_yet, mistake, variant_owner};
use crate::check::signature::Signature;
use crate::check::ty::Ty;
use crate::check::Facts;
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::ir::{ListId, Local, Record, RecordId, Type};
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
    /// Each kind of list, by the type of its items.
    lists: Vec<(Ty, ListId)>,
    items: Vec<Type>,
    /// Lists whose items still need a type.
    waiting: Vec<(ListId, Ty)>,
}

impl<'a> Types<'a> {
    pub fn new(facts: &'a Facts) -> Self {
        Self {
            facts,
            known: RefCell::default(),
        }
    }

    /// Gives the records, and the type of the items of each kind of list.
    pub fn finish(self) -> (Vec<Record>, Vec<Type>) {
        let known = self.known.into_inner();
        (known.records, known.items)
    }

    pub fn of(&self, ty: &Ty, position: Position) -> Result<Type> {
        let found = self.within(ty, position, MAX_DEPTH)?;
        // The items of a list come after the type that has the list, because a
        // record can have a list of itself.
        while let Some((ListId(at), item)) = self.next_list() {
            let item = self.within(&item, position, MAX_DEPTH)?;
            if let Some(place) = self.known.borrow_mut().items.get_mut(at) {
                *place = item;
            }
        }
        Ok(found)
    }

    fn next_list(&self) -> Option<(ListId, Ty)> {
        self.known.borrow_mut().waiting.pop()
    }

    /// The type of the items of a list that `of` gave.
    pub fn item(&self, ListId(at): ListId) -> Type {
        let known = self.known.borrow();
        known.items.get(at).copied().unwrap_or(Type::Bool)
    }

    fn list(&self, item: &Ty) -> ListId {
        let item = without_email(item);
        let mut known = self.known.borrow_mut();
        if let Some((_, id)) = known.lists.iter().find(|(known, _)| *known == item) {
            return *id;
        }
        let id = ListId(known.items.len());
        // Holds the place until `of` finds the type of the items.
        known.items.push(Type::Bool);
        known.lists.push((item.clone(), id));
        known.waiting.push((id, item));
        id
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
            Ty::Named(name) if !self.facts.cases(ty).is_empty() => {
                self.choice(name, position, depth).map(Type::Record)
            }
            Ty::List(item) => Ok(Type::List(self.list(item))),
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
        let fields = self.fields(signature, position, depth)?;
        let size = self.size(&fields);
        let record = Record {
            name: name.to_string(),
            fields,
            cases: Vec::new(),
        };
        let id = self.add(record, size, position)?;
        self.known.borrow_mut().ids.insert(name.to_string(), id);
        Ok(id)
    }

    /// Adds a record for each variant, and then the one that is any of them.
    fn choice(&self, name: &str, position: Position, depth: usize) -> Result<RecordId> {
        if let Some(id) = self.known.borrow().ids.get(name) {
            return Ok(*id);
        }
        let Some(depth) = depth.checked_sub(1) else {
            return Err(too_large(name, position));
        };
        let mut cases = Vec::new();
        let mut largest = 0;
        for (case, signature) in self.facts.cases(&Ty::Named(name.to_string())) {
            let fields = self.fields(signature, position, depth)?;
            let size = self.size(&fields);
            largest = largest.max(size);
            let record = Record {
                name: variant_owner(name, case),
                fields,
                cases: Vec::new(),
            };
            cases.push(self.add(record, size, position)?);
        }
        let number = Local {
            name: Some("case".to_string()),
            ty: Type::Int,
        };
        let record = Record {
            name: name.to_string(),
            fields: vec![number],
            cases,
        };
        let id = self.add(record, largest + 1, position)?;
        self.known.borrow_mut().ids.insert(name.to_string(), id);
        Ok(id)
    }

    fn fields(
        &self,
        signature: &Signature,
        position: Position,
        depth: usize,
    ) -> Result<Vec<Local>> {
        let mut fields = Vec::new();
        for param in &signature.params {
            fields.push(Local {
                name: Some(param.name.clone()),
                ty: self.within(&param.ty, position, depth)?,
            });
        }
        Ok(fields)
    }

    fn size(&self, fields: &[Local]) -> usize {
        let known = self.known.borrow();
        fields.iter().map(|field| known.size(field.ty)).sum()
    }

    fn add(&self, record: Record, size: usize, position: Position) -> Result<RecordId> {
        if size > MAX_VALUES {
            return Err(too_large(&record.name, position));
        }
        let mut known = self.known.borrow_mut();
        let id = RecordId(known.records.len());
        known.sizes.push(size);
        known.records.push(record);
        Ok(id)
    }
}

impl Known {
    fn size(&self, ty: Type) -> usize {
        match ty {
            Type::Record(RecordId(at)) => self.sizes.get(at).copied().unwrap_or_default(),
            Type::Int | Type::Float | Type::Bool | Type::Text | Type::List(_) => 1,
        }
    }
}

/// An `Email` is a text like any other here, so both have the same lists.
fn without_email(item: &Ty) -> Ty {
    match item {
        Ty::Email => Ty::Str,
        Ty::List(item) => Ty::list(without_email(item)),
        _ => item.clone(),
    }
}

fn too_large(name: &str, position: Position) -> Diagnostic {
    Diagnostic::new(position, format!("the type `{name}` is too large")).with_help(format!(
        "it can have 1,000 values, with those of the types inside it. To hold itself, it needs a list, as in `[{name}]`"
    ))
}
