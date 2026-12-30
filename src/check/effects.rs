//! Keeps what cannot be undone out of `atomic`, even behind other functions.

use crate::diagnostic::{Diagnostic, Position};
use std::collections::{BTreeMap, BTreeSet};

/// What one declaration does that a transaction cannot undo.
#[derive(Debug, Default)]
pub struct Effects {
    /// Uses the network, a model or an actor.
    pub leaves_database: bool,
    pub calls: BTreeSet<String>,
    /// Calls made inside `atomic`.
    pub atomic_calls: Vec<(Position, String)>,
}

/// Finds the calls inside `atomic` that end up leaving the database.
pub fn unsafe_calls(effects: &[(Option<&str>, Effects)]) -> Vec<Diagnostic> {
    let named: BTreeMap<&str, &Effects> = effects
        .iter()
        .filter_map(|(name, effects)| name.map(|name| (name, effects)))
        .collect();
    let calls = effects
        .iter()
        .flat_map(|(_, effects)| &effects.atomic_calls);
    calls
        .filter(|(_, name)| leaves_database(name, &named))
        .map(|(position, name)| not_undone(*position, &format!("`{name}`")))
        .collect()
}

fn leaves_database(name: &str, named: &BTreeMap<&str, &Effects>) -> bool {
    let mut seen = BTreeSet::new();
    let mut pending = vec![name];
    while let Some(name) = pending.pop() {
        let Some(effects) = named.get(name) else {
            continue;
        };
        if effects.leaves_database {
            return true;
        }
        if seen.insert(name) {
            pending.extend(effects.calls.iter().map(String::as_str));
        }
    }
    false
}

pub fn not_undone(position: Position, what: &str) -> Diagnostic {
    let message = format!("{what} leaves the database, and `atomic` cannot undo it");
    Diagnostic::new(position, message)
        .with_help("call it before or after, or from a queue, which waits for `atomic` to finish")
}
