//! Writes one function as LLVM text.

use super::lists::bytes;
use super::records::size;
use super::{escaped, passed_name, type_name, Context};
use crate::diagnostic::Position;
use crate::ir::{
    BinaryOperator, Block, Ending, Function, Instruction, LocalId, Operand, Operation, Place, Step,
    Type, UnaryOperator,
};

/// Why a program stops.
#[derive(Clone, Copy)]
enum Stop {
    Overflow,
    DivisionByZero,
    OutOfStack,
}

/// A function that calls no other one can use this much of the stack without
/// asking if there is room. The limit has a margin four times larger.
const SMALL_FRAME: usize = 64 * 1024;

const NOWHERE: Position = Position { line: 0, column: 0 };

pub struct Writer<'a> {
    function: &'a Function,
    pub context: &'a Context<'a>,
    text: String,
    /// The texts written in the source, which go outside the function.
    constants: String,
    /// Values and labels that LLVM needs and the program does not have.
    extra: usize,
}

impl<'a> Writer<'a> {
    pub fn new(function: &'a Function, context: &'a Context<'a>) -> Self {
        Self {
            function,
            context,
            text: String::new(),
            constants: String::new(),
            extra: 0,
        }
    }

    pub fn write(mut self, attributes: &str) -> String {
        let types = self.function.locals.iter().map(|local| type_name(local.ty));
        let types: Vec<String> = types.collect();
        let params = self.function.locals.iter().take(self.function.params);
        let params = params.enumerate();
        let params = params.map(|(at, local)| format!("{} %p{at}", passed_name(local.ty)));
        let place = result_place(self.function.result, "%result");
        let params: Vec<String> = place.into_iter().chain(params).collect();
        self.text = format!(
            "define internal {} @kri.{}({}) {attributes}{{\nstart:\n",
            result_name(self.function.result),
            self.function.name,
            params.join(", ")
        );
        for (at, ty) in types.iter().enumerate() {
            self.line(&format!("%l{at} = alloca {ty}"));
        }
        if self.function.locals.iter().any(|l| l.ty == Type::Text) {
            self.line("%text = alloca { ptr, i64 }");
        }
        let sizes = self.function.locals.iter();
        let frame = sizes.map(|local| size(local.ty, &self.context.sizes)).sum();
        if frame > SMALL_FRAME || self.function.blocks.iter().any(calls) {
            self.check_stack(frame);
        }
        let params = self.function.locals.iter().take(self.function.params);
        for (at, local) in params.enumerate() {
            self.store(local.ty, &format!("%p{at}"), &format!("%l{at}"));
        }
        self.line("br label %b0");
        for (at, block) in self.function.blocks.iter().enumerate() {
            self.text.push_str(&format!("b{at}:\n"));
            for instruction in &block.instructions {
                self.instruction(instruction);
            }
            self.ending(&block.ending);
        }
        self.text.push_str("}\n");
        self.text + &self.constants
    }

