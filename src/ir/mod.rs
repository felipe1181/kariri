//! The intermediate representation: a program after every decision about its
//! meaning is made. Back ends only translate it.
//!
//! It is described in `specs/0012-intermediate-representation.md`.

mod text;
mod verify;

use crate::diagnostic::Position;
pub use verify::{verify, Broken};

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Each one can hold only those before it.
    pub records: Vec<Record>,
    /// The type of the items of each kind of list.
    pub lists: Vec<Type>,
    pub functions: Vec<Function>,
}

/// Values kept together, each in a place of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub name: String,
    pub fields: Vec<Local>,
    /// A record for each case, if this value is only one of them at a time.
    /// Then the first field is the number of the case, and there is no other.
    pub cases: Vec<RecordId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ListId(pub usize);

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    /// How many of the first locals are parameters.
    pub params: usize,
    /// `None` when nothing is returned.
    pub result: Option<Type>,
    pub locals: Vec<Local>,
    /// It starts at the first one.
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// Signed, with 64 bits.
    Int,
    /// IEEE 754, with 64 bits.
    Float,
    Bool,
    /// UTF-8 text that never changes.
    Text,
    Record(RecordId),
    List(ListId),
}

impl Type {
    /// Whether a value can keep something in memory beyond its own place.
    pub fn owns_memory(self) -> bool {
        matches!(self, Self::Text | Self::Record(_) | Self::List(_))
    }
}

/// Holds one value of one type, and can be assigned more than once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    /// The name in the source. Temporary values have none.
    pub name: Option<String>,
    pub ty: Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockId(pub usize);

/// A local, or a part of its value, or a part of that part, and so on.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub local: LocalId,
    pub path: Vec<Step>,
}

impl Place {
    /// Whether it goes through a list, which stops the program when the item
    /// does not exist.
    pub fn has_items(&self) -> bool {
        self.path.iter().any(|step| matches!(step, Step::Item(_)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// The field of a record at this position.
    Field(usize),
    /// What this case holds, which only code that confirmed the case can use.
    Case(usize),
    /// The item of a list at this position, or counted from the end if it is
    /// below zero.
    Item(Operand),
}

/// Instructions that run in order, and where to go after them.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub instructions: Vec<Instruction>,
    pub ending: Ending,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    /// Receives the result, if there is one.
    pub target: Option<LocalId>,
    pub operation: Operation,
    /// Present when the instruction can stop the program.
    pub position: Option<Position>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    /// Gives the operand itself.
    Use(Operand),
    /// Gives a text written in the source.
    Text(String),
    /// Writes a number or a `Bool` as `print` shows it, in a new text.
    ToText(Operand),
    Unary(UnaryOperator, Operand),
    /// Both operands have the same type. `Add` joins two texts or two lists
    /// in a new one.
    Binary(BinaryOperator, Operand, Operand),
    Call {
        function: String,
        args: Vec<Operand>,
    },
    /// Builds a record from the values of its fields, in order.
    Record {
        record: RecordId,
        fields: Vec<Operand>,
    },
    /// Builds one of the cases of a record.
    Case {
        record: RecordId,
        case: usize,
        fields: Vec<Operand>,
    },
    /// Builds a list from its items.
    List {
        list: ListId,
        items: Vec<Operand>,
    },
    /// Builds a list with the numbers from the first to the one before the end.
    Range {
        list: ListId,
        first: Operand,
        end: Operand,
    },
    /// Copies a part of a value.
    Get(Place),
    /// Changes a part of a value and keeps the others.
    Set(Place, Operand),
    /// Counts the items of a list.
    Length(Place),
    /// Adds an item to the end of a list.
    Push(Place, Operand),
    /// Writes the value and a line break to the standard output.
    Print(Operand),
}

/// On `Int`, `Negate` stops the program if the result does not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Not,
}

/// On `Int`, arithmetic stops the program if the result does not fit, and so do
/// `Divide` and `Remainder` by zero. On `Float` it follows IEEE 754.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    /// On `Int`, rounds toward zero.
    Divide,
    /// Has the sign of the left side.
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

impl BinaryOperator {
    /// Whether it gives a number, and not the answer to a question.
    pub fn is_arithmetic(self) -> bool {
        matches!(
            self,
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide | Self::Remainder
        )
    }

    pub fn is_equality(self) -> bool {
        matches!(self, Self::Equal | Self::NotEqual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Operand {
    /// Reads a local whose type owns no memory.
    Local(LocalId),
    /// Reads a local whose type owns memory. The local keeps its value.
    Copy(LocalId),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Operand {
    pub fn local(self) -> Option<LocalId> {
        match self {
            Self::Local(local) | Self::Copy(local) => Some(local),
            Self::Int(_) | Self::Float(_) | Self::Bool(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ending {
    Goto(BlockId),
    If {
        condition: Operand,
        then: BlockId,
        otherwise: BlockId,
    },
    Return(Option<Operand>),
}

impl Ending {
    /// The blocks that can come next.
    pub fn destinations(&self) -> Vec<BlockId> {
        match self {
            Self::Goto(next) => vec![*next],
            Self::If {
                then, otherwise, ..
            } => vec![*then, *otherwise],
            Self::Return(_) => Vec::new(),
        }
    }
}
