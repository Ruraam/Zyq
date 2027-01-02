//! ZYQ standard library, implemented as native functions over `zyq-core`.

mod json;
mod sha256;

pub fn sha256_reader_hex<R: std::io::Read>(
    reader: &mut R,
    path: &str,
) -> Result<String, Diagnostic> {
    sha256::digest_reader_hex(reader, path)
}

use std::cmp::Ordering;
use std::collections::HashSet;

use zyq_core::ast::{format_float, BinOp};
use zyq_core::codes;
use zyq_core::interp::{type_error, Engine};
use zyq_core::value::{SeqKind, Value};
use zyq_core::{Capability, Diagnostic, Span};

/// Capability needed by a global name, if any (static analysis aid).
pub fn capability_for(name: &str) -> Option<Capability> {
    match name {
        "stdin" => Some(Capability::Stdin),
        "read" | "lines" | "list_dir" | "exists" | "is_file" | "is_dir" | "sha256_file" => {
            Some(Capability::FsRead)
        }
        "write" | "append_file" => Some(Capability::FsWrite),
        "atomic_replace_if_hash" => Some(Capability::FsAtomicWrite),
        "env" => Some(Capability::Env),
        "args" => Some(Capability::Args),
        "run" => Some(Capability::Process),
        "terminal_info"
        | "terminal_write"
        | "terminal_session_begin"
        | "terminal_session_end"
        | "terminal_read" => Some(Capability::Terminal),
        _ => None,
    }
}

/// Installs every standard function on an engine instance.
pub fn install(engine: &mut Engine) {
    engine.register_native("len", 1, Some(1), len);
    engine.register_native("count", 1, Some(1), count);
    engine.register_native("count_true", 1, Some(1), count_true);
    engine.register_native("first", 1, Some(1), first);
    engine.register_native("last", 1, Some(1), last);
    engine.register_native("take", 2, Some(2), take);
    engine.register_native("drop", 2, Some(2), drop);
    engine.register_native("sort", 1, Some(1), sort);
    engine.register_native("reverse", 1, Some(1), reverse);
    engine.register_native("unique", 1, Some(1), unique);
    engine.register_native("min", 1, Some(1), min);
    engine.register_native("max", 1, Some(1), max);
    engine.register_native("sum", 1, Some(1), sum);
    engine.register_native("product", 1, Some(1), product);
    engine.register_native("fold", 2, Some(3), fold);
    engine.register_native("map", 2, Some(2), map);
    engine.register_native("filter", 2, Some(2), filter);
    engine.register_native("any", 2, Some(2), any);
    engine.register_native("all", 2, Some(2), all);
    engine.register_native("group_by", 2, Some(2), group_by);
    engine.register_native("keys", 1, Some(1), keys);
    engine.register_native("values", 1, Some(1), values);
    engine.register_native("items", 1, Some(1), items);
    engine.register_native("get", 2, Some(3), get);
    engine.register_native("copy", 1, Some(1), copy);
    engine.register_native("list", 1, Some(1), list);
    engine.register_native("append", 2, Some(2), append);
    engine.register_native("concat", 2, Some(2), concat);
    engine.register_native("eq", 2, Some(2), eq);
    engine.register_native("type", 1, Some(1), type_of);
    engine.register_native("str", 1, Some(1), str_of);
    engine.register_native("int", 1, Some(1), int_of);
    engine.register_native("float", 1, Some(1), float_of);
    engine.register_native("num", 1, Some(1), num_of);
    engine.register_native("upper", 1, Some(1), upper);
    engine.register_native("lower", 1, Some(1), lower);
    engine.register_native("split", 2, Some(2), split);
    engine.register_native("join", 2, Some(2), join);
    engine.register_native("trim", 1, Some(1), trim);
    engine.register_native("contains", 2, Some(2), contains);
    engine.register_native("starts_with", 2, Some(2), starts_with);
    engine.register_native("ends_with", 2, Some(2), ends_with);
    engine.register_native("replace", 3, Some(3), replace);
    engine.register_native("trim_start", 1, Some(1), trim_start);
    engine.register_native("trim_end", 1, Some(1), trim_end);
    engine.register_native("find", 2, Some(2), find);
    engine.register_native("repeat", 2, Some(2), repeat);
    engine.register_native("sort_by", 2, Some(2), sort_by);
    engine.register_native("flatten", 1, Some(1), flatten);
    engine.register_native("zip", 2, Some(2), zip);
    engine.register_native("enumerate", 1, Some(1), enumerate);
    engine.register_native("find_first", 2, Some(2), find_first);
    engine.register_native("append_file", 2, Some(2), append_file);
    engine.register_native("exists", 1, Some(1), exists);
    engine.register_native("is_file", 1, Some(1), is_file);
    engine.register_native("is_dir", 1, Some(1), is_dir);
    engine.register_native("basename", 1, Some(1), basename);
    engine.register_native("dirname", 1, Some(1), dirname);
    engine.register_native("join_path", 1, Some(1), join_path);
    engine.register_native("clamp", 3, Some(3), clamp);
    engine.register_native("sign", 1, Some(1), sign);
    engine.register_native("mean", 1, Some(1), mean);
    engine.register_native("gcd", 2, Some(2), gcd);
    engine.register_native("lcm", 2, Some(2), lcm);
    engine.register_native("abs", 1, Some(1), abs);
    engine.register_native("floor", 1, Some(1), floor);
    engine.register_native("ceil", 1, Some(1), ceil);
    engine.register_native("round", 1, Some(1), round);
    engine.register_native("sqrt", 1, Some(1), sqrt);
    engine.register_native("is_nan", 1, Some(1), is_nan);
    engine.register_native("is_inf", 1, Some(1), is_inf);
    engine.register_native("last_error", 0, Some(0), last_error);
    engine.register_native("args", 0, Some(0), args);
    engine.register_native("lines", 1, Some(1), lines);
    engine.register_native("read", 1, Some(1), read);
    engine.register_native("write", 2, Some(2), write);
    engine.register_native("atomic_replace_if_hash", 3, Some(3), atomic_replace_if_hash);
    engine.register_native("list_dir", 1, Some(1), list_dir);
    engine.register_native("env", 1, Some(1), env);
    engine.register_native("run", 1, Some(1), run);
    engine.register_native("terminal_info", 0, Some(0), terminal_info);
    engine.register_native("terminal_write", 1, Some(1), terminal_write);
    engine.register_native("terminal_session_begin", 0, Some(0), terminal_session_begin);
    engine.register_native("terminal_session_end", 0, Some(0), terminal_session_end);
    engine.register_native("terminal_read", 1, Some(1), terminal_read);
    engine.register_native("sleep_ms", 1, Some(1), sleep_ms);
    engine.register_native("monotonic_ms", 0, Some(0), monotonic_ms);
    engine.register_native("exit", 1, Some(1), exit);
    json::install(engine);
    sha256::install(engine);
}

fn err(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
    let diagnostic = Diagnostic::runtime(code, message, span);
    match code {
        codes::CONVERT | codes::IO | codes::ENV => diagnostic.recoverable(),
        _ => diagnostic,
    }
}

fn bool_arg(value: &Value, span: Span) -> Result<bool, Diagnostic> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(type_error(span, "a bool", other.type_name())),
    }
}

