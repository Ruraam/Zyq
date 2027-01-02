//! Structured diagnostics shared by every stage of the engine.

use crate::span::{SourceMap, Span};

/// Stable diagnostic codes used by the interpreter.
pub mod codes {
    pub const SYNTAX: &str = "E_SYNTAX";
    pub const USAGE: &str = "E_USAGE";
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
    pub const UNSUPPORTED: &str = "E_UNSUPPORTED";
    pub const NOT_FOUND: &str = "E_NOT_FOUND";
    pub const ENV: &str = "E_ENV";
    pub const STREAM_CLOSED: &str = "E_STREAM_CLOSED";
    pub const EXIT: &str = "E_EXIT";
    pub const FUEL: &str = "E_FUEL";
    pub const DEADLINE: &str = "E_DEADLINE";
    pub const MEMORY: &str = "E_MEMORY";
    pub const TIMEOUT: &str = "E_TIMEOUT";
    pub const JSON: &str = "E_JSON";
    pub const REENTRANT: &str = "E_REENTRANT";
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
    /// Source of the function body that produced a deferred diagnostic
    /// (REPL rendering); never serialized.
    origin: Option<String>,
    /// Requested process exit code carried by `exit(code)`.
    exit_signal: Option<i32>,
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
            origin: None,
            exit_signal: None,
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

    /// Points an otherwise unlocated error (host I/O, deferred stream
    /// errors) at the innermost relevant span.
    pub fn with_exit_signal(mut self, code: i32) -> Self {
        self.exit_signal = Some(code);
        self
    }

    pub fn exit_signal(&self) -> Option<i32> {
        self.exit_signal
    }

    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// Attaches the defining source of the failing function, without
    /// overwriting an origin already set by a nested call.
    pub fn with_origin(mut self, origin: Option<String>) -> Self {
        if self.origin.is_none() {
            self.origin = origin;
        }
        self
    }

    pub fn localize(mut self, span: Span) -> Self {
        if self.span == Span::default() {
            self.span = span;
        }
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

    /// Machine-readable rendering, strictly consistent with the text one.
    pub fn render_json(&self, source: &str) -> String {
        let map = SourceMap::new(source);
        let (line, column) = map.line_col(source, self.span.start);
        let (end_line, end_column) = map.line_col(source, self.span.end);
        let mut out = String::from("{");
        out.push_str("\"code\":");
        push_json_string(&mut out, self.code);
        out.push_str(",\"message\":");
        push_json_string(&mut out, &self.message);
        out.push_str(",\"phase\":");
        push_json_string(
            &mut out,
            match self.phase {
                Phase::Syntax => "syntax",
                Phase::Runtime => "runtime",
            },
        );
        out.push_str(&format!(
            ",\"span\":{{\"start\":{},\"end\":{},\"line\":{},\"column\":{},\"end_line\":{},\"end_column\":{}}}",
            self.span.start, self.span.end, line, column, end_line, end_column
        ));
        out.push_str(",\"suggestion\":");
        match &self.suggestion {
            Some(suggestion) => push_json_string(&mut out, suggestion),
            None => out.push_str("null"),
        }
        out.push('}');
        out
    }
}

/// Escapes a string as a JSON string literal (UTF-8 kept as-is).
pub fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Diagnostic {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localize_never_overwrites_an_existing_span() {
        let located = Diagnostic::runtime(codes::IO, "x", Span::new(5, 6));
        assert_eq!(located.localize(Span::new(1, 2)).span, Span::new(5, 6));
        let unlocated = Diagnostic::runtime(codes::IO, "x", Span::default());
        assert_eq!(unlocated.localize(Span::new(1, 2)).span, Span::new(1, 2));
    }
}
