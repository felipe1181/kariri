//! The variables visible at a point of the program.

use super::ty::Ty;
use crate::diagnostic::{Diagnostic, Position, Result};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
struct Variable {
    ty: Ty,
    mutable: bool,
}

pub struct Scopes {
    /// Innermost last.
    levels: Vec<BTreeMap<String, Variable>>,
    /// Levels below this one belong to another task and cannot change.
    shared: usize,
}

impl Scopes {
    pub fn new() -> Self {
        Self {
            levels: vec![BTreeMap::new()],
            shared: 0,
        }
    }

    pub fn open(&mut self) {
        self.levels.push(BTreeMap::new());
    }

    pub fn close(&mut self) {
        self.levels.pop();
    }

    /// Starts code that may run in parallel or more than once. It can read outer
    /// variables but not change them. Returns what `end_task` needs.
    pub fn start_task(&mut self) -> usize {
        std::mem::replace(&mut self.shared, self.levels.len())
    }

    pub fn end_task(&mut self, before: usize) {
        self.shared = before;
    }

    pub fn declare(&mut self, position: Position, name: &str, ty: Ty, mutable: bool) -> Result<()> {
        let Some(level) = self.levels.last_mut() else {
            return Ok(());
        };
        let variable = Variable { ty, mutable };
        if level.insert(name.to_string(), variable).is_some() {
            return Err(Diagnostic::new(
                position,
                format!("`{name}` already exists here"),
            ));
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Ty> {
        self.levels
            .iter()
            .rev()
            .find_map(|level| level.get(name))
            .map(|variable| &variable.ty)
    }

    /// Fails if the variable cannot be changed from here.
    pub fn check_mutable(&self, position: Position, name: &str) -> Result<()> {
        let found = self
            .levels
            .iter()
            .enumerate()
            .rev()
            .find_map(|(depth, level)| level.get(name).map(|variable| (depth, variable)));
        match found {
            Some((_, variable)) if !variable.mutable => {
                Err(Diagnostic::new(position, format!("`{name}` cannot change"))
                    .with_help(format!("declare it with `var {name}`")))
            }
            Some((depth, _)) if depth < self.shared => Err(Diagnostic::new(
                position,
                format!(
                    "`{name}` cannot change here: this code may run in parallel or more than once"
                ),
            )
            .with_help("make the new value the result of the code, and use it outside")),
            _ => Ok(()),
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.levels
            .iter()
            .flat_map(|l| l.keys().map(String::as_str))
    }
}
