//! Lexer: UTF-8 source to positioned tokens.
//!
//! `+/` and `*/` are single tokens only in prefix position (the previous
//! token cannot end an expression); elsewhere they are separate tokens.

use crate::diagnostic::{codes, Diagnostic};
use crate::span::Span;

#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    Text(String),
    /// Source span of an interpolated expression, braces excluded.
    Expr(Span),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Ident(String),
    /// `_` is 0, `_n` is n.
    Placeholder(usize),
    Int(u128),
    Float(f64),
    Str(Vec<StrPart>),
    True,
    False,
    NoneLit,
    If,
    Else,
    While,
    Return,
    Break,
    Continue,
    Const,
    Local,
    And,
    Or,
    Not,
    In,
    Plus,
    Minus,
    Star,
    Slash,
    SlashSlash,
    Percent,
    Caret,
    PlusSlash,
    StarSlash,
    Pipe,
    PipeFilter,
    Coalesce,
    DotDot,
    Assign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Bang,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Semicolon,
    Arrow,
    Newline,
    Eof,
}

impl TokenKind {
    /// Whether a token can end an expression (used for `+/` / `*/`).
    fn can_end_expression(&self) -> bool {
        matches!(
            self,
            TokenKind::Ident(_)
                | TokenKind::Placeholder(_)
                | TokenKind::Int(_)
                | TokenKind::Float(_)
                | TokenKind::Str(_)
                | TokenKind::True
                | TokenKind::False
                | TokenKind::NoneLit
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
        )
    }

    pub fn describe(&self) -> &'static str {
        match self {
            TokenKind::Ident(_) => "identifier",
            TokenKind::Placeholder(_) => "placeholder",
            TokenKind::Int(_) => "integer",
            TokenKind::Float(_) => "float",
            TokenKind::Str(_) => "string",
            TokenKind::Newline => "newline",
            TokenKind::Eof => "end of input",
            _ => "token",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    end: usize,
    prev_can_end: bool,
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, Diagnostic> {
    Lexer::new(src, 0, src.len()).run()
}

/// Tokenizes an interpolation expression range with absolute spans.
pub fn tokenize_range(src: &str, span: Span) -> Result<Vec<Token>, Diagnostic> {
    Lexer::new(src, span.start, span.end).run()
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str, pos: usize, end: usize) -> Self {
        Self {
            src,
            pos,
            end,
            prev_can_end: false,
        }
    }

    fn slice(&self) -> &'a str {
        &self.src[self.pos..self.end]
    }

    fn peek(&self) -> Option<char> {
        self.slice().chars().next()
    }

