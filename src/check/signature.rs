//! What a call accepts and returns.

use super::ty::Ty;

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    pub params: Vec<Param>,
    pub result: Ty,
    /// Arguments are matched by name, never by order: records, rows and routes.
    pub by_name: bool,
}

impl Signature {
    /// A built-in whose arguments are given in order and are all required.
    pub fn of(params: &[(&str, Ty)], result: Ty) -> Self {
        let params = params
            .iter()
            .map(|(name, ty)| Param {
                name: (*name).to_string(),
                ty: ty.clone(),
                required: true,
            })
            .collect();
        Self {
            params,
            result,
            by_name: false,
        }
    }

    #[must_use]
    pub fn with_optional(mut self, name: &str, ty: Ty) -> Self {
        self.params.push(Param {
            name: name.to_string(),
            ty,
            required: false,
        });
        self
    }
}
