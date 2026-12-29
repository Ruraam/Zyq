//! Native JSON (B1): `from_json`, `to_json`, `to_json_pretty`.
//!
//! RFC 8259. Read errors are operational `E_JSON` (recoverable by `??`);
//! serialization refusals are programming `E_JSON` (not recoverable).
//! Resource limits keep their own codes and are never converted.

use std::collections::HashSet;
use std::rc::Rc;

use zyq_core::ast::format_float;
use zyq_core::{codes, Diagnostic, Engine, Span, Value};

use crate::string_arg;

const JSON_DEPTH_LIMIT: usize = 128;

pub(crate) fn install(engine: &mut Engine) {
    engine.register_native("from_json", 1, Some(1), from_json);
    engine.register_native("to_json", 1, Some(1), to_json);
    engine.register_native("to_json_pretty", 1, Some(1), to_json_pretty);
}

fn read_error(span: Span, offset: usize, message: impl Into<String>) -> Diagnostic {
    Diagnostic::runtime(
        codes::JSON,
        format!("invalid JSON at byte {offset}: {}", message.into()),
        span,
    )
    .recoverable()
}

fn write_error(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::runtime(codes::JSON, message, span)
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

struct JsonParser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    span: Span,
    depth: usize,
    produced: usize,
    next_account: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str, span: Span) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            span,
            depth: 0,
            produced: 0,
            next_account: 256,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Some(byte)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        read_error(self.span, self.pos, message)
    }

    fn account(&mut self, engine: &mut Engine, bytes: usize) -> Result<(), Diagnostic> {
        self.produced = self.produced.saturating_add(bytes);
        if self.produced >= self.next_account {
            self.next_account = self.produced.saturating_add(256);
            engine.check_memory_hint(self.produced, self.span)?;
        }
        Ok(())
    }

    fn parse_document(&mut self, engine: &mut Engine) -> Result<Value, Diagnostic> {
        self.skip_ws();
        let value = self.parse_value(engine)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(self.error("trailing content after the JSON value"));
        }
        Ok(value)
    }

    fn parse_value(&mut self, engine: &mut Engine) -> Result<Value, Diagnostic> {
        engine.checkpoint(self.span)?;
        // The limit counts containers, identically for parsing and
        // serialization: 128 nested containers are allowed, 129 are not.
        if matches!(self.peek(), Some(b'[' | b'{')) && self.depth >= JSON_DEPTH_LIMIT {
            return Err(Diagnostic::runtime(
                codes::DEPTH,
                "JSON nesting is too deep",
                self.span,
            ));
        }
        match self.peek() {
            Some(b'n') => {
                self.literal("null")?;
                Ok(Value::None)
            }
            Some(b't') => {
                self.literal("true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(Value::Bool(false))
            }
            Some(b'"') => {
                let text = self.parse_string(engine)?;
                self.account(engine, text.len() + 24)?;
                let v = engine.make_str_checked(text, self.span)?;
                Ok(v)
            }
            Some(b'[') => self.parse_array(engine),
            Some(b'{') => self.parse_object(engine),
            Some(b'-' | b'0'..=b'9') => self.parse_number(engine),
            _ => Err(self.error("expected a value")),
        }
    }

    fn literal(&mut self, expected: &str) -> Result<(), Diagnostic> {
        if self.bytes[self.pos..].starts_with(expected.as_bytes()) {
            self.pos += expected.len();
            Ok(())
        } else {
            Err(self.error(format!("expected `{expected}`")))
        }
    }

    fn parse_array(&mut self, engine: &mut Engine) -> Result<Value, Diagnostic> {
        self.pos += 1; // `[`
        self.depth += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(engine.make_list(items));
        }
        loop {
            let value = self.parse_value(engine)?;
            items.push(value);
            self.account(engine, std::mem::size_of::<Value>())?;
            self.skip_ws();
            let separator = self.pos;
            match self.bump() {
                Some(b',') => self.skip_ws(),
                Some(b']') => break,
                _ => return Err(read_error(self.span, separator, "expected `,` or `]`")),
            }
        }
        self.depth -= 1;
        engine.check_memory_hint(items.capacity() * std::mem::size_of::<Value>(), self.span)?;
        Ok(engine.make_list(items))
    }

    fn parse_object(&mut self, engine: &mut Engine) -> Result<Value, Diagnostic> {
        self.pos += 1; // `{`
        self.depth += 1;
        let mut seen: HashSet<String> = HashSet::new();
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(engine.make_dict_distinct(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.error("object key must be a string"));
            }
            let key_start = self.pos;
            let key = self.parse_string(engine)?;
            if !seen.insert(key.clone()) {
                return Err(read_error(
                    self.span,
                    key_start,
                    format!("duplicate object key `{key}`"),
                ));
            }
            self.skip_ws();
            let colon = self.pos;
            if self.bump() != Some(b':') {
                return Err(read_error(
                    self.span,
                    colon,
                    "expected `:` after object key",
                ));
            }
            self.skip_ws();
            let value = self.parse_value(engine)?;
            let key_val = engine.make_str_checked(key, self.span)?;
            entries.push((key_val, value));
            self.account(engine, std::mem::size_of::<(Value, Value)>())?;
            self.skip_ws();
            let separator = self.pos;
            match self.bump() {
                Some(b',') => {}
                Some(b'}') => break,
                _ => return Err(read_error(self.span, separator, "expected `,` or `}`")),
            }
        }
        self.depth -= 1;
        engine.check_memory_hint(
            entries.capacity() * std::mem::size_of::<(Value, Value)>(),
            self.span,
        )?;
        Ok(engine.make_dict_distinct(entries))
    }

    fn parse_string(&mut self, engine: &mut Engine) -> Result<String, Diagnostic> {
        debug_assert_eq!(self.peek(), Some(b'"'));
        self.pos += 1;
        let mut out = String::new();
        let mut since_check = 0usize;
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.error("unterminated string"));
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    engine.check_memory_hint(out.len(), self.span)?;
                    return Ok(out);
                }
                b'\\' => {
                    let escape_start = self.pos;
                    self.pos += 1;
                    let Some(escape) = self.bump() else {
                        return Err(read_error(self.span, escape_start, "unterminated escape"));
                    };
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.parse_unicode_escape(escape_start)?),
                        _ => {
                            return Err(read_error(
                                self.span,
                                escape_start,
                                "invalid escape sequence",
                            ));
                        }
                    }
                }
                0x00..=0x1f => return Err(self.error("control character in string")),
                _ => {
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| self.error("invalid UTF-8"))?;
                    let c = rest.chars().next().expect("non-empty");
                    self.pos += c.len_utf8();
                    out.push(c);
                }
            }
            since_check += 1;
            if since_check >= 256 {
                since_check = 0;
                engine.checkpoint(self.span)?;
                engine.check_memory_hint(out.len(), self.span)?;
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, Diagnostic> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit_position = self.pos;
            let Some(byte) = self.bump() else {
                return Err(read_error(
                    self.span,
                    digit_position,
                    "truncated `\\u` escape",
                ));
            };
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u32,
                b'a'..=b'f' => (byte - b'a' + 10) as u32,
                b'A'..=b'F' => (byte - b'A' + 10) as u32,
                _ => {
                    return Err(read_error(
                        self.span,
                        digit_position,
                        "invalid `\\u` escape",
                    ));
                }
            };
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn parse_unicode_escape(&mut self, escape_start: usize) -> Result<char, Diagnostic> {
        let first = self.hex4()?;
        let code = if (0xD800..=0xDBFF).contains(&first) {
            if !self.bytes[self.pos..].starts_with(b"\\u") {
                return Err(read_error(
                    self.span,
                    self.pos,
                    "high surrogate without a low surrogate",
                ));
            }
            self.pos += 2;
            let second = self.hex4()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(read_error(self.span, escape_start, "invalid low surrogate"));
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else if (0xDC00..=0xDFFF).contains(&first) {
            return Err(read_error(self.span, escape_start, "lone low surrogate"));
        } else {
            first
        };
        char::from_u32(code)
            .ok_or_else(|| read_error(self.span, escape_start, "invalid Unicode escape"))
    }

    fn parse_number(&mut self, engine: &mut Engine) -> Result<Value, Diagnostic> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.error("leading zero in number"));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.error("invalid number")),
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.error("expected digits after `.`"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.error("expected exponent digits"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        engine.checkpoint(self.span)?;
        let text = &self.text[start..self.pos];
        if is_float {
            let value = text
                .parse::<f64>()
                .map_err(|_| read_error(self.span, start, "invalid number"))?;
            if !value.is_finite() {
                return Err(read_error(self.span, start, "number is not finite"));
            }
            Ok(Value::Float(value))
        } else {
            text.parse::<i64>()
                .map(Value::Int)
                .map_err(|_| read_error(self.span, start, "integer is outside the i64 range"))
        }
    }
}