fn int_arg(value: &Value, span: Span) -> Result<i64, Diagnostic> {
    match value {
        Value::Int(i) => Ok(*i),
        other => Err(type_error(span, "an int", other.type_name())),
    }
}

fn collect(engine: &mut Engine, value: &Value, span: Span) -> Result<Vec<Value>, Diagnostic> {
    let mut iter = engine.iterate(value)?;
    let mut items = Vec::new();
    let mut guard = engine.temporary_guard();
    let mut accounted = 0usize;
    while let Some(item) = engine.next_item(&mut iter)? {
        items.push(item);
        let current = items.capacity() * std::mem::size_of::<Value>();
        if current > accounted {
            guard.grow(current - accounted);
            accounted = current;
            engine.check_temporary_memory(span)?;
        }
    }
    std::mem::drop(guard);
    Ok(items)
}

/// Converts a non-negative count to `usize` without silent truncation on
/// 32-bit targets: an out-of-range count simply means "all/never".
fn count_to_usize(n: i64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

fn empty_error(span: Span) -> Diagnostic {
    err(codes::EMPTY, "operation on an empty collection", span)
}

fn overflow(span: Span) -> Diagnostic {
    err(codes::OVERFLOW, "integer overflow", span)
}

// ---------------------------------------------------------------------------
// Core collection functions
// ---------------------------------------------------------------------------

fn len(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let length = match &args[0] {
        Value::List(obj) => obj.items().borrow().len() as i64,
        Value::Dict(obj) => obj.entries().borrow().len() as i64,
        Value::Str(text) => text.chars as i64,
        Value::Range(range) => range.len_i64().ok_or_else(|| overflow(span))?,
        other => {
            return Err(type_error(
                span,
                "a list, dict, string or range",
                other.type_name(),
            ));
        }
    };
    Ok(Value::Int(length))
}

fn count(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut n: i64 = 0;
    while engine.next_item(&mut iter)?.is_some() {
        n = n.checked_add(1).ok_or_else(|| overflow(span))?;
    }
    Ok(Value::Int(n))
}

fn count_true(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut n: i64 = 0;
    while let Some(item) = engine.next_item(&mut iter)? {
        if bool_arg(&item, span)? {
            n = n.checked_add(1).ok_or_else(|| overflow(span))?;
        }
    }
    Ok(Value::Int(n))
}

fn first(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Range(range) => range
            .get(0)
            .map(Value::Int)
            .ok_or_else(|| empty_error(span)),
        Value::List(obj) => obj
            .items()
            .borrow()
            .first()
            .cloned()
            .ok_or_else(|| empty_error(span)),
        Value::Str(text) => {
            let c = text.text.chars().next().ok_or_else(|| empty_error(span))?;
            engine.make_str_checked(c.to_string(), span)
        }
        other => {
            let mut iter = engine.iterate(other)?;
            engine
                .next_item(&mut iter)?
                .ok_or_else(|| empty_error(span))
        }
    }
}

fn last(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Range(range) => range
            .last()
            .map(Value::Int)
            .ok_or_else(|| empty_error(span)),
        Value::List(obj) => obj
            .items()
            .borrow()
            .last()
            .cloned()
            .ok_or_else(|| empty_error(span)),
        Value::Str(text) => {
            let c = text
                .text
                .chars()
                .next_back()
                .ok_or_else(|| empty_error(span))?;
            engine.make_str_checked(c.to_string(), span)
        }
        other => {
            let items = collect(engine, other, span)?;
            items.into_iter().last().ok_or_else(|| empty_error(span))
        }
    }
}

fn take(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let n = int_arg(&args[0], span)?;
    if n < 0 {
        return Err(err(codes::RANGE, "take count cannot be negative", span));
    }
    match &args[1] {
        Value::List(obj) => {
            let len = obj.items().borrow().len();
            let take_n = count_to_usize(n).min(len);
            engine.check_memory_hint(take_n.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::with_capacity(take_n);
            for index in 0..take_n {
                let item = {
                    let items = obj.items().borrow();
                    items.get(index).cloned()
                };
                let Some(item) = item else {
                    break;
                };
                out.push(item);
                if out.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(out))
        }
        Value::Str(text) => {
            let take_n = count_to_usize(n).min(text.chars);
            // Conservative upper bound for needed result bytes (no full source-size penalty when taking little).
            let max_bytes = take_n.saturating_mul(4).min(text.text.len());
            engine.check_memory_hint(max_bytes, span)?;
            let mut out = String::new();
            let mut taken = 0usize;
            for c in text.text.chars() {
                if taken >= take_n {
                    break;
                }
                out.push(c);
                taken += 1;
                if taken.is_multiple_of(256) {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(out.len(), span)?;
                }
            }
            engine.check_memory_hint(out.len(), span)?;
            engine.make_str_checked(out, span)
        }
        source @ Value::Stream(_) => Ok(engine.stream_take(source.clone(), n, span)),
        source @ (Value::Range(_) | Value::Seq(_)) => Ok(engine.make_seq(
            SeqKind::Take {
                source: source.clone(),
                count: n,
            },
            span,
        )),
        other => Err(type_error(span, "an iterable value", other.type_name())),
    }
}

fn drop(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let n = int_arg(&args[0], span)?;
    if n < 0 {
        return Err(err(codes::RANGE, "drop count cannot be negative", span));
    }
    match &args[1] {
        Value::List(obj) => {
            let len = obj.items().borrow().len();
            let skip = count_to_usize(n).min(len);
            let take_n = len.saturating_sub(skip);
            engine.check_memory_hint(take_n.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::with_capacity(take_n);
            for index in skip..len {
                let item = {
                    let items = obj.items().borrow();
                    items.get(index).cloned()
                };
                let Some(item) = item else {
                    break;
                };
                out.push(item);
                if out.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(out))
        }
        Value::Str(text) => {
            let skip_n = count_to_usize(n).min(text.chars);
            let remaining_chars = text.chars.saturating_sub(skip_n);
            // Conservative upper bound for needed result bytes (not full source when dropping most/all).
            let max_bytes = remaining_chars.saturating_mul(4).min(text.text.len());
            engine.check_memory_hint(max_bytes, span)?;
            let mut out = String::new();
            let mut seen = 0usize;
            let mut written = 0usize;
            for c in text.text.chars() {
                if seen < skip_n {
                    seen += 1;
                    if seen.is_multiple_of(256) {
                        engine.checkpoint(span)?;
                    }
                    continue;
                }
                out.push(c);
                written += 1;
                if written.is_multiple_of(256) {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(out.len(), span)?;
                }
            }
            engine.check_memory_hint(out.len(), span)?;
            engine.make_str_checked(out, span)
        }
        source @ Value::Stream(_) => Ok(engine.stream_drop(source.clone(), n, span)),
        source @ (Value::Range(_) | Value::Seq(_)) => Ok(engine.make_seq(
            SeqKind::Drop {
                source: source.clone(),
                count: n,
            },
            span,
        )),
        other => Err(type_error(span, "an iterable value", other.type_name())),
    }
}

fn sort(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut values = collect(engine, &args[0], span)?;
    let mut failure = None;
    values.sort_by(|a, b| {
        if failure.is_none() {
            if let Err(diagnostic) = engine.checkpoint(span) {
                failure = Some(diagnostic);
                return Ordering::Equal;
            }
        }
        match engine.compare_order(a, b, span) {
            Ok(ordering) => ordering,
            Err(diagnostic) => {
                failure = Some(diagnostic);
                Ordering::Equal
            }
        }
    });
    if let Some(diagnostic) = failure {
        return Err(diagnostic);
    }
    Ok(engine.make_list(values))
}

fn reverse(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::List(obj) => {
            let len = obj.items().borrow().len();
            engine.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::with_capacity(len);
            for offset in 0..len {
                let index = len - 1 - offset;
                let item = {
                    let items = obj.items().borrow();
                    items.get(index).cloned()
                };
                let Some(item) = item else {
                    break;
                };
                out.push(item);
                if out.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(out))
        }
        Value::Range(range) => Ok(Value::Range(range.reversed())),
        Value::Str(text) => {
            engine.check_memory_hint(text.text.len(), span)?;
            let mut out = String::with_capacity(text.text.len());
            let mut count = 0usize;
            for c in text.text.chars().rev() {
                out.push(c);
                count += 1;
                if count.is_multiple_of(256) {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(out.len(), span)?;
                }
            }
            engine.check_memory_hint(out.len(), span)?;
            engine.make_str_checked(out, span)
        }
        other => Err(type_error(
            span,
            "a list, range or string",
            other.type_name(),
        )),
    }
}

#[derive(Hash, PartialEq, Eq)]
enum UniqueKey {
    None,
    Bool(bool),
    Number(String),
    Str(String),
}

fn unique_key(value: &Value, span: Span) -> Result<UniqueKey, Diagnostic> {
    match value {
        Value::None => Ok(UniqueKey::None),
        Value::Bool(b) => Ok(UniqueKey::Bool(*b)),
        Value::Int(i) => Ok(UniqueKey::Number(i.to_string())),
        Value::Float(f) => {
            if f.is_nan() {
                return Err(err(
                    codes::KEY_TYPE,
                    "NaN cannot be used as a unique key",
                    span,
                ));
            }
            if f.fract() == 0.0 && *f >= i64::MIN as f64 && *f < 9_223_372_036_854_775_808.0 {
                Ok(UniqueKey::Number((*f as i64).to_string()))
            } else {
                Ok(UniqueKey::Number(format_float(*f)))
            }
        }
        Value::Str(s) => Ok(UniqueKey::Str(s.text.clone())),
        other => Err(type_error(span, "a hashable value", other.type_name())),
    }
}

fn unique(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let items = collect(engine, &args[0], span)?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        engine.checkpoint(span)?;
        let key = unique_key(&item, span)?;
        if seen.insert(key) {
            out.push(item);
        }
    }
    Ok(engine.make_list(out))
}

