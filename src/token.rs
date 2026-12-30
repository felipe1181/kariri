//! The words and symbols of the language.

use crate::diagnostic::Position;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Name(String),
    Keyword(Keyword),
    Integer(String),
    Decimal(String),
    /// A number with a time unit, such as `90d`.
    Duration(String),
    Text(String),
    Symbol(Symbol),
    Newline,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub position: Position,
}

/// Declares an enum whose variants each have one spelling in the source.
macro_rules! spelled {
    ($(#[$doc:meta])* $name:ident { $($variant:ident => $text:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($variant,)+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            pub const fn text(self) -> &'static str {
                match self { $(Self::$variant => $text,)+ }
            }
        }
    };
}

spelled! {
    /// Words that cannot name a variable. They are still valid after a dot.
    Keyword {
        Fn => "fn",
        Let => "let",
        Var => "var",
        If => "if",
        Else => "else",
        For => "for",
        In => "in",
        While => "while",
        Match => "match",
        Break => "break",
        Continue => "continue",
        Return => "return",
        Is => "is",
        True => "true",
        False => "false",
        None => "none",
        Atomic => "atomic",
        Assert => "assert",
        Mock => "mock",
        Get => "get",
        Post => "post",
        Put => "put",
        Patch => "patch",
        Delete => "delete",
    }
}

spelled! {
    /// Longer spellings come first, so that the lexer can take the first match.
    Symbol {
        Arrow => "->",
        FatArrow => "=>",
        Equal => "==",
        NotEqual => "!=",
        LessEqual => "<=",
        GreaterEqual => ">=",
        And => "&&",
        Or => "||",
        PlusAssign => "+=",
        MinusAssign => "-=",
        StarAssign => "*=",
        SlashAssign => "/=",
        SafeDot => "?.",
        Range => "..",
        Assign => "=",
        Less => "<",
        Greater => ">",
        Plus => "+",
        Minus => "-",
        Star => "*",
        Slash => "/",
        Percent => "%",
        Bang => "!",
        Question => "?",
        Dot => ".",
        Comma => ",",
        Colon => ":",
        Pipe => "|",
        OpenParen => "(",
        CloseParen => ")",
        OpenBracket => "[",
        CloseBracket => "]",
        OpenBrace => "{",
        CloseBrace => "}",
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(text) | Self::Integer(text) | Self::Decimal(text) | Self::Duration(text) => {
                write!(f, "`{text}`")
            }
            Self::Keyword(keyword) => write!(f, "`{}`", keyword.text()),
            Self::Symbol(symbol) => write!(f, "`{}`", symbol.text()),
            Self::Text(_) => f.write_str("text"),
            Self::Newline => f.write_str("end of line"),
            Self::End => f.write_str("end of file"),
        }
    }
}
