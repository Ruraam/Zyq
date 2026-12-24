//! Strict JSON scanning and canonical `zyqssa/0` emission.

use std::collections::HashSet;

use super::error::SsaError;
use super::model::{Block, ConstValue, Extern, Function, Instr, Module, Param, Phi, Term};
use super::verify::verify;
use super::{FORMAT, TARGET};

const MAX_JSON_DEPTH: usize = 128;
const HEX: &[u8; 16] = b"0123456789abcdef";

#[derive(Clone, Debug, PartialEq)]
pub(super) enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

pub(super) fn parse(input: &str) -> Result<JsonValue, SsaError> {
    let mut parser = Parser { src: input, pos: 0 };
    parser.skip_ws();
    let value = parser.parse_value(0)?;
    if parser.pos != input.len() {
        return Err(SsaError::scan(
            parser.pos,
            "unexpected trailing bytes after the top-level value",
        ));
    }
    Ok(value)
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn bytes(&self) -> &[u8] {
        self.src.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, SsaError> {
        if depth > MAX_JSON_DEPTH {
            return Err(SsaError::scan(
                self.pos,
                format!("JSON nesting exceeds limit {MAX_JSON_DEPTH}"),
            ));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth),
            Some(b'[') => self.parse_array(depth),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal("null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(SsaError::scan(self.pos, "unexpected character")),
            None => Err(SsaError::scan(self.pos, "unexpected end of input")),
        }
    }

    fn parse_literal(&mut self, word: &str, value: JsonValue) -> Result<JsonValue, SsaError> {
        if self.src[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(SsaError::scan(
                self.pos,
                format!("invalid literal, expected `{word}`"),
            ))
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, SsaError> {
        self.pos += 1;
        let mut members = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(members));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(SsaError::scan(self.pos, "object key must be a string"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(SsaError::scan(self.pos, "expected `:` after object key"));
            }
            self.pos += 1;
            let value = self.parse_value(depth + 1)?;
            members.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(members));
                }
                Some(_) => {
                    return Err(SsaError::scan(self.pos, "expected `,` or `}` in object"));
                }
                None => return Err(SsaError::scan(self.pos, "unterminated object")),
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, SsaError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                Some(_) => {
                    return Err(SsaError::scan(self.pos, "expected `,` or `]` in array"));
                }
                None => return Err(SsaError::scan(self.pos, "unterminated array")),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, SsaError> {
        debug_assert_eq!(self.peek(), Some(b'"'));
        self.pos += 1;
        let mut out = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(SsaError::scan(self.pos, "unterminated string"));
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    self.parse_escape(&mut out)?;
                }
                0x00..=0x1f => {
                    return Err(SsaError::scan(self.pos, "raw control character in string"));
                }
                0x20..=0x7f => {
                    out.push(byte as char);
                    self.pos += 1;
                }
                _ => {
                    let ch = self.src[self.pos..]
                        .chars()
                        .next()
                        .expect("valid UTF-8 remainder");
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_escape(&mut self, out: &mut String) -> Result<(), SsaError> {
        let escape_start = self.pos;
        let Some(byte) = self.peek() else {
            return Err(SsaError::scan(self.pos, "unterminated string escape"));
        };
        match byte {
            b'"' => {
                out.push('"');
                self.pos += 1;
            }
            b'\\' => {
                out.push('\\');
                self.pos += 1;
            }
            b'/' => {
                out.push('/');
                self.pos += 1;
            }
            b'b' => {
                out.push('\u{0008}');
                self.pos += 1;
            }
            b'f' => {
                out.push('\u{000c}');
                self.pos += 1;
            }
            b'n' => {
                out.push('\n');
                self.pos += 1;
            }
            b'r' => {
                out.push('\r');
                self.pos += 1;
            }
            b't' => {
                out.push('\t');
                self.pos += 1;
            }
            b'u' => {
                self.pos += 1;
                let first = self.parse_hex4()?;
                if (0xd800..=0xdbff).contains(&first) {
                    let pair_start = self.pos;
                    if !self.src[self.pos..].starts_with("\\u") {
                        return Err(SsaError::scan(
                            pair_start,
                            "high surrogate must be followed immediately by a low surrogate",
                        ));
                    }
                    self.pos += 2;
                    let second = self.parse_hex4()?;
                    if !(0xdc00..=0xdfff).contains(&second) {
                        return Err(SsaError::scan(
                            pair_start,
                            "high surrogate is followed by a non-low surrogate",
                        ));
                    }
                    let scalar = 0x10000 + (((first - 0xd800) << 10) | (second - 0xdc00));
                    let ch = char::from_u32(scalar).ok_or_else(|| {
                        SsaError::scan(pair_start, "invalid Unicode surrogate pair")
                    })?;
                    out.push(ch);
                } else if (0xdc00..=0xdfff).contains(&first) {
                    return Err(SsaError::scan(escape_start, "isolated low surrogate"));
                } else {
                    let ch = char::from_u32(first)
                        .ok_or_else(|| SsaError::scan(escape_start, "invalid Unicode escape"))?;
                    out.push(ch);
                }
            }
            _ => return Err(SsaError::scan(escape_start, "unknown string escape")),
        }
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u32, SsaError> {
        let start = self.pos;
        let bytes = self.bytes();
        if self.pos + 4 > bytes.len() {
            return Err(SsaError::scan(start, "incomplete \\uXXXX escape"));
        }
        let mut value = 0u32;
        for offset in 0..4 {
            let digit = match bytes[self.pos + offset] {
                b'0'..=b'9' => bytes[self.pos + offset] - b'0',
                b'a'..=b'f' => bytes[self.pos + offset] - b'a' + 10,
                b'A'..=b'F' => bytes[self.pos + offset] - b'A' + 10,
                _ => return Err(SsaError::scan(start, "invalid hex digit in \\uXXXX escape")),
            };
            value = (value << 4) | u32::from(digit);
        }
        self.pos += 4;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<JsonValue, SsaError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(SsaError::scan(self.pos, "leading zero in JSON number"));
                }
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(SsaError::scan(self.pos, "invalid JSON number")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(SsaError::scan(
                    self.pos,
                    "fraction requires at least one digit",
                ));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(SsaError::scan(
                    self.pos,
                    "exponent requires at least one digit",
                ));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(JsonValue::Number(self.src[start..self.pos].to_string()))
    }
}

pub(super) fn check_duplicate_keys(value: &JsonValue) -> Result<(), SsaError> {
    match value {
        JsonValue::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                check_duplicate_keys_at(item, &format!("$[{index}]"))?;
            }
            Ok(())
        }
        JsonValue::Object(_) => check_duplicate_keys_at(value, "$"),
        _ => Ok(()),
    }
}

fn check_duplicate_keys_at(value: &JsonValue, path: &str) -> Result<(), SsaError> {
    match value {
        JsonValue::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                check_duplicate_keys_at(item, &format!("{path}[{index}]"))?;
            }
            Ok(())
        }
        JsonValue::Object(members) => {
            let mut seen = HashSet::new();
            for (key, child) in members {
                if !seen.insert(key.as_str()) {
                    return Err(SsaError::duplicate_key(path, key));
                }
                check_duplicate_keys_at(child, &format!("{path}.{key}"))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Verify a module and emit its compact canonical `zyqssa/0` JSON.
pub fn encode(module: &Module) -> Result<String, SsaError> {
    verify(module)?;
    Ok(encode_unchecked(module))
}

pub(super) fn encode_unchecked(module: &Module) -> String {
    let mut out = String::new();
    out.push_str("{\"format\":");
    push_json_string(&mut out, FORMAT);
    out.push_str(",\"target\":");
    push_json_string(&mut out, TARGET);
    out.push_str(",\"entry\":");
    push_json_string(&mut out, &module.entry);
    out.push_str(",\"functions\":[");
    for (index, function) in module.functions.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_function(&mut out, function);
    }
    out.push_str("],\"externs\":[");
    for (index, item) in module.externs.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_extern(&mut out, item);
    }
    out.push_str("]}");
    out
}

fn push_function(out: &mut String, function: &Function) {
    out.push_str("{\"name\":");
    push_json_string(out, &function.name);
    out.push_str(",\"params\":[");
    for (index, param) in function.params.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_param(out, param);
    }
    out.push_str("],\"ret\":");
    push_json_string(out, function.ret.as_str());
    out.push_str(",\"entry\":\"b0\",\"blocks\":[");
    for (index, block) in function.blocks.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_block(out, block);
    }
    out.push_str("]}");
}

