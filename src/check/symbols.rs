//! Everything a file declares, collected before any body is checked.

use super::builtins::FUNCTIONS;
use super::facts::Cases;
use super::signature::{Param, Signature};
use super::suggest::closest;
use super::ty::Ty;
use crate::ast::{
    Access, Api, Field, Function, Item, ItemKind, Limits, Path, Route, Segment, Type, TypeBody,
    Variant,
};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::Keyword;
use std::collections::{BTreeMap, BTreeSet};

const PLAIN_TYPES: &[(&str, Ty)] = &[
    ("Int", Ty::Int),
    ("Float", Ty::Float),
    ("Str", Ty::Str),
    ("Email", Ty::Email),
    ("Bool", Ty::Bool),
    ("Time", Ty::Time),
    ("Duration", Ty::Duration),
    ("Money", Ty::Money),
    ("Id", Ty::Id),
    ("Unit", Ty::Unit),
    ("Response", Ty::Response),
    ("Request", Ty::Request),
    ("Secret", Ty::Secret),
];

/// Aliases can point at each other. Past this, they go in circles.
const MAX_ALIASES: usize = 16;

#[derive(Debug, Clone)]
pub enum Declared<'a> {
    Alias(&'a Type),
    Record(&'a [Field]),
    Table(&'a [Field]),
    Variants(&'a [Variant]),
    Actor(BTreeMap<&'a str, Signature>),
}

#[derive(Debug)]
pub struct Endpoint<'a> {
    pub method: Keyword,
    pub path: Path,
    pub route: &'a Route,
}

#[derive(Debug, Default)]
pub struct Symbols<'a> {
    pub types: BTreeMap<&'a str, Declared<'a>>,
    pub functions: BTreeMap<&'a str, Signature>,
    /// What tests can replace: `ai` functions and access checks.
    pub mocks: BTreeMap<&'a str, Ty>,
    pub endpoints: Vec<Endpoint<'a>>,
}

impl<'a> Symbols<'a> {
    pub fn collect(items: &'a [Item]) -> Result<Self> {
        let mut symbols = Self::default();
        for item in items {
            symbols.declare_type(item)?;
        }
        for item in items {
            symbols.declare_calls(item)?;
        }
        for item in items {
            if let ItemKind::Api(api) = &item.kind {
                symbols.declare_check(api, item.position)?;
            }
        }
        Ok(symbols)
    }

    fn declare_type(&mut self, item: &'a Item) -> Result<()> {
        let (name, declared) = match &item.kind {
            ItemKind::Type { name, body } => (name, declared_body(body)),
            ItemKind::Table { name, fields } => (name, Declared::Table(fields)),
            ItemKind::Actor(actor) => (&actor.name, Declared::Actor(BTreeMap::new())),
            _ => return Ok(()),
        };
        let is_plain = PLAIN_TYPES.iter().any(|(plain, _)| plain == name);
        if is_plain || self.types.insert(name, declared).is_some() {
            return Err(already_declared(item.position, name));
        }
        Ok(())
    }

    fn declare_calls(&mut self, item: &'a Item) -> Result<()> {
        let (name, signature) = match &item.kind {
            ItemKind::Function(function) => {
                (&function.name, self.function(function, item.position)?)
            }
            ItemKind::Ai(ai) => {
                let result = self.resolve(&ai.result, item.position)?;
                self.mocks.insert(&ai.name, result.clone());
                let params = self.params(&ai.params)?;
                (&ai.name, by_order(params, Ty::fallible(result)))
            }
            ItemKind::Queue(queue) => {
                let params = self.params(&queue.params)?;
                (&queue.name, by_order(params, Ty::fallible(Ty::Unit)))
            }
            ItemKind::Actor(actor) => {
                let mut functions = BTreeMap::new();
                for function in &actor.functions {
                    let signature = self.function(function, item.position)?;
                    if functions
                        .insert(function.name.as_str(), signature)
                        .is_some()
                    {
                        return Err(already_declared(item.position, &function.name));
                    }
                }
                self.types.insert(&actor.name, Declared::Actor(functions));
                return Ok(());
            }
            ItemKind::Api(api) => return self.declare_endpoints(api),
            _ => return Ok(()),
        };
        let is_builtin = FUNCTIONS.contains(&name.as_str());
        if is_builtin || self.functions.insert(name, signature).is_some() {
            return Err(already_declared(item.position, name));
        }
        Ok(())
    }

    /// The check of an `api` takes the request and gives back who is calling.
    fn declare_check(&mut self, api: &'a Api, position: Position) -> Result<()> {
        let Access::Auth(name) = &api.access else {
            return Ok(());
        };
        let caller = self.functions.get(name.as_str()).and_then(|check| {
            match (check.params.as_slice(), &check.result) {
                ([request], Ty::Fallible(caller)) if request.ty == Ty::Request => Some(caller),
                _ => None,
            }
        });
        let Some(caller) = caller else {
            return Err(
                Diagnostic::new(position, format!("`{name}` cannot check who is calling"))
                    .with_help(format!("declare `fn {name}(request: Request) -> User!`")),
            );
        };
        self.mocks.insert(name, Ty::clone(caller));
        Ok(())
    }

    fn declare_endpoints(&mut self, api: &'a Api) -> Result<()> {
        for route in &api.routes {
            let path: Path = api.path.iter().chain(&route.path).cloned().collect();
            if self.endpoint(route.method, &path).is_some() {
                return Err(Diagnostic::new(
                    route.position,
                    "another route already answers this method and path",
                ));
            }
            self.endpoints.push(Endpoint {
                method: route.method,
                path,
                route,
            });
        }
        Ok(())
    }

    /// Finds the route that answers a request. A parameter matches any name.
    pub fn endpoint(&self, method: Keyword, path: &Path) -> Option<&Endpoint<'a>> {
        let matches = |(ours, theirs): (&Segment, &Segment)| match (ours, theirs) {
            (Segment::Fixed(a), Segment::Fixed(b)) => a == b,
            (Segment::Param(_), Segment::Param(_)) => true,
            _ => false,
        };
        self.endpoints.iter().find(|endpoint| {
            endpoint.method == method
                && endpoint.path.len() == path.len()
                && endpoint.path.iter().zip(path).all(matches)
        })
    }

    pub fn function(&self, function: &Function, position: Position) -> Result<Signature> {
        let result = self.result(function.result.as_ref(), position)?;
        Ok(by_order(self.params(&function.params)?, result))
    }

    pub fn result(&self, result: Option<&Type>, position: Position) -> Result<Ty> {
        result.map_or(Ok(Ty::Unit), |ty| self.resolve(ty, position))
    }

    pub fn params(&self, fields: &[Field]) -> Result<Vec<Param>> {
        fields.iter().map(|field| self.param(field)).collect()
    }

    fn param(&self, field: &Field) -> Result<Param> {
        let ty = self.resolve(&field.ty, field.position)?;
        Ok(Param {
            name: field.name.clone(),
            required: field.default.is_none() && !matches!(ty, Ty::Optional(_)),
            ty,
        })
    }

    pub fn resolve(&self, ty: &Type, position: Position) -> Result<Ty> {
        self.resolve_within(ty, position, MAX_ALIASES)
    }

    fn resolve_within(&self, ty: &Type, position: Position, aliases: usize) -> Result<Ty> {
        let inner = |ty: &Type| self.resolve_within(ty, position, aliases);
        match ty {
            Type::List(item) => inner(item).map(Ty::list),
            Type::Map(key, value) => {
                let key = inner(key)?;
                if !self.can_be_key(&key) {
                    return Err(Diagnostic::new(
                        position,
                        format!("{key} cannot be the key of a map"),
                    ));
                }
                Ok(Ty::Map(Box::new(key), Box::new(inner(value)?)))
            }
            Type::Optional(ty) => inner(ty).map(Ty::optional),
            Type::Fallible(ty) => inner(ty).map(Ty::fallible),
            Type::Tuple(parts) => {
                let parts = parts.iter().map(inner).collect::<Result<Vec<_>>>()?;
                if parts.iter().any(Ty::holds_tuple) {
                    return Err(nested_tuple(position));
                }
                Ok(Ty::Tuple(parts))
            }
            Type::Record(_) => Err(Diagnostic::new(position, "this record needs a name")
                .with_help("declare it with `type Name = { ... }` and use the name here")),
            Type::Named { name, limits } => {
                let ty = self.named(name, position, aliases)?;
                if let Some(limits) = limits {
                    check_limits(&ty, limits, position)?;
                }
                Ok(ty)
            }
        }
    }

    fn named(&self, name: &str, position: Position, aliases: usize) -> Result<Ty> {
        if let Some((_, plain)) = PLAIN_TYPES.iter().find(|(plain, _)| *plain == name) {
            return Ok(plain.clone());
        }
        match self.types.get(name) {
            Some(Declared::Alias(_)) if aliases == 0 => Err(Diagnostic::new(
                position,
                format!("type `{name}` refers to itself"),
            )),
            Some(Declared::Alias(ty)) => self.resolve_within(ty, position, aliases - 1),
            Some(Declared::Actor(_)) => Ok(Ty::Actor(name.to_string())),
            Some(_) => Ok(Ty::Named(name.to_string())),
            None => {
                let plain = PLAIN_TYPES.iter().map(|(plain, _)| *plain);
                let known = plain.chain(self.types.keys().copied());
                Err(unknown("type", name, position, known))
            }
        }
    }

    pub fn can_be_key(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Named(name) => self.is_choice(name),
            _ => ty.is_plain(),
        }
    }

    /// Whether a Secret would leave with the value, however deep it is.
    pub fn holds_secret(&self, ty: &Ty) -> bool {
        let mut seen = BTreeSet::new();
        let mut pending = vec![ty.clone()];
        while let Some(ty) = pending.pop() {
            match ty {
                Ty::Secret => return true,
                Ty::List(inner) | Ty::Optional(inner) | Ty::Fallible(inner) => pending.push(*inner),
                Ty::Map(_, value) => pending.push(*value),
                Ty::Tuple(parts) => pending.extend(parts),
                Ty::Named(name) if seen.insert(name.clone()) => {
                    let variants = self.variants(&name).iter().flat_map(|v| &v.fields);
                    let fields = self.fields(&name).iter().chain(variants);
                    pending.extend(
                        fields
                            .filter_map(|field| self.param(field).ok())
                            .map(|p| p.ty),
                    );
                }
                _ => {}
            }
        }
        false
    }

    /// Whether the type is a set of variants that carry nothing.
    pub fn is_choice(&self, name: &str) -> bool {
        let variants = self.variants(name);
        !variants.is_empty() && variants.iter().all(|variant| variant.fields.is_empty())
    }

    pub fn is_table(&self, name: &str) -> bool {
        matches!(self.types.get(name), Some(Declared::Table(_)))
    }

    /// The fields of a record or a table row.
    pub fn fields(&self, name: &str) -> &'a [Field] {
        match self.types.get(name) {
            Some(Declared::Record(fields) | Declared::Table(fields)) => fields,
            _ => &[],
        }
    }

    pub fn variants(&self, name: &str) -> &'a [Variant] {
        match self.types.get(name) {
            Some(Declared::Variants(variants)) => variants,
            _ => &[],
        }
    }

    /// What it takes to build a record or a row. The database gives the `id`.
    pub fn constructor(&self, name: &str) -> Signature {
        let is_table = self.is_table(name);
        let mut signature = self.by_field(self.fields(name), Ty::Named(name.to_string()));
        for param in &mut signature.params {
            param.required &= !(is_table && param.name == "id");
        }
        signature
    }

    /// What it takes to build each record of the file.
    pub fn records(&self) -> BTreeMap<String, Signature> {
        let types = self.types.iter();
        let records = types.filter(|(_, declared)| matches!(declared, Declared::Record(_)));
        records
            .map(|(name, _)| (name.to_string(), self.constructor(name)))
            .collect()
    }

    /// What it takes to build each variant of the file, by the type it is of.
    pub fn choices(&self) -> BTreeMap<String, Cases> {
        let mut choices = BTreeMap::new();
        for name in self.types.keys() {
            let result = || Ty::Named(name.to_string());
            let variants = self.variants(name).iter();
            let cases = variants.map(|v| (v.name.clone(), self.by_field(&v.fields, result())));
            choices.insert(name.to_string(), cases.collect());
        }
        choices
    }

    /// A change to rows of a table: any fields except the `id`.
    pub fn update(&self, name: &str, result: Ty) -> Signature {
        let mut signature = self.by_field(self.fields(name), Ty::fallible(result));
        signature.params.retain(|param| param.name != "id");
        for param in &mut signature.params {
            param.required = false;
        }
        signature
    }

    /// Fields that do not resolve have an error of their own in the declaration.
    pub fn by_field(&self, fields: &[Field], result: Ty) -> Signature {
        Signature {
            params: fields.iter().filter_map(|f| self.param(f).ok()).collect(),
            result,
            by_name: true,
        }
    }

    /// The types that have a variant with this name.
    pub fn types_with_variant<'s>(
        &'s self,
        variant: &'s str,
    ) -> impl Iterator<Item = &'a str> + 's {
        self.types
            .keys()
            .copied()
            .filter(move |name| self.variants(name).iter().any(|v| v.name == variant))
    }
}