fn min(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut best = engine
        .next_item(&mut iter)?
        .ok_or_else(|| empty_error(span))?;
    while let Some(item) = engine.next_item(&mut iter)? {
        if engine.compare_order(&item, &best, span)? == Ordering::Less {
            best = item;
        }
    }
    Ok(best)
}

fn max(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut best = engine
        .next_item(&mut iter)?
        .ok_or_else(|| empty_error(span))?;
    while let Some(item) = engine.next_item(&mut iter)? {
        if engine.compare_order(&item, &best, span)? == Ordering::Greater {
            best = item;
        }
    }
    Ok(best)
}

fn sum(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut acc = Value::Int(0);
    while let Some(item) = engine.next_item(&mut iter)? {
        acc = engine.apply_binop(BinOp::Add, acc, item, span)?;
    }
    Ok(acc)
}

fn product(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut acc = Value::Int(1);
    while let Some(item) = engine.next_item(&mut iter)? {
        acc = engine.apply_binop(BinOp::Mul, acc, item, span)?;
    }
    Ok(acc)
}

fn fold(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let func = &args[0];
    let mut iter = engine.iterate(&args[1])?;
    let mut acc = match args.get(2) {
        Some(init) => init.clone(),
        None => engine
            .next_item(&mut iter)?
            .ok_or_else(|| empty_error(span))?,
    };
    while let Some(item) = engine.next_item(&mut iter)? {
        acc = engine.call_value(func, vec![acc, item], span)?;
    }
    Ok(acc)
}

