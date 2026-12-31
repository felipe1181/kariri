//! Writes what records need outside the functions of the program.

use super::{type_name, Context};
use crate::ir::{Record, RecordId, Type};

const VALUE_BYTES: usize = 8;
const TEXT_BYTES: usize = 16;

/// Gives the type of each record, a function that compares two of them, and one
/// that marks the lists of a record as shared.
pub fn definitions(context: &Context) -> String {
    let mut text = String::new();
    for (at, record) in context.records.iter().enumerate() {
        let fields = record.fields.iter().map(|field| type_name(field.ty));
        let fields: Vec<String> = fields.collect();
        text.push_str(&format!("%r{at} = type {{ {} }}\n", fields.join(", ")));
    }
    for (at, record) in context.records.iter().enumerate() {
        text.push_str(&equality(at, record));
        if context.with_lists.get(at) == Some(&true) {
            text.push_str(&share(at, record, context));
        }
    }
    text
}

/// Two records are equal when each field is.
fn equality(at: usize, record: &Record) -> String {
    let mut text = format!("\ndefine internal zeroext i1 @equal.r{at}(ptr %a, ptr %b) {{\n");
    let mut all = "true".to_string();
    for (field, local) in record.fields.iter().enumerate() {
        let same = same_name(local.ty);
        text.push_str(&format!(
            "  %a{field} = {}\n  %b{field} = {}\n  \
             %same{field} = call zeroext i1 {same}(ptr %a{field}, ptr %b{field})\n  \
             %all{field} = and i1 {all}, %same{field}\n",
            field_address(at, "%a", field),
            field_address(at, "%b", field),
        ));
        all = format!("%all{field}");
    }
    text + &format!("  ret i1 {all}\n}}\n")
}

fn share(at: usize, record: &Record, context: &Context) -> String {
    let mut text = format!("\ndefine internal void @share.r{at}(ptr %a) {{\n");
    for (field, local) in record.fields.iter().enumerate() {
        let share = context.share_name(local.ty);
        if share != "null" {
            text.push_str(&format!(
                "  %a{field} = {}\n  call void {share}(ptr %a{field})\n",
                field_address(at, "%a", field)
            ));
        }
    }
    text + "  ret void\n}\n"
}

fn field_address(record: usize, address: &str, field: usize) -> String {
    format!("getelementptr inbounds %r{record}, ptr {address}, i32 0, i32 {field}")
}

/// The function that compares the values in two places.
pub fn same_name(ty: Type) -> String {
    match ty {
        Type::Int => "@same.int".to_string(),
        Type::Float => "@same.float".to_string(),
        Type::Bool => "@same.bool".to_string(),
        Type::Text => "@same.text".to_string(),
        Type::Record(record) => format!("@equal.{record}"),
        Type::List(list) => format!("@same.{list}"),
    }
}

/// The bytes of each record in the stack, or a few more than those.
pub fn sizes(records: &[Record]) -> Vec<usize> {
    let mut sizes = Vec::new();
    for record in records {
        let fields = record.fields.iter().map(|field| size(field.ty, &sizes));
        let total = fields.sum();
        sizes.push(total);
    }
    sizes
}

pub fn size(ty: Type, records: &[usize]) -> usize {
    match ty {
        Type::Int | Type::Float | Type::Bool | Type::List(_) => VALUE_BYTES,
        Type::Text => TEXT_BYTES,
        Type::Record(RecordId(at)) => records.get(at).copied().unwrap_or_default(),
    }
}

pub fn with_lists(records: &[Record]) -> Vec<bool> {
    let mut found = Vec::new();
    for record in records {
        let mut fields = record.fields.iter();
        let has_list = fields.any(|field| holds_list(field.ty, &found));
        found.push(has_list);
    }
    found
}

pub fn holds_list(ty: Type, records: &[bool]) -> bool {
    match ty {
        Type::List(_) => true,
        Type::Record(RecordId(at)) => records.get(at) == Some(&true),
        Type::Int | Type::Float | Type::Bool | Type::Text => false,
    }
}
