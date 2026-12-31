//! Writes the intermediate representation as text, for tests and for people.

use super::{
    BinaryOperator, BlockId, Ending, Function, Instruction, ListId, Local, LocalId, Operand,
    Operation, Place, Program, Record, RecordId, Step, Type, UnaryOperator,
};
use std::fmt::{Display, Formatter, Result};

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        for (at, record) in self.records.iter().enumerate() {
            writeln!(f, "record {} {record}", RecordId(at))?;
        }
        for (at, item) in self.lists.iter().enumerate() {
            writeln!(f, "list {} [{item}]", ListId(at))?;
        }
        let has_types = !self.records.is_empty() || !self.lists.is_empty();
        if has_types && !self.functions.is_empty() {
            writeln!(f)?;
        }
        for (at, function) in self.functions.iter().enumerate() {
            let gap = if at == 0 { "" } else { "\n" };
            write!(f, "{gap}{function}")?;
        }
        Ok(())
    }
}

impl Display for Record {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let field = |field: &Local| match &field.name {
            Some(name) => format!("{name}: {}", field.ty),
            None => field.ty.to_string(),
        };
        let fields: Vec<String> = self.fields.iter().map(field).collect();
        write!(f, "{}({})", self.name, fields.join(", "))?;
        let cases = self.cases.iter().enumerate();
        cases
            .into_iter()
            .try_for_each(|(at, case)| write!(f, " #{at} {case}"))
    }
}

impl Display for Function {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let described = |(at, local): (usize, &Local)| match &local.name {
            Some(name) => format!("{} {name}: {}", LocalId(at), local.ty),
            None => format!("{}: {}", LocalId(at), local.ty),
        };
        let mut locals = self.locals.iter().enumerate().map(described);
        let params: Vec<String> = locals.by_ref().take(self.params).collect();
        write!(f, "fn {}({})", self.name, params.join(", "))?;
        if let Some(result) = self.result {
            write!(f, " -> {result}")?;
        }
        writeln!(f)?;
        for local in locals {
            writeln!(f, "  {local}")?;
        }
        for (at, block) in self.blocks.iter().enumerate() {
            writeln!(f, "{}:", BlockId(at))?;
            for instruction in &block.instructions {
                writeln!(f, "  {instruction}")?;
            }
            writeln!(f, "  {}", block.ending)?;
        }
        Ok(())
    }
}

impl Display for Instruction {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        if let Some(target) = self.target {
            write!(f, "{target} = ")?;
        }
        write!(f, "{}", self.operation)?;
        match self.position {
            Some(at) => write!(f, " @{}:{}", at.line, at.column),
            None => Ok(()),
        }
    }
}

impl Display for Operation {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Use(value) => write!(f, "{value}"),
            Self::Text(text) => write!(f, "{text:?}"),
            Self::ToText(value) => write!(f, "to_text {value}"),
            Self::Unary(operator, value) => write!(f, "{operator} {value}"),
            Self::Binary(operator, left, right) => write!(f, "{operator} {left}, {right}"),
            Self::Print(value) => write!(f, "print {value}"),
            Self::Get(place) => write!(f, "get {place}"),
            Self::Set(place, value) => write!(f, "set {place} = {value}"),
            Self::Length(place) => write!(f, "length {place}"),
            Self::Push(place, value) => write!(f, "push {place}, {value}"),
            Self::List { list, items } => write!(f, "{list}[{}]", separated(items)),
            Self::Range { list, first, end } => write!(f, "{list}[{first}..{end}]"),
            Self::Case {
                record,
                case,
                fields,
            } => write!(f, "{record}#{case}({})", separated(fields)),
            Self::Record { record, fields } => write!(f, "{record}({})", separated(fields)),
            Self::Call { function, args } => write!(f, "call {function}({})", separated(args)),
        }
    }
}

fn separated(operands: &[Operand]) -> String {
    let operands: Vec<String> = operands.iter().map(ToString::to_string).collect();
    operands.join(", ")
}

impl Display for Place {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}", self.local)?;
        self.path.iter().try_for_each(|step| match step {
            Step::Field(field) => write!(f, ".{field}"),
            Step::Case(case) => write!(f, "#{case}"),
            Step::Item(at) => write!(f, "[{at}]"),
        })
    }
}

impl Display for ListId {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "l{}", self.0)
    }
}

impl Display for RecordId {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "r{}", self.0)
    }
}

impl Display for Ending {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Goto(block) => write!(f, "goto {block}"),
            Self::If {
                condition,
                then,
                otherwise,
            } => write!(f, "if {condition} goto {then} else {otherwise}"),
            Self::Return(Some(value)) => write!(f, "return {value}"),
            Self::Return(None) => f.write_str("return"),
        }
    }
}

impl Display for Operand {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Local(local) => write!(f, "{local}"),
            Self::Copy(local) => write!(f, "copy {local}"),
            Self::Int(value) => write!(f, "{value}"),
            // Keeps the point, as in `2.0`, so that it is never read as an Int.
            Self::Float(value) => write!(f, "{value:?}"),
            Self::Bool(value) => write!(f, "{value}"),
        }
    }
}

impl Display for LocalId {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "%{}", self.0)
    }
}

impl Display for BlockId {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "b{}", self.0)
    }
}

impl Display for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::Int => "Int",
            Self::Float => "Float",
            Self::Bool => "Bool",
            Self::Text => "Text",
            Self::Record(record) => return write!(f, "{record}"),
            Self::List(list) => return write!(f, "{list}"),
        })
    }
}

impl Display for UnaryOperator {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::Negate => "neg",
            Self::Not => "not",
        })
    }
}

impl Display for BinaryOperator {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::Add => "add",
            Self::Subtract => "sub",
            Self::Multiply => "mul",
            Self::Divide => "div",
            Self::Remainder => "rem",
            Self::Equal => "equal",
            Self::NotEqual => "not_equal",
            Self::Less => "less",
            Self::LessEqual => "less_equal",
            Self::Greater => "greater",
            Self::GreaterEqual => "greater_equal",
        })
    }
}