fn map(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let func = &args[0];
    match &args[1] {
        Value::List(obj) => {
            // Progressive snapshot (budgeted) preserves snapshot semantics.
            let items = engine.snapshot_budgeted(obj, span)?;
            let len = items.len();
            engine.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::with_capacity(len);
            for (index, item) in items.into_iter().enumerate() {
                if index % 256 == 0 {
                    engine.checkpoint(span)?;
                }
                out.push(engine.call_value(func, vec![item], span)?);
                if out.len() % 256 == 0 {
                    engine.check_memory_hint(
                        out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(out))
        }
        source @ Value::Stream(_) => {
            Ok(engine.stream_map(source.clone(), func.clone(), false, span))
        }
        source if source.is_iterable() => Ok(engine.make_seq(
            SeqKind::Map {
                source: source.clone(),
                func: func.clone(),
            },
            span,
        )),
        other => Err(type_error(span, "an iterable value", other.type_name())),
    }
}

fn filter(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let func = &args[0];
    match &args[1] {
        Value::List(obj) => {
            // Progressive snapshot (budgeted) preserves snapshot semantics.
            let items = engine.snapshot_budgeted(obj, span)?;
            let len = items.len();
            // Conservative: filter may keep all elements.
            engine.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::new();
            for (index, item) in items.into_iter().enumerate() {
                if index % 256 == 0 {
                    engine.checkpoint(span)?;
                }
                let keep = engine.call_value(func, vec![item.clone()], span)?;
                if bool_arg(&keep, span)? {
                    out.push(item);
                    if out.len() % 256 == 0 {
                        engine.check_memory_hint(
                            out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                            span,
                        )?;
                    }
                }
            }
            Ok(engine.make_list(out))
        }
        source @ Value::Stream(_) => {
            Ok(engine.stream_map(source.clone(), func.clone(), true, span))
        }
        source if source.is_iterable() => Ok(engine.make_seq(
            SeqKind::Filter {
                source: source.clone(),
                func: func.clone(),
            },
            span,
        )),
        other => Err(type_error(span, "an iterable value", other.type_name())),
    }
}

fn any(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let predicate = &args[1];
    while let Some(item) = engine.next_item(&mut iter)? {
        let result = engine.call_value(predicate, vec![item], span)?;
        if bool_arg(&result, span)? {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

fn all(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let predicate = &args[1];
    while let Some(item) = engine.next_item(&mut iter)? {
        let result = engine.call_value(predicate, vec![item], span)?;
        if !bool_arg(&result, span)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

fn group_by(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let func = &args[1];
    let mut groups: Vec<(Value, Vec<Value>)> = Vec::new();
    let mut groups_bytes = 0usize;
    while let Some(item) = engine.next_item(&mut iter)? {
        engine.checkpoint(span)?;
        let key = engine.call_value(func, vec![item.clone()], span)?;
        let mut found = false;
        for (gi, (existing, bucket)) in groups.iter_mut().enumerate() {
            if gi % 256 == 0 {
                engine.checkpoint(span)?;
            }
            if engine.key_identical(&key, existing) {
                bucket.push(item.clone());
                let bucket_bytes = bucket
                    .capacity()
                    .saturating_mul(std::mem::size_of::<Value>());
                if bucket.len() % 256 == 0 {
                    engine.check_memory_hint(groups_bytes.saturating_add(bucket_bytes), span)?;
                }
                found = true;
                break;
            }
        }
        if !found {
            groups.push((key, vec![item]));
            let new_bytes = groups
                .capacity()
                .saturating_mul(std::mem::size_of::<(Value, Vec<Value>)>());
            if new_bytes > groups_bytes {
                groups_bytes = new_bytes;
                engine.check_memory_hint(groups_bytes, span)?;
            }
        }
    }
    let mut entries = Vec::with_capacity(groups.len());
    engine.check_memory_hint(
        groups
            .len()
            .saturating_mul(std::mem::size_of::<(Value, Value)>()),
        span,
    )?;
    for (index, (key, bucket)) in groups.into_iter().enumerate() {
        if index % 256 == 0 {
            engine.checkpoint(span)?;
        }
        entries.push((key, engine.make_list(bucket)));
    }
    // Keys are already distinct by construction above; make_dict_at validates keys and
    // re-scans for duplicates (quadratic). This is a known residual scan on this path.
    engine.make_dict_at(entries, span)
}

fn keys(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Dict(obj) => {
            let len = obj.entries().borrow().len();
            engine.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::with_capacity(len);
            for index in 0..len {
                let key = {
                    let entries = obj.entries().borrow();
                    entries.get(index).map(|(k, _)| k.clone())
                };
                let Some(key) = key else {
                    break;
                };
                out.push(key);
                if out.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(out))
        }
        other => Err(type_error(span, "a dict", other.type_name())),
    }
}

fn values(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Dict(obj) => {
            let len = obj.entries().borrow().len();
            engine.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut out = Vec::with_capacity(len);
            for index in 0..len {
                let value = {
                    let entries = obj.entries().borrow();
                    entries.get(index).map(|(_, v)| v.clone())
                };
                let Some(value) = value else {
                    break;
                };
                out.push(value);
                if out.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        out.capacity().saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(out))
        }
        other => Err(type_error(span, "a dict", other.type_name())),
    }
}

fn items(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Dict(obj) => {
            let entries = obj.entries().borrow().clone();
            let mut out = Vec::with_capacity(entries.len());
            for (index, (key, value)) in entries.into_iter().enumerate() {
                if index > 0 && index % 256 == 0 {
                    engine.checkpoint(span)?;
                }
                out.push(engine.make_list(vec![key, value]));
            }
            Ok(engine.make_list(out))
        }
        other => Err(type_error(span, "a dict", other.type_name())),
    }
}

fn get(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let default = args.get(2).cloned().unwrap_or(Value::None);
    match &args[0] {
        Value::Dict(obj) => match engine.dict_lookup(obj, &args[1]) {
            Some(value) => Ok(value),
            None => Ok(default),
        },
        other => Err(type_error(span, "a dict", other.type_name())),
    }
}

fn eq(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.elementwise_eq(args[0].clone(), args[1].clone(), span)
}

fn copy(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let root = args[0].ptr_id();
    match &args[0] {
        Value::List(obj) => {
            let len = obj.items().borrow().len();
            engine.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let new = engine.make_list(Vec::new());
            let mut copied = Vec::with_capacity(len);
            for index in 0..len {
                let item = {
                    let items = obj.items().borrow();
                    items.get(index).cloned()
                };
                let Some(item) = item else {
                    break;
                };
                let item = if item.ptr_id() == root && matches!(item, Value::List(_)) {
                    new.clone()
                } else {
                    item
                };
                copied.push(item);
                if copied.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        copied
                            .capacity()
                            .saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            if let Value::List(new_obj) = &new {
                *new_obj.items().borrow_mut() = copied;
            }
            Ok(new)
        }
        Value::Dict(obj) => {
            let len = obj.entries().borrow().len();
            engine.check_memory_hint(
                len.saturating_mul(std::mem::size_of::<(Value, Value)>()),
                span,
            )?;
            let new = engine.make_dict(Vec::new())?;
            let mut copied = Vec::with_capacity(len);
            for index in 0..len {
                let entry = {
                    let entries = obj.entries().borrow();
                    entries.get(index).cloned()
                };
                let Some((key, value)) = entry else {
                    break;
                };
                let key = if key.ptr_id() == root && matches!(key, Value::Dict(_)) {
                    new.clone()
                } else {
                    key
                };
                let value = if value.ptr_id() == root && matches!(value, Value::Dict(_)) {
                    new.clone()
                } else {
                    value
                };
                copied.push((key, value));
                if copied.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        copied
                            .capacity()
                            .saturating_mul(std::mem::size_of::<(Value, Value)>()),
                        span,
                    )?;
                }
            }
            if let Value::Dict(new_obj) = &new {
                *new_obj.entries().borrow_mut() = copied;
            }
            Ok(new)
        }
        other => Err(type_error(span, "a collection", other.type_name())),
    }
}

fn list(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let items = collect(engine, &args[0], span)?;
    Ok(engine.make_list(items))
}

fn append(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.list_append(&args[0], args[1].clone(), span)
}

fn concat(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match (&args[0], &args[1]) {
        (Value::List(a), Value::List(b)) => {
            let a_len = a.items().borrow().len();
            let b_len = b.items().borrow().len();
            let total = a_len.saturating_add(b_len);
            engine.check_memory_hint(total.saturating_mul(std::mem::size_of::<Value>()), span)?;
            let mut items = Vec::with_capacity(total);
            for index in 0..a_len {
                let item = {
                    let a_items = a.items().borrow();
                    a_items.get(index).cloned()
                };
                let Some(item) = item else {
                    break;
                };
                items.push(item);
                if items.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        items
                            .capacity()
                            .saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            for index in 0..b_len {
                let item = {
                    let b_items = b.items().borrow();
                    b_items.get(index).cloned()
                };
                let Some(item) = item else {
                    break;
                };
                items.push(item);
                if items.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(
                        items
                            .capacity()
                            .saturating_mul(std::mem::size_of::<Value>()),
                        span,
                    )?;
                }
            }
            Ok(engine.make_list(items))
        }
        (Value::Str(a), Value::Str(b)) => {
            let total = a.text.len().saturating_add(b.text.len());
            engine.check_memory_hint(total, span)?;
            engine.make_str_checked(format!("{}{}", a.text, b.text), span)
        }
        (a, b) => Err(type_error(
            span,
            "two lists or two strings",
            &format!("{} and {}", a.type_name(), b.type_name()),
        )),
    }
}

// ---------------------------------------------------------------------------
// Conversions and strings
// ---------------------------------------------------------------------------

fn type_of(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.make_str_checked(args[0].type_name(), span)
}

fn str_of(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let s = engine.format_value(&args[0])?;
    engine.make_str_checked(s, span)
}

fn truncate_float(value: f64, span: Span) -> Result<i64, Diagnostic> {
    if !value.is_finite() || value < i64::MIN as f64 || value >= 9_223_372_036_854_775_808.0 {
        return Err(err(
            codes::CONVERT,
            "float cannot be converted to int",
            span,
        ));
    }
    Ok(value as i64)
}

fn int_of(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Int(*i)),
        Value::Float(f) => Ok(Value::Int(truncate_float(*f, span)?)),
        Value::Str(text) => {
            let trimmed = text.text.trim();
            if let Ok(i) = trimmed.parse::<i64>() {
                Ok(Value::Int(i))
            } else if let Ok(f) = trimmed.parse::<f64>() {
                Ok(Value::Int(truncate_float(f, span)?))
            } else {
                Err(err(
                    codes::CONVERT,
                    format!("cannot convert `{}` to int", text.text),
                    span,
                ))
            }
        }
        other => Err(type_error(
            span,
            "an int, float or string",
            other.type_name(),
        )),
    }
}

fn float_of(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Float(*i as f64)),
        Value::Float(f) => Ok(Value::Float(*f)),
        Value::Str(text) => {
            let parsed = text.text.trim().parse::<f64>().map_err(|_| {
                err(
                    codes::CONVERT,
                    format!("cannot convert `{}` to float", text.text),
                    span,
                )
            })?;
            if !parsed.is_finite() {
                return Err(err(
                    codes::CONVERT,
                    format!("`{}` is not a finite float", text.text),
                    span,
                ));
            }
            Ok(Value::Float(parsed))
        }
        other => Err(type_error(
            span,
            "an int, float or string",
            other.type_name(),
        )),
    }
}

