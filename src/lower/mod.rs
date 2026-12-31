//! Turns a checked program into its intermediate representation.
//!
//! It decides the order in which things run and where the program can stop. It
//! never works out a type: the checker already did.

mod builder;
mod expressions;
mod matching;
mod places;
mod statements;
mod types;

use crate::ast::{self, ExprId, Item, ItemKind, TypeBody};
use crate::check::signature::Param;
use crate::check::ty::Ty;
use crate::check::Facts;
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::ir::{verify, Broken, Function, LocalId, Operand, Program, Type};
use builder::{Builder, Label};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use types::Types;

/// Locals, instructions and arguments that one program can have. A short call
/// can stand for many default values, so the size of the source is no limit.
const MAX_SIZE: usize = 1_000_000;

const REPORT: &str = "report it at https://github.com/felipe1181/kariri/issues";

/// Gives the program, or the first error of each declaration.
pub fn lower(items: &[Item], facts: &Facts) -> std::result::Result<Program, Vec<Diagnostic>> {
    let shared = Shared {
        facts,
        room: Cell::new(MAX_SIZE),
        types: Types::new(facts),
    };
    let mut functions = Vec::new();
    let mut errors = Vec::new();
    for item in items {
        match lower_item(item, &shared) {
            Ok(lowered) => functions.extend(lowered),
            Err(error) => errors.push(error),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let (records, lists) = shared.types.finish();
    let program = Program {
        records,
        lists,
        functions,
    };
    match verify(&program) {
        Ok(()) => Ok(program),
        Err(broken) => Err(vec![report(items, &broken)]),
    }
}

/// What every function of a program uses.
struct Shared<'a> {
    facts: &'a Facts,
    /// How much more the program can grow.
    room: Cell<usize>,
    types: Types<'a>,
}

/// Shows a mistake of the compiler at the function where it is.
fn report(items: &[Item], broken: &Broken) -> Diagnostic {
    let Broken { function, reason } = broken;
    let source_name = function.split('.').next().unwrap_or(function);
    let item = items.iter().find(
        |item| matches!(&item.kind, ItemKind::Function(function) if function.name == source_name),
    );
    let position = item.map_or(Position { line: 1, column: 1 }, |item| item.position);
    Diagnostic::new(
        position,
        format!("the compiler made a mistake in the function {function}: {reason}"),
    )
    .with_help(REPORT)
}

/// Confirms that the program has a function `main` where it can start.
pub fn check_main(items: &[Item]) -> Result<()> {
    let functions = items.iter().filter_map(|item| match &item.kind {
        ItemKind::Function(function) => Some((item.position, function)),
        _ => None,
    });
    let mut named_main = functions.filter(|(_, function)| function.name == "main");
    let Some((position, main)) = named_main.next() else {
        let start = Position { line: 1, column: 1 };
        return Err(Diagnostic::new(start, "this file has no main function")
            .with_help("add `fn main() { ... }`"));
    };
    let gives_nothing = main.result.as_ref().is_none_or(gives_unit);
    if main.params.is_empty() && gives_nothing {
        return Ok(());
    }
    Err(Diagnostic::new(
        position,
        "main takes nothing and returns nothing or Unit!",
    ))
}

fn gives_unit(ty: &ast::Type) -> bool {
    match ty {
        ast::Type::Fallible(ty) => gives_unit(ty),
        ast::Type::Named { name, .. } => name == "Unit",
        _ => false,
    }
}

fn lower_item<'a>(item: &'a Item, shared: &'a Shared<'a>) -> Result<Vec<Function>> {
    let what = match &item.kind {
        ItemKind::Function(function) => return lower_function(function, item.position, shared),
        ItemKind::Type {
            name,
            body: TypeBody::Alias(ast::Type::Record(fields)),
        } => {
            let Some(signature) = shared.facts.record(name) else {
                return Err(mistake(item.position, "a record was not declared"));
            };
            return lower_defaults(&record_owner(name), fields, &signature.params, shared);
        }
        ItemKind::Type {
            name,
            body: TypeBody::Variants(variants),
        } => return lower_variants(name, variants, shared),
        // Other types have no code, and tests are not part of the program.
        ItemKind::Type { .. } | ItemKind::Test { .. } => return Ok(Vec::new()),
        ItemKind::Table { .. } => "`table`",
        ItemKind::Ai(_) => "`ai`",
        ItemKind::Api(_) => "`api`",
        ItemKind::Queue(_) => "`queue`",
        ItemKind::Cron { .. } => "`cron`",
        ItemKind::Actor(_) => "`actor`",
    };
    Err(cannot_run_yet(item.position, what))
}