    fn peek_second(&self) -> Option<char> {
        self.slice().chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.pos)
    }

    fn error(&self, code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic::syntax(code, message, span)
    }

    fn run(mut self) -> Result<Vec<Token>, Diagnostic> {
        let mut tokens = Vec::new();
        loop {
            // Skip horizontal whitespace and comments.
            loop {
                match self.peek() {
                    Some(c) if c != '\n' && c.is_whitespace() => {
                        self.bump();
                    }
                    Some('#') => {
                        while let Some(c) = self.peek() {
                            if c == '\n' {
                                break;
                            }
                            self.bump();
                        }
                    }
                    _ => break,
                }
            }
            let Some(c) = self.peek() else {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    span: Span::new(self.end, self.end),
                });
                return Ok(tokens);
            };
            let start = self.pos;
            let kind = if c == '\n' {
                self.bump();
                TokenKind::Newline
            } else if c == '"' {
                self.lex_string()?
            } else if c.is_ascii_digit() {
                self.lex_number()?
            } else if c.is_ascii_alphabetic() || c == '_' {
                self.lex_word()?
            } else {
                self.lex_operator()?
            };
            self.prev_can_end = kind.can_end_expression();
            tokens.push(Token {
                kind,
                span: self.span_from(start),
            });
        }
    }

    fn lex_operator(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        let rest = self.slice();
        let two = |s: &str| rest.starts_with(s);
        let kind = if two("..") {
            self.pos += 2;
            TokenKind::DotDot
        } else if two("??") {
            self.pos += 2;
            TokenKind::Coalesce
        } else if two("|?") {
            self.pos += 2;
            TokenKind::PipeFilter
        } else if two("//") {
            self.pos += 2;
            TokenKind::SlashSlash
        } else if two("==") {
            self.pos += 2;
            TokenKind::EqEq
        } else if two("!=") {
            self.pos += 2;
            TokenKind::NotEq
        } else if two("<=") {
            self.pos += 2;
            TokenKind::Le
        } else if two(">=") {
            self.pos += 2;
            TokenKind::Ge
        } else if two("->") {
            self.pos += 2;
            TokenKind::Arrow
        } else if two("+/") && !self.prev_can_end {
            self.pos += 2;
            TokenKind::PlusSlash
        } else if two("*/") && !self.prev_can_end {
            self.pos += 2;
            TokenKind::StarSlash
        } else {
            self.bump();
            match c_or(rest) {
                '+' => TokenKind::Plus,
                '-' => TokenKind::Minus,
                '*' => TokenKind::Star,
                '/' => TokenKind::Slash,
                '%' => TokenKind::Percent,
                '^' => TokenKind::Caret,
                '|' => TokenKind::Pipe,
                '=' => TokenKind::Assign,
                '<' => TokenKind::Lt,
                '>' => TokenKind::Gt,
                '!' => TokenKind::Bang,
                '(' => TokenKind::LParen,
                ')' => TokenKind::RParen,
                '[' => TokenKind::LBracket,
                ']' => TokenKind::RBracket,
                '{' => TokenKind::LBrace,
                '}' => TokenKind::RBrace,
                ',' => TokenKind::Comma,
                ':' => TokenKind::Colon,
                ';' => TokenKind::Semicolon,
                other => {
                    return Err(self.error(
                        codes::SYNTAX,
                        format!("unexpected character `{other}`"),
                        self.span_from(start),
                    ));
                }
            }
        };
        Ok(kind)
    }

    fn lex_word(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        let word = &self.src[start..self.pos];
        if word == "_" {
            return Ok(TokenKind::Placeholder(0));
        }
        if let Some(rest) = word.strip_prefix('_') {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                if rest.starts_with('0') {
                    return Err(self.error(
                        codes::PLACEHOLDER,
                        "placeholder indices start at `_1`; `_0` is not valid",
                        self.span_from(start),
                    ));
                }
                return rest
                    .parse::<usize>()
                    .map(TokenKind::Placeholder)
                    .map_err(|_| {
                        self.error(
                            codes::PLACEHOLDER,
                            "placeholder index is too large",
                            self.span_from(start),
                        )
                    });
            }
        }
        let kind = match word {
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "return" => TokenKind::Return,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "const" => TokenKind::Const,
            "local" => TokenKind::Local,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "none" => TokenKind::NoneLit,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "not" => TokenKind::Not,
            "in" => TokenKind::In,
            _ => TokenKind::Ident(word.to_string()),
        };
        Ok(kind)
    }

    fn lex_number(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        let mut text = String::new();
        let mut is_float = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                text.push(c);
                self.bump();
            } else if c == '_' && self.peek_second().is_some_and(|n| n.is_ascii_digit()) {
                self.bump();
            } else {
                break;
            }
        }
        if self.peek() == Some('.') && self.peek_second().is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            text.push('.');
            self.bump();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    text.push(c);
                    self.bump();
                } else if c == '_' && self.peek_second().is_some_and(|n| n.is_ascii_digit()) {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let mut look = self.slice().chars();
            look.next();
            let mut after = look.next();
            if matches!(after, Some('+' | '-')) {
                after = look.next();
            }
            if after.is_some_and(|c| c.is_ascii_digit()) {
                is_float = true;
                text.push('e');
                self.bump();
                if let Some(sign @ ('+' | '-')) = self.peek() {
                    text.push(sign);
                    self.bump();
                }
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        text.push(c);
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
        }
        let span = self.span_from(start);
        if is_float {
            let value = text
                .parse::<f64>()
                .map_err(|_| self.error(codes::LITERAL, "invalid floating-point literal", span))?;
            if !value.is_finite() {
                return Err(self.error(
                    codes::LITERAL,
                    "floating-point literal is not finite",
                    span,
                ));
            }
            Ok(TokenKind::Float(value))
        } else {
            text.parse::<u128>()
                .map(TokenKind::Int)
                .map_err(|_| self.error(codes::LITERAL, "integer literal is too large", span))
        }
    }

    fn lex_string(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        self.bump(); // opening quote
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.error(
                    codes::SYNTAX,
                    "unterminated string literal",
                    Span::new(start, self.pos),
                ));
            };
            match c {
                '"' => {
                    self.bump();
                    if !text.is_empty() {
                        parts.push(StrPart::Text(text));
                    }
                    return Ok(TokenKind::Str(parts));
                }
                '\\' => {
                    let esc_start = self.pos;
                    self.bump();
                    let Some(escaped) = self.bump() else {
                        return Err(self.error(
                            codes::SYNTAX,
                            "unterminated escape sequence",
                            Span::new(esc_start, self.pos),
                        ));
                    };
                    match escaped {
                        '"' => text.push('"'),
                        '\\' => text.push('\\'),
                        'n' => text.push('\n'),
                        't' => text.push('\t'),
                        'r' => text.push('\r'),
                        'e' => text.push('\u{1b}'),
                        '{' => text.push('{'),
                        other => {
                            return Err(self.error(
                                codes::SYNTAX,
                                format!("invalid escape sequence `\\{other}`"),
                                Span::new(esc_start, self.pos),
                            ));
                        }
                    }
                }
                '{' => {
                    self.bump();
                    let expr_start = self.pos;
                    let span = self.scan_interpolation(expr_start)?;
                    if !text.is_empty() {
                        parts.push(StrPart::Text(std::mem::take(&mut text)));
                    }
                    parts.push(StrPart::Expr(span));
                }
                _ => {
                    text.push(c);
                    self.bump();
                }
            }
        }
    }

    /// Scans to the matching `}` (nested braces, strings respected) and
    /// returns the span of the expression source.
    fn scan_interpolation(&mut self, expr_start: usize) -> Result<Span, Diagnostic> {
        let mut depth = 1usize;
        while depth > 0 {
            let Some(c) = self.peek() else {
                return Err(self.error(
                    codes::SYNTAX,
                    "unterminated string interpolation",
                    Span::new(expr_start, self.pos),
                ));
            };
            match c {
                '{' => {
                    depth += 1;
                    self.bump();
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        let end = self.pos;
                        self.bump();
                        return Ok(Span::new(expr_start, end));
                    }
                    self.bump();
                }
                '"' => {
                    self.skip_nested_string()?;
                }
                '\\' => {
                    self.bump();
                    self.bump();
                }
                _ => {
                    self.bump();
                }
            }
        }
        unreachable!()
    }

    /// Skips a nested string literal inside an interpolation.
    fn skip_nested_string(&mut self) -> Result<(), Diagnostic> {
        let start = self.pos;
        self.bump(); // opening quote
        loop {
            match self.bump() {
                None => {
                    return Err(self.error(
                        codes::SYNTAX,
                        "unterminated string literal",
                        Span::new(start, self.pos),
                    ));
                }
                Some('"') => return Ok(()),
                Some('\\') => {
                    self.bump();
                }
                Some(_) => {}
            }
        }
    }
}

