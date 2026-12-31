//! Lowers expressions.

use super::{cannot_run_yet, default_name, mistake, record_owner, variant_owner, Label, Lowerer};
use crate::ast::{Argument, Block, Expr, ExprKind};
use crate::check::signature::Signature;
use crate::check::ty::Ty;
use crate::check::Meaning;
use crate::diagnostic::{Position, Result};
use crate::ir::{BinaryOperator, Ending, ListId, LocalId, Operand, Operation, Type, UnaryOperator};
use crate::token::Symbol;

/// The result of an expression, before it has a place to stay.
pub(super) enum Computed {
    /// Gives no value, or never ends.
    Nothing,
    Operand(Operand),
    /// Still to be written, with its position if it can stop the program.
    Operation(Operation, Option<Position>),
}

/// Stands for a value in code that never runs, which is not written.
const NEVER: Operand = Operand::Bool(false);

impl<'a> Lowerer<'a> {
    /// Lowers an expression and gives its value, if it has one.
    pub(super) fn value(&mut self, expr: &'a Expr) -> Result<Option<Operand>> {
        let computed = self.compute(expr)?;
        let ty = self.ty(expr.id, expr.position)?;
        Ok(ty.map(|ty| self.keep(computed, ty)))
    }

    /// Lowers an expression whose value is needed.
    pub(super) fn operand(&mut self, expr: &'a Expr) -> Result<Operand> {
        match self.value(expr)? {
            Some(value) => Ok(value),
            None if !self.builder.is_reachable() => Ok(NEVER),
            None => Err(mistake(expr.position, "a value is missing")),
        }
    }

    /// Gives an operation a new local. An operand stays where it is.
    pub(super) fn keep(&mut self, computed: Computed, ty: Type) -> Operand {
        match computed {
            Computed::Nothing => NEVER,
            Computed::Operand(value) => value,
            operation => {
                let local = self.builder.local(None, ty);
                self.store(local, operation);
                self.builder.read(local)
            }
        }
    }

    pub(super) fn store(&mut self, target: LocalId, computed: Computed) {
        match computed {
            Computed::Nothing => {}
            Computed::Operand(value) => self.builder.assign(target, value),
            Computed::Operation(operation, position) => {
                self.builder.emit(Some(target), operation, position);
            }
        }
    }

    pub(super) fn compute(&mut self, expr: &'a Expr) -> Result<Computed> {
        let position = expr.position;
        match &expr.kind {
            ExprKind::Integer(digits) | ExprKind::Decimal(digits) => {
                self.number(expr, digits).map(Computed::Operand)
            }
            ExprKind::Bool(value) => Ok(Computed::Operand(Operand::Bool(*value))),
            ExprKind::Text(text) => Ok(Computed::Operation(Operation::Text(text.clone()), None)),
            ExprKind::Name(name) => match self.facts.meaning(expr.id) {
                Some(Meaning::Variant(owner)) => self.variant(expr.position, owner, name, &[]),
                _ => self.name(expr, name).map(Computed::Operand),
            },
            ExprKind::Unary { operator, value } => self.unary(expr, *operator, value),
            ExprKind::Binary {
                operator: Symbol::And | Symbol::Or,
                ..
            }
            | ExprKind::Is { .. } => self.scoped(|lowerer| lowerer.answer(expr)),
            ExprKind::Binary {
                operator: Symbol::Range,
                left,
                right,
            } => self.range(expr, left, right),
            ExprKind::Binary {
                operator,
                left,
                right,
            } => self.binary(left, *operator, right),
            ExprKind::Call { callee, args } => self.call(callee, args),
            ExprKind::Field {
                value,
                name,
                safe: false,
            } if name == "len" && matches!(self.facts.ty(value.id), Some(Ty::List(_))) => {
                self.length(value)
            }
            ExprKind::Field { safe: false, .. } | ExprKind::Index { .. } => self.get(expr),
            ExprKind::List(items) => self.list(expr, items),
            ExprKind::Block(block) => {
                let value = self.block(block)?;
                Ok(value.map_or(Computed::Nothing, Computed::Operand))
            }
            ExprKind::If {
                condition,
                then,
                otherwise,
            } => self.if_value(expr, condition, then, otherwise.as_deref()),
            ExprKind::Match { value, arms } => self.match_value(expr, value, arms),
            _ => Err(cannot_run_yet(position, unsupported(&expr.kind))),
        }
    }

    fn number(&self, expr: &Expr, digits: &str) -> Result<Operand> {
        let number = match self.ty(expr.id, expr.position)? {
            Some(Type::Int) => digits.parse().map(Operand::Int).ok(),
            _ => digits.parse().map(Operand::Float).ok(),
        };
        number.ok_or_else(|| mistake(expr.position, "this is not a number"))
    }