fn num_of(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(_) | Value::Float(_) => Ok(args[0].clone()),
        Value::Str(text) => {
            let trimmed = text.text.trim();
            if let Ok(i) = trimmed.parse::<i64>() {
                Ok(Value::Int(i))
            } else if let Ok(f) = trimmed.parse::<f64>() {
                if !f.is_finite() {
                    return Err(err(
                        codes::CONVERT,
                        format!("`{}` is not a finite number", text.text),
                        span,
                    ));
                }
                Ok(Value::Float(f))
            } else {
                Err(err(
                    codes::CONVERT,
                    format!("cannot convert `{}` to a number", text.text),
                    span,
                ))
            }
        }
        other => Err(type_error(span, "a number or string", other.type_name())),
    }
}

fn string_arg(value: &Value, span: Span) -> Result<&str, Diagnostic> {
    match value {
        Value::Str(text) => Ok(&text.text),
        other => Err(type_error(span, "a string", other.type_name())),
    }
}

fn upper(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let s = string_arg(&args[0], span)?;
    engine.checkpoint(span)?;
    engine.check_memory_hint(s.len(), span)?;
    engine.make_str_checked(s.to_uppercase(), span)
}

fn lower(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let s = string_arg(&args[0], span)?;
    engine.checkpoint(span)?;
    engine.check_memory_hint(s.len(), span)?;
    engine.make_str_checked(s.to_lowercase(), span)
}

fn trim(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let s = string_arg(&args[0], span)?;
    engine.checkpoint(span)?;
    engine.check_memory_hint(s.len(), span)?;
    engine.make_str_checked(s.trim(), span)
}

fn split(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let separator = string_arg(&args[1], span)?;
    if separator.is_empty() {
        return Err(err(codes::RANGE, "split separator cannot be empty", span));
    }
    let mut parts = Vec::new();
    for part in text.split(separator) {
        parts.push(engine.make_str_checked(part, span)?);
        if parts.len() % 256 == 0 {
            engine.checkpoint(span)?;
            engine.check_memory_hint(parts.capacity() * std::mem::size_of::<Value>(), span)?;
        }
    }
    Ok(engine.make_list(parts))
}

fn join(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let separator = string_arg(&args[1], span)?;
    let items = collect(engine, &args[0], span)?;
    let mut guard = engine.temporary_guard();
    let mut parts = Vec::with_capacity(items.len());
    let mut accounted = 0usize;
    for item in items {
        match item {
            Value::Str(text) => {
                let bytes = text.text.len() + std::mem::size_of::<String>();
                parts.push(text.text.clone());
                guard.grow(bytes);
                accounted += bytes;
                if accounted >= 256 {
                    accounted = 0;
                    engine.check_temporary_memory(span)?;
                }
            }
            other => return Err(type_error(span, "a list of strings", other.type_name())),
        }
    }
    let total = parts.iter().map(String::len).sum::<usize>().saturating_add(
        separator
            .len()
            .saturating_mul(parts.len().saturating_sub(1)),
    );
    guard.grow(total);
    engine.check_temporary_memory(span)?;
    let joined = parts.join(separator);
    std::mem::drop(guard);
    engine.make_str_checked(joined, span)
}

fn contains(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Str(text) => {
            let needle = string_arg(&args[1], span)?;
            engine.checkpoint(span)?;
            Ok(Value::Bool(text.text.contains(needle)))
        }
        Value::List(obj) => {
            let items = obj.items().borrow().clone();
            for item in items {
                if engine.values_equal(&args[1], &item, span)? {
                    return Ok(Value::Bool(true));
                }
            }
            Ok(Value::Bool(false))
        }
        other => Err(type_error(span, "a string or list", other.type_name())),
    }
}

/// Cooperative work quantum: one checkpoint per this many units of real
/// work (characters scanned/copied, positions compared, bytes repeated).
const WORK_QUANTUM: usize = 256;

/// Copies a string result in chunks that participate in the budget.
fn copy_result(engine: &mut Engine, text: &str, span: Span) -> Result<Value, Diagnostic> {
    engine.check_memory_hint(text.len(), span)?;
    let mut out = String::new();
    out.try_reserve_exact(text.len())
        .map_err(|_| err(codes::MEMORY, "cannot allocate the string result", span))?;
    let mut copied = 0usize;
    for c in text.chars() {
        out.push(c);
        copied += 1;
        if copied.is_multiple_of(WORK_QUANTUM) {
            engine.checkpoint(span)?;
        }
    }
    engine.make_str_checked(out, span)
}

fn trim_start(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let mut start = text.len();
    let mut scanned = 0usize;
    for (index, c) in text.char_indices() {
        scanned += 1;
        if scanned.is_multiple_of(WORK_QUANTUM) {
            engine.checkpoint(span)?;
        }
        if !c.is_whitespace() {
            start = index;
            break;
        }
    }
    copy_result(engine, &text[start..], span)
}

fn trim_end(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let mut end = 0usize;
    let mut scanned = 0usize;
    for (index, c) in text.char_indices().rev() {
        scanned += 1;
        if scanned.is_multiple_of(WORK_QUANTUM) {
            engine.checkpoint(span)?;
        }
        if !c.is_whitespace() {
            end = index + c.len_utf8();
            break;
        }
    }
    copy_result(engine, &text[..end], span)
}

