//! What the checker learns about each expression, for the steps after it.

use super::signature::Signature;
use super::ty::Ty;
use crate::ast::ExprId;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct Facts {
    types: BTreeMap<ExprId, Ty>,
    meanings: BTreeMap<ExprId, Meaning>,
    /// Where each argument goes in the parameters of what is called.
    arguments: BTreeMap<ExprId, usize>,
    functions: BTreeMap<String, Signature>,
    records: BTreeMap<String, Signature>,
    choices: BTreeMap<String, Cases>,
}

/// The variants of a type, in the order they are declared, and what each holds.
pub type Cases = Vec<(String, Signature)>;

/// What a bare name refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meaning {
    Variable,
    /// A function of the file, an `ai` or a `queue`.
    Function,
    /// A function that comes with the language, such as `print`.
    Builtin,
    /// Builds a record or a row.
    Constructor,
    /// A case of the type with this name.
    Variant(String),
    Table,
    Actor,
    Module,
}

impl Facts {
    /// The type of a value. A name that is only called has none, and neither
    /// has a function written with `=>`.
    pub fn ty(&self, id: ExprId) -> Option<&Ty> {
        self.types.get(&id)
    }

    /// What a name means. Other expressions have no meaning of their own.
    pub fn meaning(&self, id: ExprId) -> Option<&Meaning> {
        self.meanings.get(&id)
    }

    /// The place, from zero, of the parameter that receives this argument.
    pub fn parameter(&self, argument: ExprId) -> Option<usize> {
        self.arguments.get(&argument).copied()
    }

    /// What a function of the file accepts and returns.
    pub fn function(&self, name: &str) -> Option<&Signature> {
        self.functions.get(name)
    }

    /// The fields of a record of the file, in the order they are declared.
    pub fn record(&self, name: &str) -> Option<&Signature> {
        self.records.get(name)
    }

    /// The variants of a type of the file. Other types have none.
    pub fn cases(&self, ty: &Ty) -> &[(String, Signature)] {
        match ty {
            Ty::Named(name) => self.choices.get(name).map_or(&[], Vec::as_slice),
            _ => &[],
        }
    }

    pub(super) fn set_choices(&mut self, choices: BTreeMap<String, Cases>) {
        self.choices = choices;
    }

    pub(super) fn set_records(&mut self, records: BTreeMap<String, Signature>) {
        self.records = records;
    }

    pub(super) fn set_functions(&mut self, functions: &BTreeMap<&str, Signature>) {
        let owned = functions.iter();
        self.functions = owned
            .map(|(name, s)| (name.to_string(), s.clone()))
            .collect();
    }

    pub(super) fn set_parameter(&mut self, argument: ExprId, at: usize) {
        self.arguments.insert(argument, at);
    }

    pub(super) fn set_type(&mut self, id: ExprId, ty: &Ty) {
        self.types.insert(id, ty.clone());
    }

    pub(super) fn set_meaning(&mut self, id: ExprId, meaning: Meaning) {
        self.meanings.insert(id, meaning);
    }

    pub(super) fn append(&mut self, mut other: Self) {
        self.types.append(&mut other.types);
        self.meanings.append(&mut other.meanings);
        self.arguments.append(&mut other.arguments);
    }
}