    pub fn line(&mut self, line: &str) {
        self.text.push_str("  ");
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn number(&mut self) -> usize {
        self.extra += 1;
        self.extra
    }

    /// Writes an operation and gives the name of its result.
    pub fn value(&mut self, operation: &str) -> String {
        let name = format!("%v{}", self.number());
        self.line(&format!("{name} = {operation}"));
        name
    }

    /// Ends the program here if the condition is true.
    fn stop_if(&mut self, condition: &str, stop: Stop, position: Position) {
        // The runtime knows each reason by this number.
        let reason = match stop {
            Stop::Overflow => 0,
            Stop::DivisionByZero => 1,
            Stop::OutOfStack => 2,
        };
        let call = format!("@kariri_stop(i32 {reason}");
        self.stop_with(condition, &call, position);
    }

    /// Calls a function that ends the program, if the condition is true.
    /// `call` lacks only the position.
    pub fn stop_with(&mut self, condition: &str, call: &str, position: Position) {
        let number = self.number();
        self.line(&format!(
            "br i1 {condition}, label %stop{number}, label %go{number}"
        ));
        self.text.push_str(&format!("stop{number}:\n"));
        self.line(&format!(
            "call void {call}, i64 {}, i64 {})",
            position.line, position.column
        ));
        self.line("unreachable");
        self.text.push_str(&format!("go{number}:\n"));
    }

    /// Stops the program if the locals, of `frame` bytes, pass the limit.
    fn check_stack(&mut self, frame: usize) {
        let here = self.value("call ptr @llvm.frameaddress.p0(i32 0)");
        let here = self.value(&format!("ptrtoint ptr {here} to i64"));
        let limit = self.value("load i64, ptr @kariri_stack_limit");
        let lowest = self.value(&format!("add i64 {limit}, {frame}"));
        let is_over = self.value(&format!("icmp ult i64 {here}, {lowest}"));
        self.stop_if(&is_over, Stop::OutOfStack, NOWHERE);
    }

    fn instruction(&mut self, instruction: &Instruction) {
        let position = instruction.position.unwrap_or(NOWHERE);
        let result = match &instruction.operation {
            Operation::Use(value) => Some(self.taken(*value)),
            Operation::Text(text) => Some(self.constant(text)),
            Operation::ToText(value) => Some(self.number_text(*value)),
            Operation::Unary(operator, value) => Some(self.unary(*operator, *value, position)),
            Operation::Binary(operator, left, right) => {
                Some(self.binary(*operator, *left, *right, position))
            }
            Operation::Call { function, args } => self.call(function, args, instruction.target),
            Operation::Record { fields, .. } => {
                self.record(fields, &[], instruction.target);
                None
            }
            Operation::Case { case, fields, .. } => {
                self.case_number(*case, instruction.target);
                self.record(fields, &[Step::Case(*case)], instruction.target);
                None
            }
            Operation::List { list, items } => Some(self.list(*list, items)),
            Operation::Range { first, end, .. } => {
                let ends = format!("i64 {}, i64 {}", self.operand(*first), self.operand(*end));
                Some(self.value(&format!("call ptr @kariri_list_range({ends})")))
            }
            Operation::Get(place) => Some(self.get(place, position)),
            Operation::Length(place) => Some(self.length_of(place, position)),
            Operation::Set(place, value) => {
                self.set(place, *value, position);
                None
            }
            Operation::Push(place, value) => {
                self.push(place, *value, position);
                None
            }
            Operation::Print(value) => {
                self.print(*value);
                None
            }
        };
        if let (Some(LocalId(target)), Some(result)) = (instruction.target, result) {
            let ty = self.type_of(Operand::Local(LocalId(target)));
            self.store(ty, &result, &format!("%l{target}"));
        }
    }

    /// Puts a value in a place.
    pub fn store(&mut self, ty: Type, value: &str, address: &str) {
        let name = type_name(ty);
        self.line(&if let Type::Record(_) = ty {
            format!(
                "call void @llvm.memcpy.p0.p0.i64(ptr {address}, ptr {value}, i64 {}, i1 false)",
                bytes(ty)
            )
        } else {
            format!("store {name} {value}, ptr {address}")
        });
    }

    /// Gives the value in a place, which is the address itself for a record.
    pub fn load(&mut self, ty: Type, address: &str) -> String {
        if let Type::Record(_) = ty {
            return address.to_string();
        }
        self.value(&format!("load {}, ptr {address}", type_name(ty)))
    }

    pub fn type_of(&self, operand: Operand) -> Type {
        match operand {
            // The verifier has confirmed that the local exists.
            Operand::Local(LocalId(at)) | Operand::Copy(LocalId(at)) => {
                self.function.locals.get(at).map_or(Type::Int, |l| l.ty)
            }
            Operand::Int(_) => Type::Int,
            Operand::Float(_) => Type::Float,
            Operand::Bool(_) => Type::Bool,
        }
    }

    pub fn operand(&mut self, operand: Operand) -> String {
        match operand {
            // A text never changes, so a copy can share its bytes.
            Operand::Local(LocalId(at)) | Operand::Copy(LocalId(at)) => {
                self.load(self.type_of(operand), &format!("%l{at}"))
            }
            Operand::Int(value) => value.to_string(),
            // The bits of the number, because decimal digits could round it.
            Operand::Float(value) => format!("0x{:016X}", value.to_bits()),
            Operand::Bool(value) => value.to_string(),
        }
    }

    fn unary(&mut self, operator: UnaryOperator, value: Operand, position: Position) -> String {
        let ty = self.type_of(value);
        let value = self.operand(value);
        match (operator, ty) {
            (UnaryOperator::Not, _) => self.value(&format!("xor i1 {value}, true")),
            (UnaryOperator::Negate, Type::Float) => self.value(&format!("fneg double {value}")),
            (UnaryOperator::Negate, _) => self.checked("ssub", "0", &value, position),
        }
    }

    fn binary(
        &mut self,
        operator: BinaryOperator,
        left: Operand,
        right: Operand,
        position: Position,
    ) -> String {
        let ty = self.type_of(left);
        let left = self.operand(left);
        let right = self.operand(right);
        if ty == Type::Text {
            return self.text_binary(operator, &left, &right);
        }
        if let (BinaryOperator::Add, Type::List(list)) = (operator, ty) {
            return self.list_join(list, &left, &right);
        }
        if let Some(equal) = equality_name(ty) {
            return self.equality(operator, &equal, &left, &right);
        }
        if !operator.is_arithmetic() {
            let comparison = comparison(operator, ty);
            return self.value(&format!("{comparison} {} {left}, {right}", type_name(ty)));
        }
        if ty == Type::Float {
            let operation = float_arithmetic(operator);
            return self.value(&format!("{operation} double {left}, {right}"));
        }
        match operator {
            BinaryOperator::Add => self.checked("sadd", &left, &right, position),
            BinaryOperator::Subtract => self.checked("ssub", &left, &right, position),
            BinaryOperator::Multiply => self.checked("smul", &left, &right, position),
            BinaryOperator::Remainder => self.division("srem", &left, &right, position),
            _ => self.division("sdiv", &left, &right, position),
        }
    }

    /// Puts a text of the source outside the function, and gives its value.
    fn constant(&mut self, text: &str) -> String {
        let name = format!("@text.{}.{}", self.function.name, self.number());
        let length = text.len();
        self.constants.push_str(&format!(
            "{name} = private unnamed_addr constant [{length} x i8] c\"{}\"\n",
            escaped(text)
        ));
        format!("{{ ptr {name}, i64 {length} }}")
    }

    /// The address and the length of a text, as the runtime receives them.
    fn parts(&mut self, text: &str) -> String {
        let bytes = self.value(&format!("extractvalue {{ ptr, i64 }} {text}, 0"));
        let length = self.value(&format!("extractvalue {{ ptr, i64 }} {text}, 1"));
        format!("ptr {bytes}, i64 {length}")
    }

    /// Calls a function of the runtime that writes a text in `%text`.
    fn new_text(&mut self, function: &str, arguments: &str) -> String {
        self.line(&format!(
            "call void @kariri_{function}(ptr %text, {arguments})"
        ));
        self.value("load { ptr, i64 }, ptr %text")
    }

    fn number_text(&mut self, value: Operand) -> String {
        let ty = self.type_of(value);
        let value = self.operand(value);
        match ty {
            Type::Int => self.new_text("int_to_text", &format!("i64 {value}")),
            Type::Float => self.new_text("float_to_text", &format!("double {value}")),
            Type::Bool => self.new_text("bool_to_text", &format!("i1 zeroext {value}")),
            // The verifier has refused the others.
            Type::Text | Type::Record(_) | Type::List(_) => value,
        }
    }

    fn case_number(&mut self, case: usize, target: Option<LocalId>) {
        if let Some(LocalId(at)) = target {
            self.line(&format!("store i64 {case}, ptr %l{at}"));
        }
    }

    /// Writes each field in its place in the target, after some steps.
    fn record(&mut self, fields: &[Operand], steps: &[Step], target: Option<LocalId>) {
        let Some(local) = target else {
            return;
        };
        for (field, value) in fields.iter().enumerate() {
            let mut path = steps.to_vec();
            path.push(Step::Field(field));
            self.set(&Place { local, path }, *value, NOWHERE);
        }
    }

    /// Compares two values that LLVM can't compare by itself.
    fn equality(
        &mut self,
        operator: BinaryOperator,
        equal: &str,
        left: &str,
        right: &str,
    ) -> String {
        let same = format!("call zeroext i1 {equal}(ptr {left}, ptr {right})");
        let same = self.value(&same);
        if operator == BinaryOperator::NotEqual {
            return self.value(&format!("xor i1 {same}, true"));
        }
        same
    }

    /// Texts are in the order of their characters in Unicode.
    fn text_binary(&mut self, operator: BinaryOperator, left: &str, right: &str) -> String {
        let both = format!("{}, {}", self.parts(left), self.parts(right));
        if operator.is_arithmetic() {
            return self.new_text("join", &both);
        }
        let order = self.value(&format!("call i32 @kariri_compare({both})"));
        let comparison = comparison(operator, Type::Int);
        self.value(&format!("{comparison} i32 {order}, 0"))
    }

    /// Arithmetic on `Int` that stops the program if the result does not fit.
    fn checked(&mut self, name: &str, left: &str, right: &str, position: Position) -> String {
        let pair = self.value(&format!(
            "call {{ i64, i1 }} @llvm.{name}.with.overflow.i64(i64 {left}, i64 {right})"
        ));
        let is_over = self.value(&format!("extractvalue {{ i64, i1 }} {pair}, 1"));
        self.stop_if(&is_over, Stop::Overflow, position);
        self.value(&format!("extractvalue {{ i64, i1 }} {pair}, 0"))
    }

    /// The smallest `Int` divided by -1 is the only division that does not fit.
    fn division(&mut self, name: &str, left: &str, right: &str, position: Position) -> String {
        let by_zero = self.value(&format!("icmp eq i64 {right}, 0"));
        self.stop_if(&by_zero, Stop::DivisionByZero, position);
        let is_smallest = self.value(&format!("icmp eq i64 {left}, {}", i64::MIN));
        let by_minus_one = self.value(&format!("icmp eq i64 {right}, -1"));
        let is_over = self.value(&format!("and i1 {is_smallest}, {by_minus_one}"));
        self.stop_if(&is_over, Stop::Overflow, position);
        self.value(&format!("{name} i64 {left}, {right}"))
    }

    /// Gives the result, if the function has one and did not write it in the
    /// target itself.
    fn call(&mut self, name: &str, args: &[Operand], target: Option<LocalId>) -> Option<String> {
        let result = self.context.results.get(name).copied().flatten();
        let target = target.map_or(String::new(), |LocalId(at)| format!("%l{at}"));
        let place = result_place(result, &target);
        let gives_value = result.is_some() && place.is_none();
        let mut written = Vec::from_iter(place);
        for arg in args {
            let ty = passed_name(self.type_of(*arg));
            written.push(format!("{ty} {}", self.taken(*arg)));
        }
        let call = format!(
            "call {} @kri.{name}({})",
            result_name(result),
            written.join(", ")
        );
        if gives_value {
            return Some(self.value(&call));
        }
        self.line(&call);
        None
    }

    fn print(&mut self, value: Operand) {
        let ty = self.type_of(value);
        let value = self.operand(value);
        let line = match ty {
            Type::Int => format!("call void @kariri_print_int(i64 {value})"),
            Type::Float => format!("call void @kariri_print_float(double {value})"),
            Type::Bool => format!("call void @kariri_print_bool(i1 zeroext {value})"),
            Type::Text => format!("call void @kariri_print_text({})", self.parts(&value)),
            // The verifier has refused it.
            Type::Record(_) | Type::List(_) => return,
        };
        self.line(&line);
    }

    fn ending(&mut self, ending: &Ending) {
        let line = match ending {
            Ending::Goto(next) => format!("br label %{next}"),
            Ending::If {
                condition,
                then,
                otherwise,
            } => {
                let condition = self.operand(*condition);
                format!("br i1 {condition}, label %{then}, label %{otherwise}")
            }
            Ending::Return(None) => "ret void".to_string(),
            Ending::Return(Some(value)) => {
                let ty = self.type_of(*value);
                let value = self.operand(*value);
                if let Type::Record(_) = ty {
                    self.store(ty, &value, "%result");
                    "ret void".to_string()
                } else {
                    format!("ret {} {value}", type_name(ty))
                }
            }
        };
        self.line(&line);
    }
}

fn equality_name(ty: Type) -> Option<String> {
    match ty {
        Type::Record(record) => Some(format!("@equal.{record}")),
        Type::List(list) => Some(format!("@equal.{list}")),
        Type::Int | Type::Float | Type::Bool | Type::Text => None,
    }
}

fn calls(block: &Block) -> bool {
    let mut operations = block.instructions.iter().map(|i| &i.operation);
    operations.any(|operation| matches!(operation, Operation::Call { .. }))
}

/// What a function gives back by itself.
fn result_name(result: Option<Type>) -> String {
    match result {
        None | Some(Type::Record(_)) => "void".to_string(),
        Some(ty) => type_name(ty),
    }
}

/// The parameter with the address where the function writes a record.
fn result_place(result: Option<Type>, address: &str) -> Option<String> {
    match result {
        Some(Type::Record(_)) => Some(format!("ptr {address}")),
        _ => None,
    }
}

fn float_arithmetic(operator: BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Add => "fadd",
        BinaryOperator::Subtract => "fsub",
        BinaryOperator::Multiply => "fmul",
        BinaryOperator::Remainder => "frem",
        _ => "fdiv",
    }
}

/// On `Float`, only `!=` is true when one side is not a number.
fn comparison(operator: BinaryOperator, ty: Type) -> &'static str {
    let (int, float) = match operator {
        BinaryOperator::NotEqual => ("icmp ne", "fcmp une"),
        BinaryOperator::Less => ("icmp slt", "fcmp olt"),
        BinaryOperator::LessEqual => ("icmp sle", "fcmp ole"),
        BinaryOperator::Greater => ("icmp sgt", "fcmp ogt"),
        BinaryOperator::GreaterEqual => ("icmp sge", "fcmp oge"),
        _ => ("icmp eq", "fcmp oeq"),
    };
    if ty == Type::Float {
        float
    } else {
        int
    }
}