fn from_json(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    JsonParser::new(text, span).parse_document(engine)
}

// ---------------------------------------------------------------------------
// Serialization
// ---------------------------------------------------------------------------

struct JsonWriter {
    span: Span,
    seen: Vec<usize>,
    next_check: usize,
}

impl JsonWriter {
    fn new(span: Span) -> Self {
        Self {
            span,
            seen: Vec::new(),
            next_check: 256,
        }
    }

    fn account(&mut self, engine: &mut Engine, out: &str) -> Result<(), Diagnostic> {
        if out.len() >= self.next_check {
            self.next_check = out.len().saturating_add(256);
            engine.checkpoint(self.span)?;
            engine.check_memory_hint(out.len(), self.span)?;
        }
        Ok(())
    }

    fn push_string(
        &mut self,
        engine: &mut Engine,
        out: &mut String,
        text: &str,
    ) -> Result<(), Diagnostic> {
        out.push('"');
        let mut since = 0usize;
        for ch in text.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if c < ' ' => {
                    let code = c as u32;
                    out.push_str(&format!("\\u{:04x}", code));
                }
                c => out.push(c),
            }
            since += 1;
            if since >= 256 {
                since = 0;
                engine.checkpoint(self.span)?;
                engine.check_memory_hint(out.len(), self.span)?;
            }
        }
        out.push('"');
        self.account(engine, out)?;
        Ok(())
    }

    fn write_value(
        &mut self,
        engine: &mut Engine,
        value: &Value,
        out: &mut String,
        depth: usize,
        pretty: bool,
        indent: usize,
    ) -> Result<(), Diagnostic> {
        if matches!(value, Value::List(_) | Value::Dict(_)) && depth >= JSON_DEPTH_LIMIT {
            return Err(Diagnostic::runtime(
                codes::DEPTH,
                "JSON nesting is too deep",
                self.span,
            ));
        }
        engine.checkpoint(self.span)?;
        match value {
            Value::None => out.push_str("null"),
            Value::Bool(true) => out.push_str("true"),
            Value::Bool(false) => out.push_str("false"),
            Value::Int(i) => out.push_str(&i.to_string()),
            Value::Float(f) => {
                if !f.is_finite() {
                    return Err(write_error(
                        self.span,
                        "NaN and infinities cannot be serialized to JSON",
                    ));
                }
                out.push_str(&format_float(*f));
            }
            Value::Str(text) => self.push_string(engine, out, &text.text)?,
            Value::List(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if self.seen.contains(&id) {
                    return Err(write_error(
                        self.span,
                        "cyclic value cannot be serialized to JSON",
                    ));
                }
                self.seen.push(id);
                let items = {
                    let borrowed = obj.items().borrow();
                    engine.check_memory_hint(
                        borrowed.len() * std::mem::size_of::<Value>(),
                        self.span,
                    )?;
                    borrowed.clone()
                };
                if items.is_empty() {
                    out.push_str("[]");
                } else if pretty {
                    out.push_str("[\n");
                    for (index, item) in items.iter().enumerate() {
                        if index > 0 {
                            out.push_str(",\n");
                        }
                        push_indent(out, indent + 1);
                        self.write_value(engine, item, out, depth + 1, pretty, indent + 1)?;
                        self.account(engine, out)?;
                    }
                    out.push('\n');
                    push_indent(out, indent);
                    out.push(']');
                } else {
                    out.push('[');
                    for (index, item) in items.iter().enumerate() {
                        if index > 0 {
                            out.push(',');
                        }
                        self.write_value(engine, item, out, depth + 1, pretty, indent)?;
                        self.account(engine, out)?;
                    }
                    out.push(']');
                }
                self.seen.pop();
            }
            Value::Dict(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if self.seen.contains(&id) {
                    return Err(write_error(
                        self.span,
                        "cyclic value cannot be serialized to JSON",
                    ));
                }
                self.seen.push(id);
                let entries = {
                    let borrowed = obj.entries().borrow();
                    engine.check_memory_hint(
                        borrowed.len() * std::mem::size_of::<(Value, Value)>(),
                        self.span,
                    )?;
                    borrowed.clone()
                };
                if entries.is_empty() {
                    out.push_str("{}");
                } else if pretty {
                    out.push_str("{\n");
                    for (index, (key, item)) in entries.iter().enumerate() {
                        if index > 0 {
                            out.push_str(",\n");
                        }
                        let Value::Str(key) = key else {
                            return Err(write_error(
                                self.span,
                                format!(
                                    "non-string dictionary key ({}) cannot be serialized to JSON",
                                    key.type_name()
                                ),
                            ));
                        };
                        push_indent(out, indent + 1);
                        self.push_string(engine, out, &key.text)?;
                        out.push_str(": ");
                        self.write_value(engine, item, out, depth + 1, pretty, indent + 1)?;
                        self.account(engine, out)?;
                    }
                    out.push('\n');
                    push_indent(out, indent);
                    out.push('}');
                } else {
                    out.push('{');
                    for (index, (key, item)) in entries.iter().enumerate() {
                        if index > 0 {
                            out.push(',');
                        }
                        let Value::Str(key) = key else {
                            return Err(write_error(
                                self.span,
                                format!(
                                    "non-string dictionary key ({}) cannot be serialized to JSON",
                                    key.type_name()
                                ),
                            ));
                        };
                        self.push_string(engine, out, &key.text)?;
                        out.push(':');
                        self.write_value(engine, item, out, depth + 1, pretty, indent)?;
                        self.account(engine, out)?;
                    }
                    out.push('}');
                }
                self.seen.pop();
            }
            other => {
                return Err(write_error(
                    self.span,
                    format!(
                        "value of type {} cannot be serialized to JSON",
                        other.type_name()
                    ),
                ));
            }
        }
        Ok(())
    }
}

fn push_indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn serialize(
    engine: &mut Engine,
    args: &[Value],
    span: Span,
    pretty: bool,
) -> Result<Value, Diagnostic> {
    let mut out = String::new();
    let mut writer = JsonWriter::new(span);
    writer.write_value(engine, &args[0], &mut out, 0, pretty, 0)?;
    engine.make_str_checked(out, span)
}

fn to_json(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    serialize(engine, args, span, false)
}

fn to_json_pretty(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    serialize(engine, args, span, true)
}
