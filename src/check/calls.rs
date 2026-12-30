//! Checks fields, calls and their arguments.

use super::builtins::{module_functions, FUNCTIONS};
use super::effects::not_undone;
use super::methods::{fields, is_number, methods, Method, Returns, WithFunction, CHANGES_RECEIVER};
use super::mismatch::{mismatch, unwrapping};
use super::signature::{Param, Signature};
use super::symbols::{unknown, Declared};
use super::ty::{Module, Ty};
use super::{Checker, Meaning, Want};
use crate::ast::{Argument, Expr, ExprKind};
use crate::diagnostic::{Diagnostic, Position, Result};

impl Checker<'_> {
    pub(super) fn field(&mut self, position: Position, owner: &Ty, name: &str) -> Result<Ty> {
        let mut known = fields(owner);
        if let Ty::Named(owner) = owner {
            for field in self.symbols.fields(owner) {
                let ty = self.symbols.resolve(&field.ty, field.position)?;
                known.push((&field.name, ty));
            }
        }
        if let Some((_, ty)) = known.iter().find(|(field, _)| *field == name) {
            return Ok(ty.clone());
        }
        let is_method = methods(self.symbols, owner).iter().any(|(m, _)| *m == name);
        if is_method {
            return Err(Diagnostic::new(
                position,
                format!("`{name}` is a method: call it with `.{name}(...)`"),
            ));
        }
        let known = known.iter().map(|(field, _)| *field);
        Err(no_member(position, owner, "field", name, known))
    }

    /// Calls something by its bare name.
    pub(super) fn call_name(
        &mut self,
        callee: &Expr,
        name: &str,
        args: &[Argument],
        hint: Option<&Ty>,
    ) -> Result<Ty> {
        let position = callee.position;
        if self.scopes.get(name).is_some() {
            return Err(Diagnostic::new(
                position,
                format!("`{name}` is a variable, not a function"),
            ));
        }
        if let Some(signature) = self.symbols.functions.get(name) {
            self.record_call(callee, name);
            return self.arguments(position, name, signature, args);
        }
        if FUNCTIONS.contains(&name) {
            self.facts.set_meaning(callee.id, Meaning::Builtin);
            return self.builtin(position, name, args);
        }
        if let Some(Declared::Record(_) | Declared::Table(_)) = self.symbols.types.get(name) {
            self.facts.set_meaning(callee.id, Meaning::Constructor);
            let signature = self.symbols.constructor(name);
            return self.arguments(position, name, &signature, args);
        }
        let Some(owner) = self.variant_owner(position, name, hint)? else {
            return Err(self.unknown_name(position, name));
        };
        let variants = self.symbols.variants(owner).iter();
        let fields = variants
            .filter(|variant| variant.name == name)
            .flat_map(|variant| variant.fields.clone())
            .collect::<Vec<_>>();
        let signature = self.symbols.by_field(&fields, Ty::Named(owner.to_string()));
        let meaning = Meaning::Variant(owner.to_string());
        self.facts.set_meaning(callee.id, meaning);
        self.arguments(position, name, &signature, args)
    }

    fn call_module(
        &mut self,
        position: Position,
        module: Module,
        name: &str,
        args: &[Argument],
    ) -> Result<Ty> {
        let functions = module_functions(module);
        let Some((_, signature)) = functions.iter().find(|(known, _)| *known == name) else {
            let known = functions.iter().map(|(known, _)| *known);
            let owner = Ty::Module(module);
            return Err(no_member(position, &owner, "function", name, known));
        };
        self.arguments(position, name, signature, args)
    }

    pub(super) fn call_method(
        &mut self,
        receiver: &Expr,
        owner: &Ty,
        name: &str,
        args: &[Argument],
        hint: Option<&Ty>,
    ) -> Result<Ty> {
        let position = receiver.position;
        if matches!(owner, Ty::Module(_) | Ty::Actor(_)) {
            self.leave_database(position, owner)?;
        }
        if let Ty::Module(module) = owner {
            return self.call_module(position, *module, name, args);
        }
        if *owner == Ty::Response && name == "json" {
            return self.json(position, args, hint);
        }
        if matches!(owner, Ty::List(_) | Ty::Map(..)) && CHANGES_RECEIVER.contains(&name) {
            self.check_can_change(receiver)?;
        }
        let known = methods(self.symbols, owner);
        let named: Vec<&Method> = known
            .iter()
            .filter(|(method, _)| *method == name)
            .map(|(_, method)| method)
            .collect();
        let chosen = named.iter().find(|method| accepts(method, args));
        match chosen.or(named.first()) {
            Some(Method::Plain(signature)) => self.arguments(position, name, signature, args),
            Some(Method::WithFunction(method)) => self.with_function(position, name, method, args),
            None => Err(unknown_method(position, owner, name, &known)),
        }
    }

    fn record_call(&mut self, callee: &Expr, name: &str) {
        self.facts.set_meaning(callee.id, Meaning::Function);
        self.effects.calls.insert(name.to_string());
        if self.in_atomic {
            self.effects
                .atomic_calls
                .push((callee.position, name.to_string()));
        }
    }

    fn leave_database(&mut self, position: Position, owner: &Ty) -> Result<()> {
        if self.in_atomic {
            return Err(not_undone(position, &format!("`{owner}`")));
        }
        self.effects.leaves_database = true;
        Ok(())
    }

    /// Reads JSON into the type that the code around it asks for.
    fn json(&mut self, position: Position, args: &[Argument], hint: Option<&Ty>) -> Result<Ty> {
        let signature = Signature::of(&[], Ty::Unit);
        self.arguments(position, "json", &signature, args)?;
        match hint {
            Some(ty) if *ty.core() != Ty::Never => Ok(Ty::fallible(ty.clone())),
            _ => Err(
                Diagnostic::new(position, "the type to read from the JSON is not known")
                    .with_help("write it, as in `let user: User = response.json()?`"),
            ),
        }
    }

    /// Matches arguments to parameters and checks each one.
    pub(super) fn arguments(
        &mut self,
        position: Position,
        name: &str,
        signature: &Signature,
        args: &[Argument],
    ) -> Result<Ty> {
        let mut missing: Vec<&Param> = signature.params.iter().collect();
        for arg in args {
            let at = find_param(signature, &missing, arg)?;
            let param = missing.remove(at);
            if let Some(at) = signature.params.iter().position(|p| p.name == param.name) {
                self.facts.set_parameter(arg.value.id, at);
            }
            self.expect(&arg.value, &param.ty)?;
        }
        match missing.into_iter().find(|param| param.required) {
            Some(Param {
                name: missing, ty, ..
            }) => Err(Diagnostic::new(
                position,
                format!("`{name}` needs `{missing}`, of type {ty}"),
            )),
            None => Ok(signature.result.clone()),
        }
    }

    fn with_function(
        &mut self,
        position: Position,
        name: &str,
        method: &WithFunction,
        args: &[Argument],
    ) -> Result<Ty> {
        let mut function = None;
        for arg in args {
            if method.parallel && arg.name.as_deref() == Some("max") {
                self.expect(&arg.value, &Ty::Int)?;
            } else if arg.name.as_deref() == method.name && function.is_none() {
                function = Some(&arg.value);
            } else {
                let message = format!("`{name}` does not take this argument");
                return Err(Diagnostic::new(arg.value.position, message));
            }
        }
        let Some(function) = function else {
            return Err(
                Diagnostic::new(position, format!("`{name}` needs a function"))
                    .with_help(format!("write it with `=>`, as in `.{name}(x => ...)`")),
            );
        };
        let found = self.function_value(function, method)?;
        self.check_returned(function, method.returns, &found)?;
        Ok((method.result)(found))
    }

    /// Checks a function given to a method and gives what it returns.
    fn function_value(&mut self, function: &Expr, method: &WithFunction) -> Result<Ty> {
        let position = function.position;
        let (params, body) = match &function.kind {
            ExprKind::Lambda { params, body } => (params, body),
            ExprKind::Name(name) => return self.function_name(function, name, &method.input),
            _ => {
                return Err(Diagnostic::new(
                    position,
                    "expected a function, as in `x => x + 1`",
                ))
            }
        };
        let shared = method.parallel.then(|| self.scopes.start_task());
        let result = self.result.take();
        let in_loop = std::mem::replace(&mut self.in_loop, false);
        self.scopes.open();
        self.declare_all(position, params, &method.input, false)?;
        let hint = (method.returns == Returns::Bool).then_some(&Ty::Bool);
        let found = self.expression(body, Want::Value(hint))?;
        self.scopes.close();
        self.result = result;
        self.in_loop = in_loop;
        if let Some(shared) = shared {
            self.scopes.end_task(shared);
        }
        Ok(found)
    }

    /// Checks a declared function passed by name, as in `list.map(double)`.
    fn function_name(&mut self, function: &Expr, name: &str, input: &Ty) -> Result<Ty> {
        let position = function.position;
        let Some(signature) = self.symbols.functions.get(name) else {
            return Err(self.unknown_name(position, name));
        };
        self.record_call(function, name);
        match signature.params.as_slice() {
            [param] if input.fits(&param.ty) => Ok(signature.result.clone()),
            _ => Err(Diagnostic::new(
                position,
                format!("`{name}` does not take one value of type {input}"),
            )),
        }
    }

    fn check_returned(&self, function: &Expr, returns: Returns, found: &Ty) -> Result<()> {
        let (is_right, expected) = match returns {
            Returns::Bool => (*found == Ty::Bool, Ty::Bool),
            Returns::Ordered => (found.has_order(), Ty::Int),
            Returns::Key => (self.symbols.can_be_key(found), Ty::Str),
            Returns::Number => (is_number(found), Ty::Int),
            Returns::Anything => (true, Ty::Unit),
        };
        if is_right {
            return Ok(());
        }
        let position = match &function.kind {
            ExprKind::Lambda { body, .. } => body.position,
            _ => function.position,
        };
        Err(mismatch(position, &expected, found))
    }
}

