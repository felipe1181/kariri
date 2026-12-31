//! Writes the intermediate representation as text, for tests and for people.

use super::{
    BinaryOperator, BlockId, Ending, Function, Instruction, Local, LocalId, Operand, Operation,
    Program, Type, UnaryOperator,
};
use std::fmt::{Display, Formatter, Result};

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        for (at, function) in self.functions.iter().enumerate() {
            let gap = if at == 0 { "" } else { "\n" };
            write!(f, "{gap}{function}")?;
        }
        Ok(())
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
            Self::Call { function, args } => {
                let args: Vec<String> = args.iter().map(ToString::to_string).collect();
                write!(f, "call {function}({})", args.join(", "))
            }
        }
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
