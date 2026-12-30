//! Turns tokens into a syntax tree. Stops at the first error, so that every
//! message is a cause and never a consequence.

mod expressions;
mod items;
mod patterns;
mod statements;
mod types;

use crate::ast::{Item, Path, Segment};
use crate::diagnostic::{Diagnostic, Position, Result};
use crate::lexer::tokenize;
use crate::token::{Keyword, Symbol, Token, TokenKind};

/// Code nested deeper than this is refused, so that a hostile file cannot
/// exhaust the stack.
const MAX_DEPTH: usize = 64;

/// Most operators and calls that can hang from each other. Like `MAX_DEPTH`,
/// it bounds the height of the tree.
const MAX_LINKS: usize = 128;

pub fn parse(source: &str) -> Result<Vec<Item>> {
    let mut parser = Parser {
        tokens: tokenize(source)?,
        next: 0,
        depth: 0,
        links: 0,
        expressions: 0,
    };
    parser.program()
}

struct Parser {
    tokens: Vec<Token>,
    next: usize,
    depth: usize,
    /// Operators and calls between the current token and the declaration.
    links: usize,
    /// How many expressions were read so far.
    expressions: usize,
}

impl Parser {
    fn peek(&self) -> &TokenKind {
        self.peek_at(0)
    }

    fn peek_at(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.next + offset)
            .map_or(&TokenKind::End, |token| &token.kind)
    }

    fn position(&self) -> Position {
        self.tokens
            .get(self.next)
            .or(self.tokens.last())
            .map_or(Position { line: 1, column: 1 }, |token| token.position)
    }

    fn advance(&mut self) {
        self.next += 1;
    }

    fn at(&self, symbol: Symbol) -> bool {
        *self.peek() == TokenKind::Symbol(symbol)
    }

    /// Consumes the symbol if it comes next.
    fn eat(&mut self, symbol: Symbol) -> bool {
        let found = self.at(symbol);
        if found {
            self.advance();
        }
        found
    }

    fn eat_keyword(&mut self, keyword: Keyword) -> bool {
        let found = *self.peek() == TokenKind::Keyword(keyword);
        if found {
            self.advance();
        }
        found
    }

    /// Consumes a word that is only special in one place, such as `retry`.
    fn eat_word(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), TokenKind::Name(name) if name == word);
        if found {
            self.advance();
        }
        found
    }

    fn expect(&mut self, symbol: Symbol) -> Result<()> {
        if self.eat(symbol) {
            return Ok(());
        }
        Err(self.unexpected(&format!("`{}`", symbol.text())))
    }

    fn expect_name(&mut self, what: &str) -> Result<String> {
        let TokenKind::Name(name) = self.peek() else {
            return Err(self.unexpected(what));
        };
        let name = name.clone();
        self.advance();
        Ok(name)
    }

    fn expect_integer(&mut self, what: &str) -> Result<String> {
        let TokenKind::Integer(digits) = self.peek() else {
            return Err(self.unexpected(what));
        };
        let digits = digits.clone();
        self.advance();
        Ok(digits)
    }

    fn expect_text(&mut self, what: &str) -> Result<String> {
        let TokenKind::Text(text) = self.peek() else {
            return Err(self.unexpected(what));
        };
        let text = text.clone();
        self.advance();
        Ok(text)
    }

    fn unexpected(&self, expected: &str) -> Diagnostic {
        Diagnostic::new(
            self.position(),
            format!("expected {expected}, found {}", self.peek()),
        )
    }

    fn skip_newlines(&mut self) {
        while *self.peek() == TokenKind::Newline {
            self.advance();
        }
    }

    /// Runs a rule that can contain itself, within the nesting limit.
    fn nested<T>(&mut self, rule: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth == MAX_DEPTH {
            return Err(
                Diagnostic::new(self.position(), "code is nested too deeply")
                    .with_help("move the inner part to its own function"),
            );
        }
        self.depth += 1;
        let result = rule(self);
        self.depth -= 1;
        result
    }

    /// Counts one more operator or call on the current branch of the tree.
    fn link(&mut self) -> Result<()> {
        if self.links == MAX_LINKS {
            return Err(Diagnostic::new(self.position(), "expression is too long")
                .with_help("split it into variables"));
        }
        self.links += 1;
        Ok(())
    }

    /// Reads one of several siblings. They do not hang from each other, so
    /// each starts from `start` and only the tallest one counts.
    fn sibling<T>(
        &mut self,
        start: usize,
        rule: &mut impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let tallest = std::mem::replace(&mut self.links, start);
        let part = rule(self)?;
        self.links = self.links.max(tallest);
        Ok(part)
    }

    /// Reads `rule, rule, ...` up to the closing symbol. A last comma is fine.
    fn comma_separated<T>(
        &mut self,
        close: Symbol,
        mut rule: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut parts = Vec::new();
        let start = self.links;
        self.skip_newlines();
        while !self.eat(close) {
            parts.push(self.sibling(start, &mut rule)?);
            self.skip_newlines();
            if !self.eat(Symbol::Comma) && !self.at(close) {
                return Err(self.unexpected(&format!("`,` or `{}`", close.text())));
            }
            self.skip_newlines();
        }
        Ok(parts)
    }

    /// Reads `{`, one rule per line, and `}`.
    fn lines<T>(&mut self, mut rule: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        self.expect(Symbol::OpenBrace)?;
        let mut parts = Vec::new();
        let start = self.links;
        self.skip_newlines();
        while !self.eat(Symbol::CloseBrace) {
            parts.push(self.sibling(start, &mut rule)?);
            self.end_of_line()?;
        }
        Ok(parts)
    }

    fn end_of_line(&mut self) -> Result<()> {
        let ended = matches!(self.peek(), TokenKind::Newline | TokenKind::End);
        if !ended && !self.at(Symbol::CloseBrace) {
            return Err(self.unexpected("end of line"));
        }
        self.skip_newlines();
        Ok(())
    }

    /// Reads one name, or `(a, b)` to take a tuple apart.
    fn names(&mut self) -> Result<Vec<String>> {
        if self.eat(Symbol::OpenParen) {
            return self.comma_separated(Symbol::CloseParen, |p| p.expect_name("a variable name"));
        }
        Ok(vec![self.expect_name("a variable name")?])
    }

    /// Reads a route path, such as `/tickets/:id`.
    fn path(&mut self) -> Result<Path> {
        let mut path = Path::new();
        while self.eat(Symbol::Slash) {
            let is_param = self.eat(Symbol::Colon);
            let name = self.expect_name("a path segment")?;
            path.push(if is_param {
                Segment::Param(name)
            } else {
                Segment::Fixed(name)
            });
        }
        Ok(path)
    }
}
