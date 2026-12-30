//! Types as the checker sees them, after names are resolved.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    Int,
    Float,
    Str,
    Email,
    Bool,
    Time,
    Duration,
    Money,
    Id,
    Unit,
    /// What `http` returns.
    Response,
    /// What a check named by `auth` receives.
    Request,
    /// A password or key. It cannot be printed, joined or sent to a model.
    Secret,
    /// What `err(e)` binds.
    Error,
    /// The type of code that does not finish, and of the item in `[]`.
    Never,
    /// A record, a table row or a set of variants.
    Named(String),
    /// A running actor.
    Actor(String),
    /// The name of an actor, used to reach a running one.
    Actors(String),
    /// The name of a table, used to reach its rows.
    Table(String),
    /// Rows still to be read from a table.
    Query(String),
    Module(Module),
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Tuple(Vec<Ty>),
    Optional(Box<Ty>),
    Fallible(Box<Ty>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    Http,
    Mail,
}

impl Ty {
    pub fn list(item: Ty) -> Self {
        Self::List(Box::new(item))
    }

    /// Makes a type optional. `T??` does not exist.
    pub fn optional(inner: Ty) -> Self {
        match inner {
            Self::Optional(_) => inner,
            _ => Self::Optional(Box::new(inner)),
        }
    }

    /// Makes a type fallible. `T!!` does not exist.
    pub fn fallible(inner: Ty) -> Self {
        match inner {
            Self::Fallible(_) => inner,
            _ => Self::Fallible(Box::new(inner)),
        }
    }

    /// The type under `?` and `!`.
    pub fn core(&self) -> &Self {
        match self {
            Self::Optional(inner) | Self::Fallible(inner) => inner.core(),
            _ => self,
        }
    }

    /// Whether a value of this type can be used where `target` is expected.
    pub fn fits(&self, target: &Self) -> bool {
        match (self, target) {
            (Self::Never, _) | (Self::Email, Self::Str) => true,
            (Self::Fallible(from), Self::Fallible(to))
            | (Self::Optional(from), Self::Optional(to))
            | (Self::List(from), Self::List(to)) => from.fits(to),
            (Self::Query(table), Self::Fallible(to)) => {
                Self::list(Self::Named(table.clone())).fits(to)
            }
            (Self::Map(key, value), Self::Map(to_key, to_value)) => {
                key.fits(to_key) && value.fits(to_value)
            }
            (Self::Tuple(from), Self::Tuple(to)) => {
                from.len() == to.len() && from.iter().zip(to).all(|(a, b)| a.fits(b))
            }
            (_, Self::Optional(to) | Self::Fallible(to)) => self.fits(to),
            _ => self == target,
        }
    }

    /// The type that holds both values, if there is one.
    pub fn join(self, other: Self) -> Option<Self> {
        if self.fits(&other) {
            return Some(other);
        }
        if other.fits(&self) {
            return Some(self);
        }
        match (self, other) {
            (Self::Optional(inner), value) | (value, Self::Optional(inner)) => {
                inner.join(value).map(Self::optional)
            }
            _ => None,
        }
    }

    /// Whether part of the type is still unknown, as in `[]`.
    pub fn is_incomplete(&self) -> bool {
        match self {
            Self::Never => true,
            Self::List(inner) | Self::Optional(inner) | Self::Fallible(inner) => {
                inner.is_incomplete()
            }
            Self::Map(key, value) => key.is_incomplete() || value.is_incomplete(),
            Self::Tuple(items) => items.iter().any(Self::is_incomplete),
            _ => false,
        }
    }

    pub fn holds_tuple(&self) -> bool {
        match self {
            Self::Tuple(_) => true,
            Self::List(inner) | Self::Optional(inner) | Self::Fallible(inner) => {
                inner.holds_tuple()
            }
            Self::Map(_, value) => value.holds_tuple(),
            _ => false,
        }
    }

    /// Whether the value can be a map key, be printed and become text.
    pub fn is_plain(&self) -> bool {
        self.has_order() || matches!(self, Self::Id | Self::Bool)
    }

    pub fn has_order(&self) -> bool {
        matches!(
            self,
            Self::Int
                | Self::Float
                | Self::Str
                | Self::Email
                | Self::Time
                | Self::Duration
                | Self::Money
        )
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Int => "Int",
            Self::Float => "Float",
            Self::Str => "Str",
            Self::Email => "Email",
            Self::Bool => "Bool",
            Self::Time => "Time",
            Self::Duration => "Duration",
            Self::Money => "Money",
            Self::Id => "Id",
            Self::Unit => "Unit",
            Self::Response => "Response",
            Self::Request => "Request",
            Self::Secret => "Secret",
            Self::Error => "Error",
            Self::Never => "_",
            Self::Module(Module::Http) => "http",
            Self::Module(Module::Mail) => "mail",
            Self::Named(name) | Self::Actor(name) => name,
            Self::Actors(name) => return write!(f, "actor {name}"),
            Self::Table(name) => return write!(f, "table {name}"),
            Self::Query(name) => return write!(f, "query of {name}"),
            Self::List(item) => return write!(f, "[{item}]"),
            Self::Map(key, value) => return write!(f, "{{{key}: {value}}}"),
            Self::Optional(inner) => return write!(f, "{inner}?"),
            Self::Fallible(inner) => return write!(f, "{inner}!"),
            Self::Tuple(items) => {
                let items: Vec<String> = items.iter().map(Self::to_string).collect();
                return write!(f, "({})", items.join(", "));
            }
        };
        f.write_str(name)
    }
}