fn atomic_replace_if_hash(
    engine: &mut Engine,
    args: &[Value],
    span: Span,
) -> Result<Value, Diagnostic> {
    let path = match &args[0] {
        Value::Str(value) => value.text.as_str(),
        other => return Err(type_error(span, "a string path", other.type_name())),
    };
    let expected_hash = match &args[1] {
        Value::Str(value) => value.text.as_str(),
        other => {
            return Err(type_error(
                span,
                "a string SHA-256 digest or \"absent\"",
                other.type_name(),
            ));
        }
    };
    let data = match &args[2] {
        Value::Str(value) => value.text.as_str(),
        other => return Err(type_error(span, "a string", other.type_name())),
    };
    if path.is_empty() || path.as_bytes().contains(&0) {
        return Err(err(
            codes::RANGE,
            "path must be non-empty and contain no NUL byte",
            span,
        ));
    }
    let valid_expected = expected_hash == "absent"
        || (expected_hash.len() == 64
            && expected_hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
    if !valid_expected {
        return Err(err(
            codes::RANGE,
            "expected digest must be \"absent\" or exactly 64 lowercase hexadecimal characters",
            span,
        ));
    }
    let result = engine.host_atomic_replace_if_hash(path, expected_hash, data, span)?;
    let status = match result {
        zyq_core::AtomicReplaceResult::Written => "written",
        zyq_core::AtomicReplaceResult::Conflict => "conflict",
        zyq_core::AtomicReplaceResult::PublishedNotDurable => "published_not_durable",
    };
    engine.make_str_checked(status.to_string(), span)
}

fn append_file(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    let text = string_arg(&args[1], span)?;
    engine.host_append_file(path, text, span)?;
    Ok(Value::None)
}

fn exists(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    Ok(Value::Bool(engine.host_path_exists(path, span)?))
}

fn is_file(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    Ok(Value::Bool(engine.host_path_is_file(path, span)?))
}

fn is_dir(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    Ok(Value::Bool(engine.host_path_is_dir(path, span)?))
}

fn charge(
    engine: &mut Engine,
    work: &mut usize,
    amount: usize,
    span: Span,
) -> Result<(), Diagnostic> {
    *work += amount;
    if *work >= WORK_QUANTUM {
        *work = 0;
        engine.checkpoint(span)?;
    }
    Ok(())
}

/// Lexical basename on Unix rules; no filesystem access, no normalization.
fn basename(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let bytes = text.as_bytes();
    let mut work = 0usize;
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'/' {
        end -= 1;
        charge(engine, &mut work, 1, span)?;
    }
    let result = if end == 0 {
        if text.is_empty() {
            ""
        } else {
            "/"
        }
    } else {
        let mut start = end;
        while start > 0 && bytes[start - 1] != b'/' {
            start -= 1;
            charge(engine, &mut work, 1, span)?;
        }
        &text[start..end]
    };
    copy_result(engine, result, span)
}

/// Lexical dirname on Unix rules; no filesystem access, no normalization.
fn dirname(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    if text.is_empty() {
        return engine.make_str_checked(".", span);
    }
    let bytes = text.as_bytes();
    let mut work = 0usize;
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'/' {
        end -= 1;
        charge(engine, &mut work, 1, span)?;
    }
    let result = if end == 0 {
        "/"
    } else {
        let mut start = end;
        while start > 0 && bytes[start - 1] != b'/' {
            start -= 1;
            charge(engine, &mut work, 1, span)?;
        }
        let mut parent_end = start;
        while parent_end > 0 && bytes[parent_end - 1] == b'/' {
            parent_end -= 1;
            charge(engine, &mut work, 1, span)?;
        }
        if parent_end == 0 {
            if text.starts_with('/') {
                "/"
            } else {
                "."
            }
        } else {
            &text[..parent_end]
        }
    };
    copy_result(engine, result, span)
}

fn join_path(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    // Exactly a list of strings: never consume a stream or another iterable.
    let Value::List(obj) = &args[0] else {
        return Err(type_error(span, "a list of strings", args[0].type_name()));
    };
    let parts = engine.snapshot_budgeted(obj, span)?;
    // Every pass is charged per component, independently of the produced
    // characters; empty components count too.
    let mut work = 0usize;
    for part in &parts {
        charge(engine, &mut work, 1, span)?;
        if !matches!(part, Value::Str(_)) {
            return Err(type_error(span, "a list of strings", part.type_name()));
        }
    }
    let mut total = 0usize;
    for part in &parts {
        charge(engine, &mut work, 1, span)?;
        if let Value::Str(text) = part {
            total = total.saturating_add(text.text.len() + 1);
        }
    }
    engine.check_memory_hint(total, span)?;
    let mut out = String::new();
    out.try_reserve_exact(total)
        .map_err(|_| err(codes::MEMORY, "cannot allocate the joined path", span))?;
    for (index, part) in parts.iter().enumerate() {
        charge(engine, &mut work, 1, span)?;
        let Value::Str(text) = part else {
            unreachable!("validated above")
        };
        if text.text.starts_with('/') {
            out.clear();
        } else if index > 0 && !out.is_empty() && !out.ends_with('/') {
            out.push('/');
            charge(engine, &mut work, 1, span)?;
        }
        for c in text.text.chars() {
            out.push(c);
            charge(engine, &mut work, c.len_utf8(), span)?;
        }
    }
    engine.make_str_checked(out, span)
}

fn find(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let needle = string_arg(&args[1], span)?;
    if needle.is_empty() {
        return Ok(Value::Int(0));
    }
    let text_bytes = text.as_bytes();
    let needle_bytes = needle.as_bytes();
    let mut code_points = 0usize;
    let mut byte_index = 0usize;
    // Every byte comparison is charged to the cooperative budget, so the
    // O(n·m) worst case is really bounded, not just the outer positions.
    let mut work = 0usize;
    while byte_index < text_bytes.len() {
        let available = text_bytes.len() - byte_index;
        let limit = needle_bytes.len().min(available);
        let mut matches = true;
        for offset in 0..limit {
            work += 1;
            if work.is_multiple_of(WORK_QUANTUM) {
                engine.checkpoint(span)?;
            }
            if text_bytes[byte_index + offset] != needle_bytes[offset] {
                matches = false;
                break;
            }
        }
        if matches && needle_bytes.len() <= available {
            return i64::try_from(code_points).map(Value::Int).map_err(|_| {
                err(
                    codes::OVERFLOW,
                    "code point index does not fit in an int",
                    span,
                )
            });
        }
        let c = text[byte_index..].chars().next().expect("char boundary");
        byte_index += c.len_utf8();
        code_points += 1;
    }
    Ok(Value::None)
}

fn repeat(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let count = int_arg(&args[1], span)?;
    if count < 0 {
        return Err(err(codes::RANGE, "repeat count cannot be negative", span));
    }
    if text.is_empty() {
        // Immediate, no traversal, whatever the count.
        return Ok(Value::str(""));
    }
    let count = usize::try_from(count).map_err(|_| {
        err(
            codes::OVERFLOW,
            "repeat count does not fit in usize on this target",
            span,
        )
    })?;
    let total = text.len().checked_mul(count).ok_or_else(|| {
        err(
            codes::OVERFLOW,
            "repeated string size overflows usize",
            span,
        )
    })?;
    engine.check_memory_hint(total, span)?;
    let mut out = String::new();
    out.try_reserve_exact(total)
        .map_err(|_| err(codes::MEMORY, "cannot allocate the repeated string", span))?;
    // Bound the work between two checks, even for one huge copy: the
    // copy itself is chunked by bytes, on character boundaries.
    let mut chunk = 0usize;
    for _ in 0..count {
        for c in text.chars() {
            out.push(c);
            chunk += c.len_utf8();
            if chunk >= WORK_QUANTUM {
                chunk = 0;
                engine.checkpoint(span)?;
            }
        }
    }
    Ok(Value::str(out))
}

fn sort_by(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.sort_by_value(&args[0], &args[1], span)
}

fn flatten(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.flatten_value(&args[0], span)
}

fn zip(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.zip_values(args[0].clone(), args[1].clone(), span)
}

fn enumerate(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.enumerate_value(&args[0], span)
}

fn find_first(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.find_first_value(&args[0], &args[1], span)
}

fn starts_with(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    Ok(Value::Bool(
        string_arg(&args[0], span)?.starts_with(string_arg(&args[1], span)?),
    ))
}

fn ends_with(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    Ok(Value::Bool(
        string_arg(&args[0], span)?.ends_with(string_arg(&args[1], span)?),
    ))
}

fn replace(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    let from = string_arg(&args[1], span)?;
    let to = string_arg(&args[2], span)?;
    if from.is_empty() {
        return Err(err(codes::RANGE, "replace pattern cannot be empty", span));
    }
    // Budgeted occurrence count: the result size is known before allocation.
    let mut matches = 0usize;
    let mut index = 0usize;
    let mut work = 0usize;
    while index < text.len() {
        if text[index..].starts_with(from) {
            matches += 1;
            index += from.len();
        } else {
            let c = text[index..].chars().next().expect("char boundary");
            index += c.len_utf8();
        }
        work += 1;
        if work.is_multiple_of(WORK_QUANTUM) {
            engine.checkpoint(span)?;
        }
    }
    let removed = matches
        .checked_mul(from.len())
        .ok_or_else(|| err(codes::OVERFLOW, "replace result size overflows", span))?;
    let added = matches
        .checked_mul(to.len())
        .ok_or_else(|| err(codes::OVERFLOW, "replace result size overflows", span))?;
    let estimated = text
        .len()
        .checked_sub(removed)
        .and_then(|size| size.checked_add(added))
        .ok_or_else(|| err(codes::OVERFLOW, "replace result size overflows", span))?;
    engine.check_memory_hint(estimated, span)?;
    let out = text.replace(from, to);
    engine.check_memory_hint(out.len(), span)?;
    engine.make_str_checked(out, span)
}

// ---------------------------------------------------------------------------
// Math
// ---------------------------------------------------------------------------

fn abs(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => i
            .checked_abs()
            .map(Value::Int)
            .ok_or_else(|| overflow(span)),
        Value::Float(f) => Ok(Value::Float(f.abs())),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn floor(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Int(*i)),
        Value::Float(f) => Ok(Value::Float(f.floor())),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn ceil(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Int(*i)),
        Value::Float(f) => Ok(Value::Float(f.ceil())),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn round(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Int(*i)),
        Value::Float(f) => Ok(Value::Float(f.round())),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn sqrt(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => {
            if *i < 0 {
                Err(err(codes::DOMAIN, "sqrt of a negative number", span))
            } else {
                Ok(Value::Float((*i as f64).sqrt()))
            }
        }
        Value::Float(f) => {
            if *f < 0.0 {
                Err(err(codes::DOMAIN, "sqrt of a negative number", span))
            } else {
                Ok(Value::Float(f.sqrt()))
            }
        }
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn is_nan_value(value: &Value) -> bool {
    matches!(value, Value::Float(f) if f.is_nan())
}

fn number_f64(value: &Value, span: Span) -> Result<f64, Diagnostic> {
    match value {
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn int_only(value: &Value, span: Span) -> Result<i64, Diagnostic> {
    match value {
        Value::Int(i) => Ok(*i),
        other => Err(type_error(span, "an int", other.type_name())),
    }
}

fn gcd_wide(engine: &mut Engine, a: i64, b: i64, span: Span) -> Result<i128, Diagnostic> {
    // Widened intermediates: |i64::MIN| does not fit in i64.
    let mut x = (a as i128).abs();
    let mut y = (b as i128).abs();
    while y != 0 {
        engine.checkpoint(span)?;
        let remainder = x % y;
        x = y;
        y = remainder;
    }
    Ok(x)
}

fn clamp(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    for arg in args.iter().take(3) {
        if is_nan_value(arg) {
            return Err(err(codes::DOMAIN, "clamp does not accept NaN", span));
        }
        if !arg.is_number() {
            return Err(type_error(span, "a number", arg.type_name()));
        }
    }
    let (value, min, max) = (&args[0], &args[1], &args[2]);
    if engine.compare_order(min, max, span)? == std::cmp::Ordering::Greater {
        return Err(err(
            codes::RANGE,
            "clamp minimum is greater than maximum",
            span,
        ));
    }
    if engine.compare_order(value, min, span)? == std::cmp::Ordering::Less {
        return Ok(min.clone());
    }
    if engine.compare_order(value, max, span)? == std::cmp::Ordering::Greater {
        return Ok(max.clone());
    }
    Ok(value.clone())
}

fn sign(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Int(i.signum())),
        Value::Float(f) => {
            if f.is_nan() {
                return Err(err(codes::DOMAIN, "sign of NaN", span));
            }
            Ok(Value::Int(if *f > 0.0 {
                1
            } else if *f < 0.0 {
                -1
            } else {
                0
            }))
        }
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn mean(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let mut iter = engine.iterate(&args[0])?;
    let mut sum = 0.0f64;
    let mut count = 0u64;
    while let Some(item) = engine.next_item(&mut iter)? {
        let value = number_f64(&item, span)?;
        sum += value;
        count = count
            .checked_add(1)
            .ok_or_else(|| err(codes::OVERFLOW, "mean element count overflow", span))?;
        if count.is_multiple_of(256) {
            engine.checkpoint(span)?;
        }
    }
    if count == 0 {
        return Err(err(codes::EMPTY, "mean of an empty collection", span));
    }
    Ok(Value::Float(sum / count as f64))
}

fn gcd(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let a = int_only(&args[0], span)?;
    let b = int_only(&args[1], span)?;
    let value = gcd_wide(engine, a, b, span)?;
    i64::try_from(value)
        .map(Value::Int)
        .map_err(|_| err(codes::OVERFLOW, "gcd result exceeds i64", span))
}

fn lcm(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let a = int_only(&args[0], span)?;
    let b = int_only(&args[1], span)?;
    if a == 0 || b == 0 {
        return Ok(Value::Int(0));
    }
    let common = gcd_wide(engine, a, b, span)?;
    let value = (a as i128).abs() / common * (b as i128).abs();
    i64::try_from(value)
        .map(Value::Int)
        .map_err(|_| err(codes::OVERFLOW, "lcm result exceeds i64", span))
}

fn is_nan(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(_) => Ok(Value::Bool(false)),
        Value::Float(f) => Ok(Value::Bool(f.is_nan())),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

fn is_inf(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(_) => Ok(Value::Bool(false)),
        Value::Float(f) => Ok(Value::Bool(f.is_infinite())),
        other => Err(type_error(span, "a number", other.type_name())),
    }
}

// ---------------------------------------------------------------------------
// Engine state
// ---------------------------------------------------------------------------

fn last_error(engine: &mut Engine, _args: &[Value], _span: Span) -> Result<Value, Diagnostic> {
    Ok(engine.last_error_value())
}

fn args(engine: &mut Engine, _args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    engine.require_capability(Capability::Args, span)?;
    let items: Vec<Value> = engine
        .args()
        .iter()
        .map(|a| Value::str(a.clone()))
        .collect();
    Ok(engine.make_list(items))
}

fn lines(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    let source = engine.host_open_lines(path, span)?;
    Ok(engine.make_line_stream(source, span))
}

fn read(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    let text = engine.host_read_file(path, span)?;
    engine.make_str_checked(text, span)
}

fn write(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    let data = string_arg(&args[1], span)?;
    engine.host_write_file(path, data, span)?;
    Ok(Value::None)
}

fn list_dir(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let path = string_arg(&args[0], span)?;
    let entries = engine.host_list_dir(path, span)?;
    let total = entries
        .iter()
        .map(|entry| entry.len().saturating_add(std::mem::size_of::<String>()))
        .sum::<usize>();
    engine.check_memory_hint(total, span)?;
    let mut values = Vec::with_capacity(entries.len());
    for (i, entry) in entries.into_iter().enumerate() {
        if i % 256 == 0 {
            engine.checkpoint(span)?;
            engine.check_temporary_memory(span)?;
        }
        values.push(engine.make_str_checked(entry, span)?);
    }
    Ok(engine.make_list(values))
}

fn env(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let name = string_arg(&args[0], span)?;
    match engine.host_env_var(name, span)? {
        Some(value) => engine.make_str_checked(value, span),
        None => Err(err(
            codes::ENV,
            format!("environment variable `{name}` is not set"),
            span,
        )),
    }
}

fn process_output_to_value(
    engine: &mut Engine,
    output: zyq_core::host::ProcessOutput,
    span: Span,
) -> Result<Value, Diagnostic> {
    engine.check_memory_hint(output.out.len().saturating_add(output.err.len()), span)?;
    let mut entries = Vec::new();
    match (output.code, output.signal) {
        (Some(code), _) => entries.push((engine.make_str_checked("code", span)?, Value::Int(code))),
        (None, Some(signal)) => {
            entries.push((engine.make_str_checked("code", span)?, Value::None));
            entries.push((engine.make_str_checked("signal", span)?, Value::Int(signal)));
        }
        (None, None) => entries.push((engine.make_str_checked("code", span)?, Value::None)),
    }
    entries.push((
        engine.make_str_checked("out", span)?,
        engine.make_str_checked(output.out, span)?,
    ));
    entries.push((
        engine.make_str_checked("err", span)?,
        engine.make_str_checked(output.err, span)?,
    ));
    if output.truncated {
        entries.push((
            engine.make_str_checked("truncated", span)?,
            Value::Bool(true),
        ));
    }
    engine.make_dict(entries)
}

fn terminal_info(engine: &mut Engine, _args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let info = engine.host_terminal_info(span)?;
    let entries = vec![
        (
            engine.make_str_checked("stdin_tty", span)?,
            Value::Bool(info.stdin_tty),
        ),
        (
            engine.make_str_checked("stdout_tty", span)?,
            Value::Bool(info.stdout_tty),
        ),
        (
            engine.make_str_checked("columns", span)?,
            info.columns
                .map(|v| Value::Int(v as i64))
                .unwrap_or(Value::None),
        ),
        (
            engine.make_str_checked("rows", span)?,
            info.rows
                .map(|v| Value::Int(v as i64))
                .unwrap_or(Value::None),
        ),
    ];
    engine.make_dict(entries)
}
fn terminal_write(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let text = string_arg(&args[0], span)?;
    engine.host_terminal_write(text, span)?;
    Ok(Value::None)
}

fn terminal_session_begin(
    engine: &mut Engine,
    _args: &[Value],
    span: Span,
) -> Result<Value, Diagnostic> {
    engine.host_terminal_session_begin(span)?;
    Ok(Value::None)
}

fn terminal_session_end(
    engine: &mut Engine,
    _args: &[Value],
    span: Span,
) -> Result<Value, Diagnostic> {
    engine.host_terminal_session_end(span)?;
    Ok(Value::None)
}

fn terminal_read(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let timeout_ms = int_arg(&args[0], span)?;
    if !(0..=2_147_483_647).contains(&timeout_ms) {
        return Err(err(
            codes::RANGE,
            "terminal_read timeout_ms must be between 0 and 2147483647",
            span,
        )
        .recoverable());
    }
    match engine.host_terminal_read(timeout_ms as u32, span)? {
        Some(token) => engine.make_str_checked(token, span),
        None => Ok(Value::None),
    }
}

fn run(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let argv_values = collect(engine, &args[0], span)?;
    let mut argv = Vec::with_capacity(argv_values.len());
    let mut total = 0usize;
    for value in argv_values {
        match value {
            Value::Str(text) => {
                total = total.saturating_add(text.text.len());
                if argv.len() % 256 == 0 {
                    engine.checkpoint(span)?;
                    engine.check_memory_hint(total, span)?;
                }
                argv.push(text.text.clone());
            }
            other => {
                return Err(type_error(span, "a list of strings", other.type_name()));
            }
        }
    }
    if argv.is_empty() {
        return Err(err(codes::TYPE, "run requires a non-empty argv", span));
    }
    engine.check_memory_hint(total, span)?;
    let output = engine.host_run_process(&argv, span)?;
    process_output_to_value(engine, output, span)
}

fn exit(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let code = int_arg(&args[0], span)?;
    if !(0..=255).contains(&code) {
        return Err(err(
            codes::RANGE,
            "exit code must be between 0 and 255",
            span,
        ));
    }
    Err(
        Diagnostic::runtime(codes::EXIT, format!("exit({code})"), span)
            .with_exit_signal(code as i32),
    )
}

/// Monotonic clock origin, fixed at first use. `monotonic_ms`
/// returns milliseconds since that origin; it never goes backwards
/// and is unrelated to wall-clock time.
fn monotonic_origin() -> std::time::Instant {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *ORIGIN.get_or_init(std::time::Instant::now)
}

fn monotonic_ms(_engine: &mut Engine, _args: &[Value], _span: Span) -> Result<Value, Diagnostic> {
    let elapsed = monotonic_origin().elapsed().as_millis();
    Ok(Value::Int(i64::try_from(elapsed).unwrap_or(i64::MAX)))
}

/// Sleep at most `ms` milliseconds, in short slices so the engine
/// deadline, fuel and pending terminal signals stay honoured: a
/// long sleep cannot outlive the run budget or ignore Ctrl-C/Z
/// handling in a terminal session.
fn sleep_ms(engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    let ms = int_arg(&args[0], span)?;
    if !(0..=2_147_483_647).contains(&ms) {
        return Err(err(
            codes::RANGE,
            "sleep_ms duration must be between 0 and 2147483647",
            span,
        )
        .recoverable());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms as u64);
    loop {
        engine.checkpoint(span)?;
        let now = std::time::Instant::now();
        if now >= deadline {
            return Ok(Value::None);
        }
        std::thread::sleep((deadline - now).min(std::time::Duration::from_millis(10)));
    }
}