/// Gives the function and one more for each default value of its parameters.
fn lower_function<'a>(
    function: &'a ast::Function,
    position: Position,
    shared: &'a Shared<'a>,
) -> Result<Vec<Function>> {
    let Some(signature) = shared.facts.function(&function.name) else {
        return Err(mistake(position, "a function has no signature"));
    };
    let mut lowered = lower_defaults(&function.name, &function.params, &signature.params, shared)?;
    let mut lowerer = Lowerer::new(shared);
    lowerer.params(&function.params, &signature.params)?;
    let result = match &signature.result {
        Ty::Unit => None,
        ty => Some(shared.types.of(ty, position)?),
    };
    let value = lowerer.block(&function.body)?;
    lowerer.give_back(result.and(value));
    let name = function.name.clone();
    lowered.push(lowerer.finish(name, function.params.len(), result, position)?);
    Ok(lowered)
}

/// Gives the default values of what each variant holds.
fn lower_variants<'a>(
    name: &str,
    variants: &'a [ast::Variant],
    shared: &'a Shared<'a>,
) -> Result<Vec<Function>> {
    let mut lowered = Vec::new();
    let cases = shared.facts.cases(&Ty::Named(name.to_string()));
    for (variant, (case, signature)) in variants.iter().zip(cases) {
        let owner = variant_owner(name, case);
        let params = &signature.params;
        lowered.extend(lower_defaults(&owner, &variant.fields, params, shared)?);
    }
    Ok(lowered)
}

/// Gives one function for each default value, which receives what is declared
/// before it. `owner` is what is called.
fn lower_defaults<'a>(
    owner: &str,
    fields: &'a [ast::Field],
    params: &[Param],
    shared: &'a Shared<'a>,
) -> Result<Vec<Function>> {
    let mut lowered = Vec::new();
    for (at, (field, param)) in fields.iter().zip(params).enumerate() {
        let Some(default) = &field.default else {
            continue;
        };
        let mut lowerer = Lowerer::new(shared);
        lowerer.params(fields.iter().take(at), params)?;
        lowerer.check_size(field.position)?;
        let value = lowerer.operand(default)?;
        lowerer.give_back(Some(value));
        let name = default_name(owner, &field.name);
        let result = Some(shared.types.of(&param.ty, field.position)?);
        lowered.push(lowerer.finish(name, at, result, field.position)?);
    }
    Ok(lowered)
}

/// No name in the source has a dot, so this one is never taken.
fn default_name(owner: &str, param: &str) -> String {
    format!("{owner}.{param}")
}

/// The owner of the default values of a record. A function can have the same
/// name as a record, and this keeps them apart.
fn record_owner(record: &str) -> String {
    format!("{record}.new")
}

/// The owner of the default values of a variant.
fn variant_owner(ty: &str, variant: &str) -> String {
    format!("{ty}.{variant}")
}

/// Where `continue` and `break` go.
#[derive(Clone, Copy)]
struct Loop {
    next: Label,
    after: Label,
}