    fn name(&self, expr: &Expr, name: &str) -> Result<Operand> {
        if self.facts.meaning(expr.id) != Some(&Meaning::Variable) {
            return Err(cannot_run_yet(expr.position, &format!("`{name}`")));
        }
        // Refuses a variable of a type that has no place yet.
        self.ty(expr.id, expr.position)?;
        let local = self.variable(name, expr.position)?;
        Ok(self.builder.read(local))
    }

    fn unary(&mut self, expr: &'a Expr, operator: Symbol, value: &'a Expr) -> Result<Computed> {
        let ty = self.ty(expr.id, expr.position)?;
        let value = self.operand(value)?;
        let (operator, position) = match (operator, ty) {
            (Symbol::Bang, _) => (UnaryOperator::Not, None),
            (_, Some(Type::Int)) => (UnaryOperator::Negate, Some(expr.position)),
            _ => (UnaryOperator::Negate, None),
        };
        Ok(Computed::Operation(
            Operation::Unary(operator, value),
            position,
        ))
    }

    pub(super) fn binary(
        &mut self,
        left: &'a Expr,
        operator: Symbol,
        right: &'a Expr,
    ) -> Result<Computed> {
        let position = left.position;
        let ty = self.ty(left.id, position)?;
        let (first, second) = self.both(left, right)?;
        self.combine(position, operator, ty.unwrap_or(Type::Bool), first, second)
    }

    /// Lowers two operands from left to right.
    fn both(&mut self, left: &'a Expr, right: &'a Expr) -> Result<(Operand, Operand)> {
        let first = self.operand(left)?;
        let first = if is_simple(right) {
            first
        } else {
            self.settled(first, left)?
        };
        Ok((first, self.operand(right)?))
    }

    /// Applies an operator to two values of a type.
    pub(super) fn combine(
        &self,
        position: Position,
        operator: Symbol,
        ty: Type,
        first: Operand,
        second: Operand,
    ) -> Result<Computed> {
        let Some(operator) = binary_operator(operator) else {
            return Err(mistake(position, "this is not an operator"));
        };
        let can_stop = ty == Type::Int && operator.is_arithmetic();
        Ok(Computed::Operation(
            Operation::Binary(operator, first, second),
            can_stop.then_some(position),
        ))
    }

    fn list(&mut self, expr: &Expr, items: &'a [Expr]) -> Result<Computed> {
        let list = self.list_id(expr)?;
        let last_change = items.iter().rposition(|item| !is_simple(item));
        let mut values = Vec::new();
        for (at, item) in items.iter().enumerate() {
            let mut value = self.operand(item)?;
            if last_change.is_some_and(|last| at < last) {
                value = self.settled(value, item)?;
            }
            values.push(value);
        }
        let build = Operation::List {
            list,
            items: values,
        };
        Ok(Computed::Operation(build, None))
    }

    fn range(&mut self, expr: &Expr, left: &'a Expr, right: &'a Expr) -> Result<Computed> {
        let list = self.list_id(expr)?;
        let (first, end) = self.both(left, right)?;
        let build = Operation::Range { list, first, end };
        Ok(Computed::Operation(build, None))
    }

    fn list_id(&self, expr: &Expr) -> Result<ListId> {
        match self.ty(expr.id, expr.position)? {
            Some(Type::List(list)) => Ok(list),
            _ => Err(mistake(expr.position, "this is not a list")),
        }
    }

    /// Copies the value of a variable that can change before it is used. In
    /// `n + if ok { n = 5 ... }`, the left side is the old `n`.
    pub(super) fn settled(&mut self, value: Operand, expr: &Expr) -> Result<Operand> {
        let Some(from) = value.local() else {
            return Ok(value);
        };
        if !self.mutable.contains(&from) {
            return Ok(value);
        }
        // Refuses a variable of a type that has no place yet.
        self.ty(expr.id, expr.position)?;
        let copy = self.builder.apart(from);
        Ok(self.builder.read(copy))
    }

    /// Gives `true` or `false` from an expression made of `&&`, `||` and `is`.
    fn answer(&mut self, expr: &'a Expr) -> Result<Computed> {
        let answer = self.builder.local(None, Type::Bool);
        let yes = self.builder.label();
        let no = self.builder.label();
        let after = self.builder.label();
        self.branch(expr, yes, no)?;
        for (label, value) in [(yes, true), (no, false)] {
            self.builder.begin(label);
            self.builder.assign(answer, Operand::Bool(value));
            self.builder.goto(after);
        }
        self.builder.begin(after);
        Ok(Computed::Operand(Operand::Local(answer)))
    }