fn push_param(out: &mut String, param: &Param) {
    out.push_str("{\"name\":");
    push_json_string(out, &param.name);
    out.push_str(",\"type\":");
    push_json_string(out, param.ty.as_str());
    out.push('}');
}

fn push_extern(out: &mut String, item: &Extern) {
    out.push_str("{\"name\":");
    push_json_string(out, &item.name);
    out.push_str(",\"params\":[");
    for (index, ty) in item.params.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_json_string(out, ty.as_str());
    }
    out.push_str("],\"ret\":");
    push_json_string(out, item.ret.as_str());
    out.push('}');
}

fn push_block(out: &mut String, block: &Block) {
    out.push_str("{\"id\":");
    push_json_string(out, &block.id);
    out.push_str(",\"phis\":[");
    for (index, phi) in block.phis.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_phi(out, phi);
    }
    out.push_str("],\"instrs\":[");
    for (index, instr) in block.instrs.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_instr(out, instr);
    }
    out.push_str("],\"term\":");
    push_term(out, &block.term);
    out.push('}');
}

fn push_phi(out: &mut String, phi: &Phi) {
    out.push_str("{\"dst\":");
    push_json_string(out, &phi.dst);
    out.push_str(",\"type\":");
    push_json_string(out, phi.ty.as_str());
    out.push_str(",\"inputs\":[");
    for (index, input) in phi.inputs.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('[');
        push_json_string(out, &input.label);
        out.push(',');
        push_json_string(out, &input.value);
        out.push(']');
    }
    out.push_str("]}");
}

