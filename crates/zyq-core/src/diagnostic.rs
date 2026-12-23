//! Structured diagnostics shared by every stage of the engine.

use crate::span::{SourceMap, Span};

/// Stable diagnostic codes used by the interpreter.
pub mod codes {
    pub const SYNTAX: &str = "E_SYNTAX";
    pub const LITERAL: &str = "E_LITERAL";
    pub const PLACEHOLDER: &str = "E_PLACEHOLDER";
    pub const TYPE: &str = "E_TYPE";
    pub const ARITY: &str = "E_ARITY";
    pub const UNDEFINED: &str = "E_UNDEFINED";
    pub const OVERFLOW: &str = "E_OVERFLOW";
    pub const DIVZERO: &str = "E_DIVZERO";
    pub const RANGE: &str = "E_RANGE";
    pub const LENGTH: &str = "E_LENGTH";
    pub const INDEX: &str = "E_INDEX";
    pub const KEY: &str = "E_KEY";
    pub const KEY_TYPE: &str = "E_KEY_TYPE";
    pub const EMPTY: &str = "E_EMPTY";
    pub const CONST: &str = "E_CONST";
    pub const MUTATION: &str = "E_MUTATION";
    pub const DOMAIN: &str = "E_DOMAIN";
    pub const CONVERT: &str = "E_CONVERT";
    pub const CAPABILITY: &str = "E_CAPABILITY";
    pub const IO: &str = "E_IO";
    pub const DEPTH: &str = "E_DEPTH";
    pub const RETURN: &str = "E_RETURN";
    pub const BREAK: &str = "E_BREAK";
    pub const INTERNAL: &str = "E_INTERNAL";
}

/// Whether a diagnostic was produced before or during execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Lexing, parsing or static semantic checks: exit code 2.
    Syntax,
    /// A programming or operational error at run time: exit code 1.
    Runtime,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub suggestion: Option<String>,
    pub phase: Phase,
    /// Operational errors are recoverable by `??`.
    pub recoverable: bool,
}

impl Diagnostic {
    pub fn new(phase: Phase, code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self {
            code,
            message: message.into(),
            span,
            suggestion: None,
            phase,
            recoverable: false,
        }
    }

    pub fn syntax(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self::new(Phase::Syntax, code, message, span)
    }

    pub fn runtime(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self::new(Phase::Runtime, code, message, span)
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    pub fn recoverable(mut self) -> Self {
        self.recoverable = true;
        self
    }

    pub fn exit_code(&self) -> i32 {
        match self.phase {
            Phase::Syntax => 2,
            Phase::Runtime => 1,
        }
    }

    /// Renders the diagnostic with a source excerpt and caret.
    pub fn render(&self, source: &str) -> String {
        let map = SourceMap::new(source);
        let (line, col) = map.line_col(source, self.span.start);
        let mut out = format!("{}: {}\n --> {}:{}\n", self.code, self.message, line, col);
        let text = map.line_text(source, line);
        if !text.is_empty() || col > 1 {
            let gutter = line.to_string();
            out.push_str(&format!("{} |\n", " ".repeat(gutter.len())));
            out.push_str(&format!("{} | {}\n", gutter, text));
            let pad = " ".repeat(col.saturating_sub(1));
            out.push_str(&format!("{} | {}^\n", " ".repeat(gutter.len()), pad));
        }
        if let Some(suggestion) = &self.suggestion {
            out.push_str(&format!(" = suggestion: {}\n", suggestion));
        }
        out
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Diagnostic {}
