//! Checks names and types. Each declaration reports its first error, so one
//! run shows every independent mistake and no consequence of another.

mod builtins;
mod calls;
mod expressions;
mod items;
mod matching;
mod methods;
mod mismatch;
mod names;
mod operators;
mod scope;
mod signature;
mod statements;
mod suggest;
mod symbols;
mod ty;

use crate::ast::Item;
use crate::diagnostic::Diagnostic;
use scope::Scopes;
use symbols::Symbols;
use ty::Ty;

pub fn check(items: &[Item]) -> Vec<Diagnostic> {
    let symbols = match Symbols::collect(items) {
        Ok(symbols) => symbols,
        Err(error) => return vec![error],
    };
    items
        .iter()
        .filter_map(|item| Checker::new(&symbols).item(item).err())
        .collect()
}

/// Checks one declaration.
struct Checker<'a> {
    symbols: &'a Symbols<'a>,
    scopes: Scopes,
    /// What `return` must give back. `None` where nothing is returned.
    result: Option<Ty>,
    /// Whether `?` has somewhere to send a failure.
    can_fail: bool,
    /// Whether `break` and `continue` have a loop to act on.
    in_loop: bool,
    /// `mock` and calls to routes exist only in tests.
    in_test: bool,
}

impl<'a> Checker<'a> {
    fn new(symbols: &'a Symbols<'a>) -> Self {
        Self {
            symbols,
            scopes: Scopes::new(),
            result: None,
            can_fail: true,
            in_loop: false,
            in_test: false,
        }
    }
}

/// What the code around an expression does with its value.
#[derive(Clone, Copy)]
enum Want<'t> {
    /// Uses it. The type, when known, guides literals and variants.
    Value(Option<&'t Ty>),
    /// Drops it.
    Nothing,
}
