//! Writes what records need outside the functions of the program.

use super::{passed_name, type_name};
use crate::ir::{Record, RecordId, Type};

const VALUE_BYTES: usize = 8;
const TEXT_BYTES: usize = 16;

/// Gives the type of each record, and a function that compares two of them.
pub fn definitions(records: &[Record]) -> String {
    let mut text = String::new();
    for (at, record) in records.iter().enumerate() {
        let fields = record.fields.iter().map(|field| type_name(field.ty));
        let fields: Vec<String> = fields.collect();
        text.push_str(&format!("%r{at} = type {{ {} }}\n", fields.join(", ")));
    }
    for (at, record) in records.iter().enumerate() {
        text.push_str(&equality(at, record));
    }
    text
}

/// Two records are equal when each field is.
fn equality(at: usize, record: &Record) -> String {
    let mut text = format!("\ndefine internal i1 @equal.r{at}(ptr %a, ptr %b) {{\n");
    for (field, local) in record.fields.iter().enumerate() {
        for side in ["a", "b"] {
            let address = format!("getelementptr inbounds %r{at}, ptr %{side}, i32 0, i32 {field}");
            text.push_str(&match local.ty {
                Type::Record(_) => format!("  %{side}{field} = {address}\n"),
                ty => format!(
                    "  %{side}{field}.at = {address}\n  \
                     %{side}{field} = load {}, ptr %{side}{field}.at\n",
                    type_name(ty)
                ),
            });
        }
        let same = compare(local.ty, field);
        text.push_str(&format!("  %same{field} = {same}\n"));
    }
    let mut all = "true".to_string();
    for field in 0..record.fields.len() {
        text.push_str(&format!("  %all{field} = and i1 {all}, %same{field}\n"));
        all = format!("%all{field}");
    }
    text.push_str(&format!("  ret i1 {all}\n}}\n"));
    text
}

fn compare(ty: Type, field: usize) -> String {
    let name = passed_name(ty);
    let values = format!("{name} %a{field}, {name} %b{field}");
    match ty {
        Type::Int | Type::Bool => format!("icmp eq {name} %a{field}, %b{field}"),
        Type::Float => format!("fcmp oeq double %a{field}, %b{field}"),
        Type::Text => format!("call i1 @equal.text({values})"),
        Type::Record(record) => format!("call i1 @equal.{record}({values})"),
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
        Type::Int | Type::Float | Type::Bool => VALUE_BYTES,
        Type::Text => TEXT_BYTES,
        Type::Record(RecordId(at)) => records.get(at).copied().unwrap_or_default(),
    }
}
