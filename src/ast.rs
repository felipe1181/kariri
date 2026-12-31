//! The syntax tree.

use crate::diagnostic::Position;
use crate::token::{Keyword, Symbol};

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub position: Position,
    pub kind: ItemKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Type { name: String, body: TypeBody },
    Table { name: String, fields: Vec<Field> },
    Function(Function),
    Ai(Ai),
    Api(Api),
    Queue(Queue),
    Cron { schedule: String, body: Block },
    Actor(Actor),
    Test { name: String, body: Block },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeBody {
    Alias(Type),
    Variants(Vec<Variant>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<Field>,
}

/// A named, typed slot: a parameter, a record field or a table column.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub position: Position,
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    /// No two rows of the table can have the same value.
    pub unique: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Field>,
    pub result: Option<Type>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ai {
    pub name: String,
    pub params: Vec<Field>,
    pub result: Type,
    pub settings: Vec<(String, Expr)>,
    pub instruction: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Api {
    pub path: Path,
    pub access: Access,
    pub routes: Vec<Route>,
}

/// Who may call an `api`. There is no default, so nothing is public by accident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    Public,
    /// Callers must pass the named check.
    Auth(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub position: Position,
    pub method: Keyword,
    pub path: Path,
    pub params: Vec<Field>,
    pub result: Option<Type>,
    pub body: Block,
}

pub type Path = Vec<Segment>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Fixed(String),
    Param(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Queue {
    pub name: String,
    pub params: Vec<Field>,
    pub retry: Option<String>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Actor {
    pub name: String,
    pub state: Vec<Binding>,
    pub functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// A named type with optional limits, such as `Str(1..4000)`.
    Named {
        name: String,
        limits: Option<Limits>,
    },
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Record(Vec<Field>),
    Tuple(Vec<Type>),
    /// `T?`
    Optional(Box<Type>),
    /// `T!`
    Fallible(Box<Type>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    pub min: String,
    pub max: String,
}

pub type Block = Vec<Stmt>;

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub position: Position,
    pub kind: StmtKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Bind(Binding),
    Assign {
        target: Expr,
        operator: Symbol,
        value: Expr,
    },
    Return(Option<Expr>),
    /// `break` or `continue`.
    Jump(Keyword),
    For {
        /// More than one takes a tuple apart.
        names: Vec<String>,
        values: Expr,
        body: Block,
    },
    While {
        condition: Expr,
        body: Block,
    },
    Assert(Expr),
    Mock {
        name: String,
        value: Expr,
    },
    Expr(Expr),
}

/// `let` or `var`.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub mutable: bool,
    /// More than one takes a tuple apart.
    pub names: Vec<String>,
    pub ty: Option<Type>,
    pub value: Expr,
}

/// Tells the expressions of a file apart, so that what the checker learns about
/// each one can be kept outside the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExprId(pub usize);

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub id: ExprId,
    pub position: Position,
    pub kind: ExprKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Integer(String),
    Decimal(String),
    Duration(String),
    /// An amount in US dollars, such as `0.02 usd`.
    Money(String),
    Text(String),
    Bool(bool),
    None,
    Name(String),
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Tuple(Vec<Expr>),
    Unary {
        operator: Symbol,
        value: Box<Expr>,
    },
    Binary {
        operator: Symbol,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `value is pattern`
    Is {
        value: Box<Expr>,
        pattern: Pattern,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Argument>,
    },
    Index {
        value: Box<Expr>,
        index: Box<Expr>,
    },
    Field {
        value: Box<Expr>,
        name: String,
        /// Written with `?.`
        safe: bool,
    },
    /// Postfix `?`: hands a failure to the caller.
    Try(Box<Expr>),
    Lambda {
        params: Vec<String>,
        body: Box<Expr>,
    },
    Block(Block),
    /// Changes to the database that happen together or not at all.
    Atomic(Block),
    If {
        condition: Box<Expr>,
        then: Block,
        otherwise: Option<Box<Expr>>,
    },
    Match {
        value: Box<Expr>,
        arms: Vec<(Pattern, Expr)>,
    },
    /// A call to one of the program's own routes, such as `post /tickets(...)`.
    Request {
        method: Keyword,
        path: Path,
        args: Vec<Argument>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Any,
    /// A number, text, `true`, `false` or `none`.
    Literal(Box<Expr>),
    Name {
        name: String,
        inner: Vec<Pattern>,
    },
}