    /// Goes to one of two blocks. The right side of `&&` and `||` runs only
    /// when the left one does not settle the answer.
    pub(super) fn branch(&mut self, condition: &'a Expr, yes: Label, no: Label) -> Result<()> {
        match &condition.kind {
            ExprKind::Binary {
                operator: operator @ (Symbol::And | Symbol::Or),
                left,
                right,
            } => {
                let middle = self.builder.label();
                if *operator == Symbol::And {
                    self.branch(left, middle, no)?;
                } else {
                    self.branch(left, yes, middle)?;
                }
                self.builder.begin(middle);
                self.branch(right, yes, no)
            }
            ExprKind::Unary {
                operator: Symbol::Bang,
                value,
            } => self.branch(value, no, yes),
            ExprKind::Is { value, pattern } => self.branch_is(value, pattern, yes, no),
            _ => {
                let condition = self.operand(condition)?;
                self.builder.end(Ending::If {
                    condition,
                    then: yes,
                    otherwise: no,
                });
                Ok(())
            }
        }
    }

    fn if_value(
        &mut self,
        expr: &Expr,
        condition: &'a Expr,
        then: &'a Block,
        otherwise: Option<&'a Expr>,
    ) -> Result<Computed> {
        let result = self
            .ty(expr.id, expr.position)?
            .map(|ty| self.builder.local(None, ty));
        let yes = self.builder.label();
        let no = self.builder.label();
        let after = self.builder.label();
        // The block can use the names that the condition finds.
        self.scoped(|lowerer| {
            lowerer.branch(condition, yes, no)?;
            lowerer.builder.begin(yes);
            let value = lowerer.block(then)?;
            lowerer.arrive(result, value, after);
            Ok(())
        })?;
        self.builder.begin(no);
        let value = match otherwise {
            Some(otherwise) => self.value(otherwise)?,
            None => None,
        };
        self.arrive(result, value, after);
        self.builder.begin(after);
        Ok(result.map_or(Computed::Nothing, |local| {
            Computed::Operand(self.builder.read(local))
        }))
    }

    /// Ends one side of an `if` or `match`, with its value in the place that
    /// all sides share.
    pub(super) fn arrive(&mut self, result: Option<LocalId>, value: Option<Operand>, after: Label) {
        if let (Some(result), Some(value)) = (result, value) {
            self.builder.assign(result, value);
        }
        self.builder.goto(after);
    }

    fn call(&mut self, callee: &'a Expr, args: &'a [Argument]) -> Result<Computed> {
        let position = callee.position;
        let name = match &callee.kind {
            ExprKind::Name(name) => name,
            ExprKind::Field {
                value,
                name,
                safe: false,
            } => return self.method(value, name, args),
            _ => return Err(cannot_run_yet(position, "a method")),
        };
        let meaning = self.facts.meaning(callee.id);
        if let ("print", Some(Meaning::Builtin), [arg]) = (name.as_str(), meaning, args) {
            let value = self.operand(&arg.value)?;
            self.builder.emit(None, Operation::Print(value), None);
            return Ok(Computed::Nothing);
        }
        match meaning {
            Some(Meaning::Function) => self.call_function(position, name, args),
            Some(Meaning::Constructor) => self.construct(position, name, args),
            Some(Meaning::Variant(owner)) => self.variant(position, owner, name, args),
            _ => Err(cannot_run_yet(position, &format!("`{name}`"))),
        }
    }

    fn call_function(
        &mut self,
        position: Position,
        name: &str,
        args: &'a [Argument],
    ) -> Result<Computed> {
        let Some(signature) = self.facts.function(name) else {
            return Err(mistake(position, "a function has no signature"));
        };
        let call = Operation::Call {
            function: name.to_string(),
            args: self.arguments(position, name, signature, args)?,
        };
        if signature.result == Ty::Unit {
            self.builder.emit(None, call, None);
            return Ok(Computed::Nothing);
        }
        Ok(Computed::Operation(call, None))
    }

    fn construct(
        &mut self,
        position: Position,
        name: &str,
        args: &'a [Argument],
    ) -> Result<Computed> {
        let Some(signature) = self.facts.record(name) else {
            return Err(cannot_run_yet(position, &format!("`{name}`")));
        };
        let Type::Record(record) = self.types.of(&signature.result, position)? else {
            return Err(mistake(position, "this does not build a record"));
        };
        let fields = self.arguments(position, &record_owner(name), signature, args)?;
        let build = Operation::Record { record, fields };
        Ok(Computed::Operation(build, None))
    }

