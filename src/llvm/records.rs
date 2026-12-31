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
        let mut fields: Vec<String> = fields.collect();
        if !record.cases.is_empty() {
            let room = largest(record, &context.sizes) / VALUE_BYTES;
            fields.push(format!("[{room} x i64]"));
        }
        text.push_str(&format!("%r{at} = type {{ {} }}\n", fields.join(", ")));
    }
    for (at, record) in context.records.iter().enumerate() {
        let has_lists = context.with_lists.get(at) == Some(&true);
        if record.cases.is_empty() {
            text.push_str(&equality(at, record));
        } else {
            text.push_str(&case_equality(at, record));
        }
        if has_lists && record.cases.is_empty() {
            text.push_str(&share(at, record, context));
        } else if has_lists {
            text.push_str(&case_share(at, record, context));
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

/// Two values are equal when they are the same case and hold equal values.
fn case_equality(at: usize, record: &Record) -> String {
    let mut text = format!(
        "\ndefine internal zeroext i1 @equal.r{at}(ptr %a, ptr %b) {{\n  \
         %case = load i64, ptr %a\n  \
         %other = load i64, ptr %b\n  \
         %is_same = icmp eq i64 %case, %other\n  \
         br i1 %is_same, label %same, label %different\n\
         same:\n  \
         %a.held = {}\n  \
         %b.held = {}\n{}",
        field_address(at, "%a", 1),
        field_address(at, "%b", 1),
        switch("%case", record.cases.len(), "different"),
    );
    for (case, held) in record.cases.iter().enumerate() {
        text.push_str(&format!(
            "case{case}:\n  \
             %same{case} = call zeroext i1 @equal.{held}(ptr %a.held, ptr %b.held)\n  \
             ret i1 %same{case}\n"
        ));
    }
    text + "different:\n  ret i1 false\n}\n"
}

fn case_share(at: usize, record: &Record, context: &Context) -> String {
    let mut text = format!(
        "\ndefine internal void @share.r{at}(ptr %a) {{\n  \
         %case = load i64, ptr %a\n  \
         %held = {}\n{}",
        field_address(at, "%a", 1),
        switch("%case", record.cases.len(), "done"),
    );
    for (case, held) in record.cases.iter().enumerate() {
        text.push_str(&format!("case{case}:\n"));
        let share = context.share_name(Type::Record(*held));
        if share != "null" {
            text.push_str(&format!("  call void {share}(ptr %held)\n"));
        }
        text.push_str("  br label %done\n");
    }
    text + "done:\n  ret void\n}\n"
}

/// Goes to the block of each case.
fn switch(case: &str, cases: usize, otherwise: &str) -> String {
    let cases: String = (0..cases)
        .map(|at| format!(" i64 {at}, label %case{at}"))
        .collect();
    format!("  switch i64 {case}, label %{otherwise} [{cases} ]\n")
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
        let total: usize = fields.sum();
        sizes.push(total + largest(record, &sizes));
    }
    sizes
}

/// The bytes of the largest case.
fn largest(record: &Record, sizes: &[usize]) -> usize {
    let cases = record.cases.iter();
    let sizes = cases.map(|case| size(Type::Record(*case), sizes));
    sizes.max().unwrap_or_default()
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
        let mut cases = record.cases.iter();
        let has_list = fields.any(|field| holds_list(field.ty, &found))
            || cases.any(|case| holds_list(Type::Record(*case), &found));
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
