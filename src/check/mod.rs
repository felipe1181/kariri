//! Checks names and types. Each declaration reports its first error, so one
//! run shows every independent mistake and no consequence of another.

mod builtins;
mod calls;
mod effects;
mod expressions;
mod facts;
mod items;
mod matching;
mod methods;
mod mismatch;
mod names;
mod operators;
mod scope;
pub mod signature;
mod statements;
mod suggest;
mod symbols;
pub mod ty;

use crate::ast::{Item, ItemKind};
use crate::diagnostic::Diagnostic;
use effects::{unsafe_calls, Effects};
pub use facts::{Facts, Meaning};
use scope::Scopes;
use symbols::Symbols;
use ty::Ty;

/// Gives what it learned about a correct program, or its errors.
pub fn check(items: &[Item]) -> Result<Facts, Vec<Diagnostic>> {
    let symbols = match Symbols::collect(items) {
        Ok(symbols) => symbols,
        Err(error) => return Err(vec![error]),
    };
    let mut errors = Vec::new();
    let mut effects = Vec::new();
    let mut facts = Facts::default();
    facts.set_functions(&symbols.functions);
    facts.set_records(symbols.records());
    facts.set_choices(symbols.choices());
    for item in items {
        let mut checker = Checker::new(&symbols);
        errors.extend(checker.item(item).err());
        effects.push((callable_name(item), checker.effects));
        facts.append(checker.facts);
    }
    errors.extend(unsafe_calls(&effects));
    if errors.is_empty() {
        Ok(facts)
    } else {
        Err(errors)
    }
}

fn callable_name(item: &Item) -> Option<&str> {
    match &item.kind {
        ItemKind::Function(function) => Some(&function.name),
        ItemKind::Ai(ai) => Some(&ai.name),
        _ => None,
    }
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
    in_atomic: bool,
    effects: Effects,
    facts: Facts,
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
            in_atomic: false,
            effects: Effects::default(),
            facts: Facts::default(),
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