    fn variant(
        &mut self,
        position: Position,
        owner: &str,
        name: &str,
        args: &'a [Argument],
    ) -> Result<Computed> {
        let ty = Ty::Named(owner.to_string());
        let mut cases = self.facts.cases(&ty).iter().enumerate();
        let Some((case, (_, signature))) = cases.find(|(_, (case, _))| case == name) else {
            return Err(mistake(position, "a variant was not declared"));
        };
        let Type::Record(record) = self.types.of(&ty, position)? else {
            return Err(mistake(position, "this is not a variant"));
        };
        let fields = self.arguments(position, &variant_owner(owner, name), signature, args)?;
        let build = Operation::Case {
            record,
            case,
            fields,
        };
        Ok(Computed::Operation(build, None))
    }

    pub(super) fn text_of(&mut self, value: &'a Expr) -> Result<Computed> {
        let ty = self.ty(value.id, value.position)?;
        let value = self.operand(value)?;
        Ok(if ty == Some(Type::Text) {
            Computed::Operand(value)
        } else {
            Computed::Operation(Operation::ToText(value), None)
        })
    }

    /// Lowers the arguments in the order they are written, and gives them in
    /// the order of the parameters, with the default values that are missing.
    /// `owner` is who has those default values.
    fn arguments(
        &mut self,
        position: Position,
        owner: &str,
        signature: &Signature,
        args: &'a [Argument],
    ) -> Result<Vec<Operand>> {
        let mut given: Vec<Option<Operand>> = vec![None; signature.params.len()];
        let last_change = args.iter().rposition(|arg| !is_simple(&arg.value));
        for (at, arg) in args.iter().enumerate() {
            let mut value = self.operand(&arg.value)?;
            if last_change.is_some_and(|last| at < last) {
                value = self.settled(value, &arg.value)?;
            }
            let place = self.facts.parameter(arg.value.id);
            if let Some(place) = place.and_then(|place| given.get_mut(place)) {
                *place = Some(value);
            }
        }
        let mut complete = Vec::new();
        for (param, value) in signature.params.iter().zip(given) {
            let value = match value {
                Some(value) => value,
                None => {
                    self.check_size(position)?;
                    let default = Operation::Call {
                        function: default_name(owner, &param.name),
                        args: complete.clone(),
                    };
                    let ty = self.types.of(&param.ty, position)?;
                    self.keep(Computed::Operation(default, None), ty)
                }
            };
            complete.push(value);
        }
        Ok(complete)
    }
}

/// Whether running the expression can change no variable. A function that is
/// called has only copies, so it can't change one either.
pub(super) fn is_simple(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Name(_)
        | ExprKind::Integer(_)
        | ExprKind::Decimal(_)
        | ExprKind::Bool(_)
        | ExprKind::Text(_) => true,
        ExprKind::Field { value, .. }
        | ExprKind::Unary { value, .. }
        | ExprKind::Is { value, .. } => is_simple(value),
        ExprKind::Index { value, index } => is_simple(value) && is_simple(index),
        ExprKind::Binary { left, right, .. } => is_simple(left) && is_simple(right),
        ExprKind::List(items) => items.iter().all(is_simple),
        ExprKind::Call { callee, args } => {
            let is_function = matches!(callee.kind, ExprKind::Name(_));
            is_function && args.iter().all(|arg| is_simple(&arg.value))
        }
        _ => false,
    }
}

fn binary_operator(symbol: Symbol) -> Option<BinaryOperator> {
    Some(match symbol {
        Symbol::Plus => BinaryOperator::Add,
        Symbol::Minus => BinaryOperator::Subtract,
        Symbol::Star => BinaryOperator::Multiply,
        Symbol::Slash => BinaryOperator::Divide,
        Symbol::Percent => BinaryOperator::Remainder,
        Symbol::Equal => BinaryOperator::Equal,
        Symbol::NotEqual => BinaryOperator::NotEqual,
        Symbol::Less => BinaryOperator::Less,
        Symbol::LessEqual => BinaryOperator::LessEqual,
        Symbol::Greater => BinaryOperator::Greater,
        Symbol::GreaterEqual => BinaryOperator::GreaterEqual,
        _ => return None,
    })
}

/// Names an expression that has no lowering yet.
fn unsupported(kind: &ExprKind) -> &'static str {
    match kind {
        ExprKind::Duration(_) => "a duration",
        ExprKind::Money(_) => "money",
        ExprKind::None => "`none`",
        ExprKind::Map(_) => "a map",
        ExprKind::Tuple(_) => "a tuple",
        ExprKind::Field { .. } => "a field",
        ExprKind::Try(_) => "`?`",
        ExprKind::Atomic(_) => "`atomic`",
        _ => "this expression",
    }
}