/// Writes one function.
struct Lowerer<'a> {
    facts: &'a Facts,
    types: &'a Types<'a>,
    builder: Builder<'a>,
    /// The variables of each open block of the source, innermost last.
    scopes: Vec<BTreeMap<&'a str, LocalId>>,
    /// Those that the source declares with `var`.
    mutable: BTreeSet<LocalId>,
    loops: Vec<Loop>,
}

impl<'a> Lowerer<'a> {
    fn new(shared: &'a Shared<'a>) -> Self {
        Self {
            facts: shared.facts,
            types: &shared.types,
            builder: Builder::new(&shared.room),
            scopes: vec![BTreeMap::new()],
            mutable: BTreeSet::new(),
            loops: Vec::new(),
        }
    }

    fn params(
        &mut self,
        fields: impl IntoIterator<Item = &'a ast::Field>,
        params: &[Param],
    ) -> Result<()> {
        for (field, param) in fields.into_iter().zip(params) {
            let ty = self.types.of(&param.ty, field.position)?;
            self.declare(&field.name, ty);
        }
        Ok(())
    }

    fn declare(&mut self, name: &'a str, ty: Type) -> LocalId {
        let local = self.new_local(name, ty);
        self.name_local(name, local);
        local
    }

    /// Gives a place to a variable that the source cannot see yet.
    fn new_local(&mut self, name: &'a str, ty: Type) -> LocalId {
        self.builder
            .local(Some(name).filter(|name| *name != "_"), ty)
    }

    /// Makes a local visible to the source by its name.
    fn name_local(&mut self, name: &'a str, local: LocalId) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, local);
        }
    }

    fn variable(&self, name: &str, position: Position) -> Result<LocalId> {
        let found = self.scopes.iter().rev().find_map(|scope| scope.get(name));
        found
            .copied()
            .ok_or_else(|| mistake(position, "a variable was not declared"))
    }

    fn check_size(&self, position: Position) -> Result<()> {
        if self.builder.has_room() {
            return Ok(());
        }
        Err(Diagnostic::new(position, "the program is too large")
            .with_help("divide it into smaller programs"))
    }

    /// Runs lowering code whose variables disappear at the end.
    fn scoped<T>(&mut self, lower: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.scopes.push(BTreeMap::new());
        let result = lower(self);
        self.scopes.pop();
        result
    }

    /// The type the checker found, or `None` for code that gives no value.
    fn ty(&self, id: ExprId, position: Position) -> Result<Option<Type>> {
        match self.facts.ty(id) {
            Some(Ty::Unit | Ty::Never) => Ok(None),
            Some(ty) => self.types.of(ty, position).map(Some),
            None => Err(mistake(position, "an expression has no type")),
        }
    }

    fn give_back(&mut self, value: Option<Operand>) {
        self.builder.end(crate::ir::Ending::Return(value));
    }

    fn finish(
        self,
        name: String,
        params: usize,
        result: Option<Type>,
        position: Position,
    ) -> Result<Function> {
        self.builder
            .finish(name, params, result)
            .ok_or_else(|| mistake(position, "a block was not written"))
    }
}

fn cannot_run_yet(position: Position, what: &str) -> Diagnostic {
    Diagnostic::new(position, format!("{what} cannot run yet"))
        .with_help("`kariri check` already verifies it")
}

/// Something the checker should have ruled out.
fn mistake(position: Position, what: &str) -> Diagnostic {
    Diagnostic::new(position, format!("the compiler made a mistake: {what}")).with_help(REPORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No source reaches this error, because it would be a mistake of ours.
    #[test]
    fn a_broken_function_is_shown_where_it_is() {
        let items = crate::parser::parse("fn a() { }\nfn b(n: Int = 1) { }").unwrap();
        let broken = Broken {
            function: "b.n".to_string(),
            reason: "it has no blocks".to_string(),
        };
        let error = report(&items, &broken);
        assert_eq!(error.position.line, 2);
        assert_eq!(
            error.message,
            "the compiler made a mistake in the function b.n: it has no blocks"
        );
    }
}
