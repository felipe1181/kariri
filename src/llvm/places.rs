//! Writes how a function reaches a part of a value, and what it does there.

use super::function::Writer;
use super::lists::bytes;
use super::type_name;
use crate::diagnostic::Position;
use crate::ir::{ListId, LocalId, Operand, Place, RecordId, Step, Type};

/// What the code does with a place after it has the address.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Read,
    /// Each list on the way must belong only to this place.
    Change,
}

impl Writer<'_> {
    /// The type and the address of a part of a value.
    pub fn place(&mut self, place: &Place, purpose: Purpose, position: Position) -> (Type, String) {
        let LocalId(local) = place.local;
        let mut ty = self.type_of(Operand::Local(place.local));
        let mut address = format!("%l{local}");
        for step in &place.path {
            (ty, address) = match *step {
                Step::Field(field) => self.field(ty, &address, field),
                Step::Case(case) => self.case(ty, &address, case),
                Step::Item(at) => {
                    let list = self.block(ty, &address, purpose);
                    self.item(ty, &list, at, position)
                }
            };
        }
        (ty, address)
    }

    fn field(&mut self, ty: Type, address: &str, field: usize) -> (Type, String) {
        let name = type_name(ty);
        let address = format!("getelementptr inbounds {name}, ptr {address}, i32 0, i32 {field}");
        let address = self.value(&address);
        let Type::Record(RecordId(at)) = ty else {
            // The verifier has refused it.
            return (ty, address);
        };
        let record = self.context.records.get(at);
        let found = record.and_then(|record| record.fields.get(field));
        (found.map_or(ty, |field| field.ty), address)
    }

    /// What a case holds is after the number of the case.
    fn case(&mut self, ty: Type, address: &str, case: usize) -> (Type, String) {
        let (_, address) = self.field(ty, address, 1);
        let Type::Record(RecordId(at)) = ty else {
            // The verifier has refused it.
            return (ty, address);
        };
        let cases = self.context.records.get(at).map(|record| &record.cases);
        let found = cases.and_then(|cases| cases.get(case)).copied();
        (found.map_or(ty, Type::Record), address)
    }

    /// The address of the block of a list.
    fn block(&mut self, ty: Type, address: &str, purpose: Purpose) -> String {
        if purpose == Purpose::Read {
            return self.value(&format!("load ptr, ptr {address}"));
        }
        let item = self.item_of(ty);
        let share = self.context.share_name(item);
        let bytes = bytes(item);
        self.value(&format!(
            "call ptr @own(ptr {address}, i64 {bytes}, ptr {share})"
        ))
    }

    /// Stops the program if the list has no item there.
    fn item(&mut self, ty: Type, list: &str, at: Operand, position: Position) -> (Type, String) {
        let asked = self.operand(at);
        let length = self.length(list);
        let is_from_end = self.value(&format!("icmp slt i64 {asked}, 0"));
        let from_end = self.value(&format!("add i64 {asked}, {length}"));
        let at = self.value(&format!(
            "select i1 {is_from_end}, i64 {from_end}, i64 {asked}"
        ));
        let is_outside = self.value(&format!("icmp uge i64 {at}, {length}"));
        let stop = format!("@kariri_stop_outside(i64 {asked}, i64 {length}");
        self.stop_with(&is_outside, &stop, position);
        let item = self.item_of(ty);
        (item, self.item_address(item, list, &at))
    }

    fn item_address(&mut self, item: Type, list: &str, at: &str) -> String {
        let items = self.value(&format!("getelementptr inbounds i8, ptr {list}, i64 24"));
        let name = type_name(item);
        self.value(&format!(
            "getelementptr inbounds {name}, ptr {items}, i64 {at}"
        ))
    }

    fn length(&mut self, list: &str) -> String {
        let at = self.value(&format!("getelementptr inbounds i64, ptr {list}, i64 1"));
        self.value(&format!("load i64, ptr {at}"))
    }

    pub fn length_of(&mut self, place: &Place, position: Position) -> String {
        let (_, address) = self.place(place, Purpose::Read, position);
        let list = self.value(&format!("load ptr, ptr {address}"));
        self.length(&list)
    }

    fn item_of(&self, ty: Type) -> Type {
        match ty {
            Type::List(ListId(at)) => self.context.lists.get(at).copied().unwrap_or(ty),
            // The verifier has refused it.
            _ => ty,
        }
    }

    pub fn get(&mut self, place: &Place, position: Position) -> String {
        let (ty, address) = self.place(place, Purpose::Read, position);
        let value = self.load(ty, &address);
        self.share(ty, &value);
        value
    }

    pub fn set(&mut self, place: &Place, value: Operand, position: Position) {
        let value = self.taken(value);
        let (ty, address) = self.place(place, Purpose::Change, position);
        self.store(ty, &value, &address);
    }

    pub fn push(&mut self, place: &Place, value: Operand, position: Position) {
        let value = self.taken(value);
        let (ty, address) = self.place(place, Purpose::Change, position);
        let item = self.item_of(ty);
        let share = self.context.share_name(item);
        let end = self.value(&format!(
            "call ptr @push(ptr {address}, i64 {}, ptr {share})",
            bytes(item)
        ));
        self.store(item, &value, &end);
    }

    /// Builds a list from its items.
    pub fn list(&mut self, list: ListId, items: &[Operand]) -> String {
        let item = self.item_of(Type::List(list));
        let new = self.value(&format!(
            "call ptr @kariri_list_new(i64 {}, i64 {})",
            items.len(),
            bytes(item)
        ));
        for (at, value) in items.iter().enumerate() {
            let value = self.taken(*value);
            let address = self.item_address(item, &new, &at.to_string());
            self.store(item, &value, &address);
        }
        new
    }

    pub fn list_join(&mut self, list: ListId, left: &str, right: &str) -> String {
        let item = self.item_of(Type::List(list));
        let share = self.context.share_name(item);
        self.value(&format!(
            "call ptr @kariri_list_join(ptr {left}, ptr {right}, i64 {}, ptr {share})",
            bytes(item)
        ))
    }

    /// Reads a value that a second place will hold too.
    pub fn taken(&mut self, operand: Operand) -> String {
        let value = self.operand(operand);
        self.share(self.type_of(operand), &value);
        value
    }

    /// Marks the lists in a value, so that a change to one makes a copy first.
    fn share(&mut self, ty: Type, value: &str) {
        let share = self.context.share_name(ty);
        match ty {
            Type::List(_) => self.line(&format!("store i64 1, ptr {value}")),
            Type::Record(_) if share != "null" => {
                self.line(&format!("call void {share}(ptr {value})"));
            }
            _ => {}
        }
    }
}
