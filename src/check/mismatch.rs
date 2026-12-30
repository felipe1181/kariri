//! Explains a value of the wrong type and how to turn it into the right one.

use super::ty::Ty;
use crate::diagnostic::{Diagnostic, Position};

pub fn mismatch(position: Position, expected: &Ty, found: &Ty) -> Diagnostic {
    let error = Diagnostic::new(position, format!("expected {expected}, found {found}"));
    match conversion(expected, found) {
        Some(help) => error.with_help(help),
        None => error,
    }
}

fn conversion(expected: &Ty, found: &Ty) -> Option<String> {
    if let Some(help) = unwrapping(found) {
        return Some(help.to_string());
    }
    let method = match (expected.core(), found) {
        (Ty::Str, Ty::Secret) => return None,
        (Ty::Str, _) if found.is_plain() => "to_str()",
        (Ty::Int, Ty::Str | Ty::Float) => "to_int()",
        (Ty::Float, Ty::Str | Ty::Int) => "to_float()",
        (Ty::Email, Ty::Str) => "to_email()",
        (Ty::Id, Ty::Str) => "to_id()",
        (_, Ty::Unit) => return Some("an `if` without `else` and a loop give no value".into()),
        _ => return None,
    };
    let failure = if *found == Ty::Str { "?" } else { "" };
    Some(format!("convert it with `.{method}{failure}`"))
}

/// How to reach the value under `!` or `?`.
pub fn unwrapping(ty: &Ty) -> Option<&'static str> {
    match ty {
        Ty::Fallible(_) | Ty::Query(_) => {
            Some("it may fail: add `?` to hand the failure to the caller, or `.or(value)`")
        }
        Ty::Optional(_) => Some("it may be absent: use `.or(value)` or `if x is some(value)`"),
        _ => None,
    }
}