fn push_instr(out: &mut String, instr: &Instr) {
    match instr {
        Instr::Const { dst, ty, value } => {
            out.push_str("{\"op\":\"const\",\"dst\":");
            push_json_string(out, dst);
            out.push_str(",\"type\":");
            push_json_string(out, ty.as_str());
            out.push_str(",\"value\":");
            match value {
                ConstValue::I64(number) => push_json_string(out, &number.to_string()),
                ConstValue::I1(bit) => out.push(if *bit { '1' } else { '0' }),
            }
            out.push('}');
        }
        Instr::Neg { dst, arg } => {
            out.push_str("{\"op\":\"neg\",\"dst\":");
            push_json_string(out, dst);
            out.push_str(",\"type\":\"i64\",\"arg\":");
            push_json_string(out, arg);
            out.push('}');
        }
        Instr::Binop { dst, op, lhs, rhs } => {
            out.push_str("{\"op\":\"binop\",\"dst\":");
            push_json_string(out, dst);
            out.push_str(",\"type\":\"i64\",\"binop\":");
            push_json_string(out, op.as_str());
            out.push_str(",\"lhs\":");
            push_json_string(out, lhs);
            out.push_str(",\"rhs\":");
            push_json_string(out, rhs);
            out.push('}');
        }
        Instr::Cmp { dst, op, lhs, rhs } => {
            out.push_str("{\"op\":\"cmp\",\"dst\":");
            push_json_string(out, dst);
            out.push_str(",\"type\":\"i1\",\"cmp\":");
            push_json_string(out, op.as_str());
            out.push_str(",\"lhs\":");
            push_json_string(out, lhs);
            out.push_str(",\"rhs\":");
            push_json_string(out, rhs);
            out.push('}');
        }
        Instr::Call { dst, func, args } => {
            out.push_str("{\"op\":\"call\"");
            if let Some(dst) = dst {
                out.push_str(",\"dst\":");
                push_json_string(out, dst);
            }
            out.push_str(",\"func\":");
            push_json_string(out, func);
            out.push_str(",\"args\":[");
            for (index, arg) in args.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                push_json_string(out, arg);
            }
            out.push_str("]}");
        }
    }
}

fn push_term(out: &mut String, term: &Term) {
    match term {
        Term::Ret { value } => {
            out.push_str("{\"op\":\"ret\"");
            if let Some(value) = value {
                out.push_str(",\"value\":");
                push_json_string(out, value);
            }
            out.push('}');
        }
        Term::Br { label } => {
            out.push_str("{\"op\":\"br\",\"label\":");
            push_json_string(out, label);
            out.push('}');
        }
        Term::CondBr {
            cond,
            then_label,
            else_label,
        } => {
            out.push_str("{\"op\":\"condbr\",\"cond\":");
            push_json_string(out, cond);
            out.push_str(",\"then\":");
            push_json_string(out, then_label);
            out.push_str(",\"else\":");
            push_json_string(out, else_label);
            out.push('}');
        }
        Term::Unreachable => out.push_str("{\"op\":\"unreachable\"}"),
    }
}

pub(super) fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{0009}' => out.push_str("\\t"),
            '\u{000a}' => out.push_str("\\n"),
            '\u{000c}' => out.push_str("\\f"),
            '\u{000d}' => out.push_str("\\r"),
            ch if (ch as u32) < 0x20 => {
                let value = ch as u32;
                out.push_str("\\u00");
                out.push(char::from(HEX[((value >> 4) & 0xf) as usize]));
                out.push(char::from(HEX[(value & 0xf) as usize]));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}