fn c_or(s: &str) -> char {
    s.chars().next().unwrap_or('\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        tokenize(src)
            .unwrap()
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    #[test]
    fn reduction_is_a_single_token_only_in_prefix_position() {
        assert!(matches!(kinds("+/a")[0], TokenKind::PlusSlash));
        assert!(matches!(kinds("(+/a)")[1], TokenKind::PlusSlash));
        let infix = kinds("a+/b");
        assert!(matches!(infix[1], TokenKind::Plus));
        assert!(matches!(infix[2], TokenKind::Slash));
    }

    #[test]
    fn ranges_are_not_floats() {
        let tokens = kinds("1..10");
        assert!(matches!(tokens[0], TokenKind::Int(1)));
        assert!(matches!(tokens[1], TokenKind::DotDot));
        assert!(matches!(tokens[2], TokenKind::Int(10)));
        assert!(matches!(kinds("1.5")[0], TokenKind::Float(f) if f == 1.5));
    }

    #[test]
    fn spans_are_utf8_byte_offsets() {
        let tokens = tokenize("\"é\" x").unwrap();
        assert_eq!(tokens[0].span, Span::new(0, 4)); // quote + 2 bytes + quote
        assert_eq!(tokens[1].span, Span::new(5, 6));
    }

    #[test]
    fn interpolation_is_split_into_text_and_expression_spans() {
        let tokens = kinds("\"a{1+2}b\"");
        let TokenKind::Str(parts) = &tokens[0] else {
            panic!("expected a string");
        };
        assert_eq!(parts.len(), 3);
        assert!(matches!(&parts[0], StrPart::Text(t) if t == "a"));
        assert_eq!(parts[1], StrPart::Expr(Span::new(3, 6)));
        assert!(matches!(&parts[2], StrPart::Text(t) if t == "b"));
    }

    #[test]
    fn comments_and_shebang_are_ignored() {
        let tokens = kinds("#!/usr/bin/env zyq\n1 # trailing\n2");
        let meaningful: Vec<_> = tokens
            .into_iter()
            .filter(|kind| !matches!(kind, TokenKind::Newline | TokenKind::Eof))
            .collect();
        assert_eq!(meaningful.len(), 2);
    }

    #[test]
    fn placeholder_zero_is_rejected() {
        let err = tokenize("_0").unwrap_err();
        assert_eq!(err.code, codes::PLACEHOLDER);
    }

    #[test]
    fn non_finite_float_literals_are_rejected() {
        let err = tokenize("1e999").unwrap_err();
        assert_eq!(err.code, codes::LITERAL);
        assert_eq!(err.span, Span::new(0, 5));
        assert!(tokenize("1e308").is_ok());
        assert!(tokenize("1e-999").is_ok(), "underflow to zero is finite");
    }
}
