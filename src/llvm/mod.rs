//! Writes a program as LLVM text, which `clang` turns into machine code.
//!
//! Each local becomes a place in the stack, and LLVM moves it to a register.
//! What a program can do beyond arithmetic is in the runtime, in `runtime/`.

mod function;
mod records;

use crate::ir::{Program, Record, Type};
use function::Writer;
use std::collections::BTreeMap;

/// The system where the program will run, when LLVM needs to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    Other,
}

impl System {
    /// Makes a function with large locals touch each page of the stack in
    /// order. On Windows, LLVM already does it by itself.
    fn attributes(self) -> &'static str {
        match self {
            Self::Windows => "",
            Self::Other => "\"probe-stack\"=\"inline-asm\" ",
        }
    }
}

/// What the functions of a program need to know about the rest of it.
struct Context<'a> {
    /// What each function gives back.
    results: BTreeMap<&'a str, Option<Type>>,
    records: &'a [Record],
    /// The bytes that each record takes in the stack.
    sizes: Vec<usize>,
}

/// What the program uses from LLVM and from the runtime.
const DECLARATIONS: &str = "\
declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)
declare ptr @llvm.frameaddress.p0(i32)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)
declare i32 @kariri_start(ptr, ptr, i64)
declare void @kariri_print_int(i64)
declare void @kariri_print_float(double)
declare void @kariri_print_bool(i1 zeroext)
declare void @kariri_print_text(ptr, i64)
declare void @kariri_join(ptr, ptr, i64, ptr, i64)
declare i32 @kariri_compare(ptr, i64, ptr, i64)
declare void @kariri_int_to_text(ptr, i64)
declare void @kariri_float_to_text(ptr, double)
declare void @kariri_bool_to_text(ptr, i1 zeroext)
declare void @kariri_stop(i32, i64, i64) cold noreturn
@kariri_stack_limit = external global i64

define internal i1 @equal.text({ ptr, i64 } %a, { ptr, i64 } %b) {
  %a0 = extractvalue { ptr, i64 } %a, 0
  %a1 = extractvalue { ptr, i64 } %a, 1
  %b0 = extractvalue { ptr, i64 } %b, 0
  %b1 = extractvalue { ptr, i64 } %b, 1
  %order = call i32 @kariri_compare(ptr %a0, i64 %a1, ptr %b0, i64 %b1)
  %same = icmp eq i32 %order, 0
  ret i1 %same
}
";

/// Gives the text of a program that starts at its function `main`. Errors
/// while it runs show `file`.
pub fn write(program: &Program, file: &str, system: System) -> String {
    let mut text = format!(
        "{DECLARATIONS}@file = private constant [{} x i8] c\"{}\"\n",
        file.len(),
        escaped(file)
    );
    let functions = program.functions.iter();
    let context = Context {
        results: functions.map(|f| (f.name.as_str(), f.result)).collect(),
        records: &program.records,
        sizes: records::sizes(&program.records),
    };
    text.push_str(&records::definitions(&program.records));
    for function in &program.functions {
        text.push('\n');
        text.push_str(&Writer::new(function, &context).write(system.attributes()));
    }
    text.push_str(&format!(
        "\ndefine i32 @main() {{\n  \
         %code = call i32 @kariri_start(ptr @kri.main, ptr @file, i64 {})\n  \
         ret i32 %code\n}}\n",
        file.len()
    ));
    text
}

/// Writes every byte that is not a plain letter, digit or mark as its number,
/// so that no file name can become LLVM code.
fn escaped(text: &str) -> String {
    let escape = |byte: u8| match byte {
        b'"' | b'\\' => format!("\\{byte:02X}"),
        b' '..=b'~' => char::from(byte).to_string(),
        _ => format!("\\{byte:02X}"),
    };
    text.bytes().map(escape).collect()
}

/// The type of a value on its way to another place. A record stays where it is,
/// and what travels is its address, because it can be large.
fn passed_name(ty: Type) -> String {
    match ty {
        Type::Record(_) => "ptr".to_string(),
        Type::Int | Type::Float | Type::Bool | Type::Text => type_name(ty),
    }
}

/// The type of a value in its place in memory.
fn type_name(ty: Type) -> String {
    let name = match ty {
        Type::Int => "i64",
        Type::Float => "double",
        Type::Bool => "i1",
        // Where the bytes are, and how many.
        Type::Text => "{ ptr, i64 }",
        Type::Record(record) => return format!("%{record}"),
    };
    name.to_string()
}