fn unknown_method(
    position: Position,
    owner: &Ty,
    name: &str,
    known: &[(&str, Method)],
) -> Diagnostic {
    if fields(owner).iter().any(|(field, _)| *field == name) {
        let message = format!("`{name}` is a field: remove the parentheses");
        return Diagnostic::new(position, message);
    }
    let known = known.iter().map(|(method, _)| *method);
    no_member(position, owner, "method", name, known)
}

/// Whether a method that shares its name with others is the one being called.
fn accepts(method: &Method, args: &[Argument]) -> bool {
    match method {
        Method::Plain(_) => args.is_empty(),
        Method::WithFunction(method) => args.iter().any(|arg| arg.name.as_deref() == method.name),
    }
}

/// Finds which of the parameters still missing an argument is for.
fn find_param(signature: &Signature, missing: &[&Param], arg: &Argument) -> Result<usize> {
    let position = arg.value.position;
    let by_name = |name: &str| missing.iter().position(|param| param.name == name);
    if let Some(name) = &arg.name {
        let known = missing.iter().map(|param| param.name.as_str());
        return by_name(name).ok_or_else(|| unknown("argument", name, position, known));
    }
    if !signature.by_name || signature.params.len() == 1 {
        if missing.is_empty() {
            return Err(Diagnostic::new(position, "one argument too many"));
        }
        return Ok(0);
    }
    let same_name = match &arg.value.kind {
        ExprKind::Name(name) => by_name(name),
        _ => None,
    };
    same_name.ok_or_else(|| {
        Diagnostic::new(position, "it is not clear which field this is")
            .with_help("write its name, as in `text: value`")
    })
}

fn no_member<'n>(
    position: Position,
    owner: &Ty,
    kind: &str,
    name: &str,
    known: impl Iterator<Item = &'n str>,
) -> Diagnostic {
    if let Some(help) = unwrapping(owner) {
        return Diagnostic::new(position, format!("{owner} has no {kind} `{name}`"))
            .with_help(help);
    }
    let known: Vec<&str> = known.collect();
    let mut error = unknown(kind, name, position, known.iter().copied());
    error.message = format!("{owner} has no {kind} `{name}`");
    if error.help.is_none() && !known.is_empty() {
        return error.with_help(format!("it has: {}", known.join(", ")));
    }
    error
}
