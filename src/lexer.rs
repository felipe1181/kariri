//! Turns source text into tokens.
//!
//! A line break ends a statement, except inside `( )` and `[ ]`.

use crate::diagnostic::{Diagnostic, Position, Result};
use crate::token::{Keyword, Symbol, Token, TokenKind};

const TIME_UNITS: &[&str] = &["ms", "s", "m", "h", "d"];

pub fn tokenize(source: &str) -> Result<Vec<Token>> {
    let mut lexer = Lexer {
        rest: source,
        position: Position { line: 1, column: 1 },
        open: Vec::new(),
        tokens: Vec::new(),
    };
    while lexer.scan_token()? {}
    Ok(lexer.tokens)
}

struct Lexer<'a> {
    rest: &'a str,
    position: Position,
    /// Brackets still open, innermost last.
    open: Vec<Symbol>,
    tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    /// Scans one token. Returns `false` at the end of the file.
    fn scan_token(&mut self) -> Result<bool> {
        self.skip_blanks_and_comments();
        let start = self.position;
        let Some(first) = self.rest.chars().next() else {
            self.push(start, TokenKind::End);
            return Ok(false);
        };
        match first {
            '\n' => self.line_break(start),
            '"' => self.text(start)?,
            '0'..='9' => self.number(start)?,
            'a'..='z' | 'A'..='Z' | '_' => self.word(start),
            _ => self.symbol(start, first)?,
        }
        Ok(true)
    }

    fn push(&mut self, position: Position, kind: TokenKind) {
        self.tokens.push(Token { kind, position });
    }

    /// Consumes one character and keeps the position up to date.
    fn advance(&mut self) -> Option<char> {
        let mut chars = self.rest.chars();
        let c = chars.next()?;
        self.rest = chars.as_str();
        if c == '\n' {
            self.position.line += 1;
            self.position.column = 1;
        } else {
            self.position.column += 1;
        }
        Some(c)
    }

    fn take_while(&mut self, accept: impl Fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(c) = self.rest.chars().next().filter(|c| accept(*c)) {
            taken.push(c);
            self.advance();
        }
        taken
    }

    fn skip_blanks_and_comments(&mut self) {
        loop {
            self.take_while(|c| matches!(c, ' ' | '\t' | '\r'));
            if !self.rest.starts_with("//") {
                return;
            }
            self.take_while(|c| c != '\n');
        }
    }

    fn line_break(&mut self, start: Position) {
        self.advance();
        let inside_list = matches!(
            self.open.last(),
            Some(Symbol::OpenParen | Symbol::OpenBracket)
        );
        let repeated = self
            .tokens
            .last()
            .is_none_or(|token| token.kind == TokenKind::Newline);
        if !inside_list && !repeated {
            self.push(start, TokenKind::Newline);
        }
    }

    fn word(&mut self, start: Position) {
        let word = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
        let keyword = Keyword::ALL.iter().find(|k| k.text() == word);
        let kind = match keyword {
            Some(keyword) => TokenKind::Keyword(*keyword),
            None => TokenKind::Name(word),
        };
        self.push(start, kind);
    }

    fn number(&mut self, start: Position) -> Result<()> {
        let mut digits = self.take_while(|c| c.is_ascii_digit());
        let mut decimal = false;
        let mut ahead = self.rest.chars();
        // `1..9` is a range, so a dot only belongs to the number before a digit.
        if ahead.next() == Some('.') && ahead.next().is_some_and(|c| c.is_ascii_digit()) {
            decimal = true;
            self.advance();
            digits.push('.');
            digits.push_str(&self.take_while(|c| c.is_ascii_digit()));
        }
        let unit = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
        let kind = match (decimal, unit.as_str()) {
            (false, "") => TokenKind::Integer(digits),
            (true, "") => TokenKind::Decimal(digits),
            (false, unit) if TIME_UNITS.contains(&unit) => {
                TokenKind::Duration(format!("{digits}{unit}"))
            }
            _ => {
                return Err(
                    Diagnostic::new(start, format!("invalid number `{digits}{unit}`"))
                        .with_help("time units are ms, s, m, h and d, as in `90d`"),
                )
            }
        };
        self.push(start, kind);
        Ok(())
    }

    fn text(&mut self, start: Position) -> Result<()> {
        self.advance();
        let mut text = String::new();
        loop {
            let position = self.position;
            match self.advance() {
                Some('"') => break,
                Some('\\') => text.push(self.escape(position)?),
                None | Some('\n') => {
                    return Err(Diagnostic::new(start, "text is missing its closing `\"`"))
                }
                Some(c) => text.push(c),
            }
        }
        self.push(start, TokenKind::Text(text));
        Ok(())
    }

    fn escape(&mut self, position: Position) -> Result<char> {
        match self.advance() {
            Some('n') => Ok('\n'),
            Some('t') => Ok('\t'),
            Some('"') => Ok('"'),
            Some('\\') => Ok('\\'),
            _ => Err(Diagnostic::new(position, "unknown escape in text")
                .with_help("use \\n, \\t, \\\" or \\\\")),
        }
    }

    fn symbol(&mut self, start: Position, first: char) -> Result<()> {
        let Some(symbol) = Symbol::ALL
            .iter()
            .copied()
            .find(|s| self.rest.starts_with(s.text()))
        else {
            return Err(Diagnostic::new(
                start,
                format!("unexpected character `{first}`"),
            ));
        };
        for _ in symbol.text().chars() {
            self.advance();
        }
        self.track_bracket(start, symbol)?;
        self.push(start, TokenKind::Symbol(symbol));
        Ok(())
    }

    fn track_bracket(&mut self, start: Position, symbol: Symbol) -> Result<()> {
        let opening = match symbol {
            Symbol::OpenParen | Symbol::OpenBracket | Symbol::OpenBrace => {
                self.open.push(symbol);
                return Ok(());
            }
            Symbol::CloseParen => Symbol::OpenParen,
            Symbol::CloseBracket => Symbol::OpenBracket,
            Symbol::CloseBrace => Symbol::OpenBrace,
            _ => return Ok(()),
        };
        let found = symbol.text();
        match self.open.pop() {
            Some(open) if open == opening => Ok(()),
            Some(open) => Err(Diagnostic::new(
                start,
                format!("`{found}` does not close `{}`", open.text()),
            )),
            None => Err(Diagnostic::new(start, format!("`{found}` closes nothing"))),
        }
    }
}
