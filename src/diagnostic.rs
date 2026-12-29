//! Error messages: one cause, where it is, and how to fix it.

/// A place in the source, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub position: Position,
    pub message: String,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn new(position: Position, message: impl Into<String>) -> Self {
        Self {
            position,
            message: message.into(),
            help: None,
        }
    }

    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Formats the error with the source line it points at.
    pub fn render(&self, file: &str, source: &str) -> String {
        let Position { line, column } = self.position;
        let mut text = format!("{file}:{line}:{column}: {}", self.message);
        if let Some(code) = source.lines().nth(line.saturating_sub(1)) {
            text.push_str(&format!("\n  {}", code.trim()));
        }
        if let Some(help) = &self.help {
            text.push_str(&format!("\n  help: {help}"));
        }
        text
    }
}

pub type Result<T> = std::result::Result<T, Diagnostic>;
