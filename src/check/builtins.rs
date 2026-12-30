//! Functions and modules that every program has.

use super::mismatch::mismatch;
use super::signature::Signature;
use super::ty::{Module, Ty};
use super::Checker;
use crate::ast::Argument;
use crate::diagnostic::{Diagnostic, Position, Result};

pub const FUNCTIONS: &[&str] = &["now", "env", "fail", "print", "max", "min"];

const URL: (&str, Ty) = ("url", Ty::Str);
const BODY: (&str, Ty) = ("body", Ty::Str);

pub fn module(name: &str) -> Option<Module> {
    match name {
        "http" => Some(Module::Http),
        "mail" => Some(Module::Mail),
        _ => None,
    }
}

pub fn module_functions(module: Module) -> Vec<(&'static str, Signature)> {
    match module {
        Module::Http => {
            let headers = Ty::Map(Box::new(Ty::Str), Box::new(Ty::Str));
            let request = |params: &[(&str, Ty)]| {
                Signature::of(params, Ty::fallible(Ty::Response))
                    .with_optional("timeout", Ty::Duration)
                    .with_optional("headers", headers.clone())
                    .with_optional("token", Ty::Secret)
            };
            vec![
                ("get", request(&[URL])),
                ("delete", request(&[URL])),
                ("post", request(&[URL, BODY])),
                ("put", request(&[URL, BODY])),
                ("patch", request(&[URL, BODY])),
            ]
        }
        Module::Mail => vec![(
            "send",
            Signature::of(
                &[("to", Ty::Email), ("subject", Ty::Str), ("body", Ty::Str)],
                Ty::fallible(Ty::Unit),
            ),
        )],
    }
}

impl Checker<'_> {
    pub(super) fn builtin(
        &mut self,
        position: Position,
        name: &str,
        args: &[Argument],
    ) -> Result<Ty> {
        let signature = match name {
            "now" => Signature::of(&[], Ty::Time),
            "env" => Signature::of(&[("name", Ty::Str)], Ty::Secret),
            "fail" => {
                self.require_can_fail(position)?;
                Signature::of(&[("message", Ty::Str)], Ty::Never).with_optional("status", Ty::Int)
            }
            "print" => return self.print(position, args),
            _ => return self.extreme(position, name, args),
        };
        self.arguments(position, name, &signature, args)
    }

    fn print(&mut self, position: Position, args: &[Argument]) -> Result<Ty> {
        let [Argument { name: None, value }] = args else {
            return Err(Diagnostic::new(position, "`print` takes one value"));
        };
        let ty = self.value(value, None)?;
        if !self.symbols.can_be_key(&ty) {
            return Err(mismatch(value.position, &Ty::Str, &ty));
        }
        Ok(Ty::Unit)
    }

    /// `max` and `min`.
    fn extreme(&mut self, position: Position, name: &str, args: &[Argument]) -> Result<Ty> {
        let [Argument {
            name: None,
            value: a,
        }, Argument {
            name: None,
            value: b,
        }] = args
        else {
            return Err(
                Diagnostic::new(position, format!("`{name}` takes two values"))
                    .with_help(format!("for a list, use `list.{name}`")),
            );
        };
        let (left, right) = self.operands(a, b)?;
        if !left.has_order() {
            return Err(mismatch(a.position, &Ty::Int, &left));
        }
        let found = right.clone();
        left.clone()
            .join(right)
            .ok_or_else(|| mismatch(b.position, &left, &found))
    }
}
