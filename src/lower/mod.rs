//! Turns a checked program into its intermediate representation.
//!
//! It decides the order in which things run and where the program can stop. It
//! never works out a type: the checker already did.

mod builder;
mod expressions;
mod statements;

use crate::ast::{self, ExprId, Item, ItemKind};
use crate::check::ty::Ty;
use crate::check::Facts;
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::ir::{verify, Broken, Function, LocalId, Operand, Program, Type};
use builder::{Builder, Label};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// Locals, instructions and arguments that one program can have. A short call
/// can stand for many default values, so the size of the source is no limit.
const MAX_SIZE: usize = 1_000_000;

const REPORT: &str = "report it at https://github.com/felipe1181/kariri/issues";

/// Gives the program, or the first error of each declaration.
pub fn lower(items: &[Item], facts: &Facts) -> std::result::Result<Program, Vec<Diagnostic>> {
    let room = Cell::new(MAX_SIZE);
    let mut functions = Vec::new();
    let mut errors = Vec::new();
    for item in items {
        match lower_item(item, facts, &room) {
            Ok(lowered) => functions.extend(lowered),
            Err(error) => errors.push(error),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let program = Program { functions };
    match verify(&program) {
        Ok(()) => Ok(program),
        Err(broken) => Err(vec![report(items, &broken)]),
    }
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

fn lower_item(item: &Item, facts: &Facts, room: &Cell<usize>) -> Result<Vec<Function>> {
    let what = match &item.kind {
        ItemKind::Function(function) => {
            return lower_function(function, item.position, facts, room)
        }
        // A type has no code of its own, and tests are not part of the program.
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
fn lower_function(
    function: &ast::Function,
    position: Position,
    facts: &Facts,
    room: &Cell<usize>,
) -> Result<Vec<Function>> {
    let Some(signature) = facts.function(&function.name) else {
        return Err(mistake(position, "a function has no signature"));
    };
    let types: Vec<&Ty> = signature.params.iter().map(|param| &param.ty).collect();
    let mut lowered = Vec::new();
    for (at, param) in function.params.iter().enumerate() {
        let (Some(default), Some(ty)) = (&param.default, types.get(at)) else {
            continue;
        };
        let mut lowerer = Lowerer::new(facts, room);
        lowerer.params(function.params.iter().take(at), &types)?;
        lowerer.check_size(param.position)?;
        let value = lowerer.operand(default)?;
        lowerer.give_back(Some(value));
        let name = default_name(&function.name, &param.name);
        let result = Some(ir_type(ty, param.position)?);
        lowered.push(lowerer.finish(name, at, result, position)?);
    }
    let mut lowerer = Lowerer::new(facts, room);
    lowerer.params(function.params.iter(), &types)?;
    let result = match &signature.result {
        Ty::Unit => None,
        ty => Some(ir_type(ty, position)?),
    };
    let value = lowerer.block(&function.body)?;
    lowerer.give_back(result.and(value));
    let name = function.name.clone();
    lowered.push(lowerer.finish(name, function.params.len(), result, position)?);
    Ok(lowered)
}

/// No name in the source has a dot, so this one is never taken.
fn default_name(function: &str, param: &str) -> String {
    format!("{function}.{param}")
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
    builder: Builder<'a>,
    /// The variables of each open block of the source, innermost last.
    scopes: Vec<BTreeMap<&'a str, LocalId>>,
    /// Those that the source declares with `var`.
    mutable: BTreeSet<LocalId>,
    loops: Vec<Loop>,
}

impl<'a> Lowerer<'a> {
    fn new(facts: &'a Facts, room: &'a Cell<usize>) -> Self {
        Self {
            facts,
            builder: Builder::new(room),
            scopes: vec![BTreeMap::new()],
            mutable: BTreeSet::new(),
            loops: Vec::new(),
        }
    }

    fn params(
        &mut self,
        params: impl Iterator<Item = &'a ast::Field>,
        types: &[&Ty],
    ) -> Result<()> {
        for (param, ty) in params.zip(types) {
            let ty = ir_type(ty, param.position)?;
            self.declare(&param.name, ty);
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
            Some(ty) => ir_type(ty, position).map(Some),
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

fn ir_type(ty: &Ty, position: Position) -> Result<Type> {
    match ty {
        Ty::Int => Ok(Type::Int),
        Ty::Float => Ok(Type::Float),
        Ty::Bool => Ok(Type::Bool),
        Ty::Str | Ty::Email => Ok(Type::Text),
        _ => Err(cannot_run_yet(position, &format!("a value of type {ty}"))),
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