fn check_limits(ty: &Ty, limits: &Limits, position: Position) -> Result<()> {
    if !matches!(ty, Ty::Int | Ty::Str) {
        return Err(Diagnostic::new(position, format!("{ty} has no limits"))
            .with_help("only Int and Str do, as in `Str(1..200)`"));
    }
    match (limits.min.parse::<i64>(), limits.max.parse::<i64>()) {
        (Ok(min), Ok(max)) if min <= max => Ok(()),
        (Ok(_), Ok(_)) => Err(Diagnostic::new(position, "the limits are out of order")),
        _ => Err(Diagnostic::new(position, "this limit is too large")),
    }
}

fn declared_body(body: &TypeBody) -> Declared<'_> {
    match body {
        TypeBody::Alias(Type::Record(fields)) => Declared::Record(fields),
        TypeBody::Alias(ty) => Declared::Alias(ty),
        TypeBody::Variants(variants) => Declared::Variants(variants),
    }
}

fn by_order(params: Vec<Param>, result: Ty) -> Signature {
    Signature {
        params,
        result,
        by_name: false,
    }
}

/// Tuples hold no other tuple, or their types could double at each step.
pub fn nested_tuple(position: Position) -> Diagnostic {
    Diagnostic::new(position, "a tuple cannot hold another")
        .with_help("declare a record: `type Name = { a: Int, b: Str }`")
}

fn already_declared(position: Position, name: &str) -> Diagnostic {
    Diagnostic::new(position, format!("`{name}` is already declared"))
}

/// An error about a name that does not exist, with the closest one that does.
pub fn unknown<'n>(
    what: &str,
    name: &str,
    position: Position,
    known: impl Iterator<Item = &'n str>,
) -> Diagnostic {
    let error = Diagnostic::new(position, format!("unknown {what} `{name}`"));
    match closest(name, known) {
        Some(close) => error.with_help(format!("did you mean `{close}`?")),
        None => error,
    }
}
