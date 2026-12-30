//! What the checker learns about each expression, for the steps after it.

use super::ty::Ty;
use crate::ast::ExprId;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct Facts {
    types: BTreeMap<ExprId, Ty>,
    meanings: BTreeMap<ExprId, Meaning>,
}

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

    pub(super) fn set_type(&mut self, id: ExprId, ty: &Ty) {
        self.types.insert(id, ty.clone());
    }

    pub(super) fn set_meaning(&mut self, id: ExprId, meaning: Meaning) {
        self.meanings.insert(id, meaning);
    }

    pub(super) fn append(&mut self, mut other: Self) {
        self.types.append(&mut other.types);
        self.meanings.append(&mut other.meanings);
    }
}
