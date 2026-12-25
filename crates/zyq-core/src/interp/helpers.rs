//! Free helper functions: environments, stream plans, errors, arithmetic (split from interp.rs, D6).
use super::*;

pub(crate) fn new_env(parent: Option<EnvRef>) -> EnvRef {
    Rc::new(RefCell::new(EnvData {
        vars: HashMap::new(),
        parent,
    }))
}

pub(crate) fn env_child(parent: &EnvRef) -> EnvRef {
    new_env(Some(parent.clone()))
}

pub(crate) fn declare(env: &EnvRef, name: &str, value: Value, is_const: bool) {
    env.borrow_mut()
        .vars
        .insert(name.to_string(), Binding { value, is_const });
}

pub(crate) fn lookup(env: &EnvRef, name: &str) -> Option<Value> {
    let mut current = Some(env.clone());
    while let Some(scope) = current {
        let borrowed = scope.borrow();
        if let Some(binding) = borrowed.vars.get(name) {
            return Some(binding.value.clone());
        }
        current = borrowed.parent.clone();
    }
    None
}

pub(crate) fn assign_var(
    env: &EnvRef,
    name: &str,
    value: Value,
    span: Span,
) -> Result<(), Diagnostic> {
    let mut current = Some(env.clone());
    while let Some(scope) = current {
        let mut borrowed = scope.borrow_mut();
        if let Some(binding) = borrowed.vars.get_mut(name) {
            if binding.is_const {
                return Err(runtime_error(
                    codes::CONST,
                    format!("cannot reassign constant `{name}`"),
                    span,
                ));
            }
            binding.value = value;
            return Ok(());
        }
        current = borrowed.parent.clone();
    }
    env.borrow_mut().vars.insert(
        name.to_string(),
        Binding {
            value,
            is_const: false,
        },
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

pub(crate) fn quote_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

pub(crate) fn list_snapshot(obj: &ListObj) -> Vec<Value> {
    obj.items().borrow().clone()
}

pub(crate) fn slice_indices(
    range: &RangeVal,
    len: usize,
    span: Span,
) -> Result<Vec<usize>, Diagnostic> {
    // v1 rule (spec §8): slice bounds are non-negative. Negative bounds
    // count from the end only after a dedicated slice specification.
    if range.start() < 0 || range.end() < 0 {
        return Err(runtime_error(
            codes::RANGE,
            "negative slice bounds are not specified in v1",
            span,
        ));
    }
    let mut out = Vec::new();
    if len == 0 {
        return Ok(out);
    }
    let len_i = len as i128;
    let step = range.step() as i128;
    let end = range.end() as i128;
    let mut current = range.start() as i128;
    if range.ascending() {
        while current <= end && current < len_i && out.len() < len {
            if current >= 0 {
                out.push(current as usize);
            }
            current += step;
        }
    } else {
        if current >= len_i {
            let skip = (current - (len_i - 1) + step - 1) / step;
            current -= skip * step;
        }
        while current >= end && current >= 0 && out.len() < len {
            out.push(current as usize);
            current -= step;
        }
    }
    Ok(out)
}

pub(crate) enum PullPlan {
    Host,
    Map { source: Value, func: Value },
    Filter { source: Value, func: Value },
    Pull { source: Value },
    Drop { source: Value, skip: i64 },
    Flatten { source: Value },
    Zip { left: Value, right: Value },
    Enumerate { source: Value, index: i128 },
    Iter,
    Value(Value),
    Done,
}

/// Inspects the shared stream state and reserves one pull. The borrow is
/// released before any host read or user function call.
pub(crate) fn stream_plan(core: &StreamCore) -> PullPlan {
    let mut kind = core.kind().borrow_mut();
    match &mut *kind {
        StreamKind::Host(_) => PullPlan::Host,
        StreamKind::Map { source, func } => PullPlan::Map {
            source: source.clone(),
            func: func.clone(),
        },
        StreamKind::Filter { source, func } => PullPlan::Filter {
            source: source.clone(),
            func: func.clone(),
        },
        StreamKind::Take { source, remaining } => {
            if *remaining <= 0 {
                PullPlan::Done
            } else {
                *remaining -= 1;
                PullPlan::Pull {
                    source: source.clone(),
                }
            }
        }
        StreamKind::Drop {
            source,
            remaining,
            dropped,
        } => {
            let skip = if *dropped {
                0
            } else {
                *dropped = true;
                std::mem::take(remaining)
            };
            PullPlan::Drop {
                source: source.clone(),
                skip,
            }
        }
        StreamKind::Flatten {
            source,
            pending,
            index,
        } => {
            if *index < pending.len() {
                let value = pending[*index].clone();
                *index += 1;
                PullPlan::Value(value)
            } else {
                PullPlan::Flatten {
                    source: source.clone(),
                }
            }
        }
        StreamKind::Zip { left, right } => PullPlan::Zip {
            left: left.clone(),
            right: right.clone(),
        },
        StreamKind::Enumerate { source, index } => {
            let current = *index;
            *index += 1;
            PullPlan::Enumerate {
                source: source.clone(),
                index: current,
            }
        }
        StreamKind::Iter { .. } => PullPlan::Iter,
        StreamKind::Closed => PullPlan::Done,
    }
}

pub(crate) fn stream_closed_error(span: Span) -> Diagnostic {
    runtime_error(
        codes::STREAM_CLOSED,
        "stream is closed after an error",
        span,
    )
}

/// Type-first key identity used by dictionaries, `in` and `group_by`.
pub(crate) fn key_identical(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::None, Value::None) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Str(a), Value::Str(b)) => a.text == b.text,
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => {
            cmp_int_float(*a, *b) == Some(Ordering::Equal)
        }
        _ => false,
    }
}

pub(crate) fn guard_mutation(iterating: bool, span: Span) -> Result<(), Diagnostic> {
    if iterating {
        Err(runtime_error(
            codes::MUTATION,
            "cannot mutate a collection while it is being iterated",
            span,
        ))
    } else {
        Ok(())
    }
}

pub fn type_error(span: Span, expected: &str, got: &str) -> Diagnostic {
    runtime_error(codes::TYPE, format!("expected {expected}, got {got}"), span)
}

pub fn runtime_error(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::runtime(code, message, span)
}

pub(crate) fn overflow_error(span: Span) -> Diagnostic {
    runtime_error(codes::OVERFLOW, "integer overflow", span)
}

pub(crate) fn divzero_error(span: Span, what: &str) -> Diagnostic {
    runtime_error(codes::DIVZERO, format!("{what} by zero"), span)
}

pub(crate) fn length_error(span: Span, left: u128, right: u128) -> Diagnostic {
    runtime_error(
        codes::LENGTH,
        format!("length mismatch: {left} and {right}"),
        span,
    )
}

pub(crate) fn index_error(span: Span, index: i64, len: u128) -> Diagnostic {
    Diagnostic::runtime(
        codes::INDEX,
        format!("index {index} out of bounds for length {len}"),
        span,
    )
    .recoverable()
}

/// Resolves a possibly negative index against a materialized length.
pub(crate) fn resolve_index(index: i64, len: usize) -> Option<usize> {
    let len = len as i128;
    let resolved = if index < 0 {
        len + index as i128
    } else {
        index as i128
    };
    if resolved < 0 || resolved >= len {
        None
    } else {
        usize::try_from(resolved).ok()
    }
}

/// Resolves a possibly negative index against a range length (u128,
/// because a full i64 range has 2^64 elements).
pub(crate) fn resolve_range_index(index: i64, len: u128) -> Option<u128> {
    let len = len as i128;
    let resolved = if index < 0 {
        len + index as i128
    } else {
        index as i128
    };
    if resolved < 0 || resolved >= len {
        None
    } else {
        u128::try_from(resolved).ok()
    }
}

// ---------------------------------------------------------------------------
// Numeric operations
// ---------------------------------------------------------------------------

pub(crate) fn int_arith(op: BinOp, a: i64, b: i64, span: Span) -> Result<Value, Diagnostic> {
    match op {
        BinOp::Add => a
            .checked_add(b)
            .map(Value::Int)
            .ok_or_else(|| overflow_error(span)),
        BinOp::Sub => a
            .checked_sub(b)
            .map(Value::Int)
            .ok_or_else(|| overflow_error(span)),
        BinOp::Mul => a
            .checked_mul(b)
            .map(Value::Int)
            .ok_or_else(|| overflow_error(span)),
        BinOp::Div => {
            if b == 0 {
                return Err(divzero_error(span, "division"));
            }
            Ok(Value::Float(a as f64 / b as f64))
        }
        BinOp::FloorDiv => {
            if b == 0 {
                return Err(divzero_error(span, "division"));
            }
            if a == i64::MIN && b == -1 {
                return Err(overflow_error(span));
            }
            let q = a / b;
            let r = a % b;
            let floored = if r != 0 && ((r < 0) != (b < 0)) {
                q - 1
            } else {
                q
            };
            Ok(Value::Int(floored))
        }
        BinOp::Mod => {
            if b == 0 {
                return Err(divzero_error(span, "modulo"));
            }
            if b == -1 {
                return Ok(Value::Int(0));
            }
            let r = a % b;
            let adjusted = if r != 0 && ((r < 0) != (b < 0)) {
                r + b
            } else {
                r
            };
            Ok(Value::Int(adjusted))
        }
        BinOp::Pow => int_pow(a, b, span),
        _ => Err(runtime_error(
            codes::INTERNAL,
            "unsupported integer operation",
            span,
        )),
    }
}

/// Integer exponentiation with exact saturation rules: bases 0, 1 and -1
/// never overflow, whatever the exponent magnitude.
pub(crate) fn int_pow(base: i64, exponent: i64, span: Span) -> Result<Value, Diagnostic> {
    if exponent < 0 {
        if base == 0 {
            return Err(runtime_error(
                codes::DIVZERO,
                "zero cannot be raised to a negative power",
                span,
            ));
        }
        // Exact parity first: the exponent may exceed 2^53 and lose its
        // parity if converted to f64 too early.
        let odd = exponent % 2 != 0;
        let sign_negative = base < 0 && odd;
        let magnitude = match base {
            1 => 1.0,
            -1 => 1.0,
            _ => (base as f64).abs().powf(-(exponent.unsigned_abs() as f64)),
        };
        return Ok(Value::Float(if sign_negative {
            -magnitude
        } else {
            magnitude
        }));
    }
    match base {
        0 => Ok(Value::Int(if exponent == 0 { 1 } else { 0 })),
        1 => Ok(Value::Int(1)),
        -1 => Ok(Value::Int(if exponent % 2 == 0 { 1 } else { -1 })),
        _ => {
            let exp = u32::try_from(exponent).map_err(|_| overflow_error(span))?;
            base.checked_pow(exp)
                .map(Value::Int)
                .ok_or_else(|| overflow_error(span))
        }
    }
}

/// `float ^ int` keeping the exact parity of the integer exponent.
pub(crate) fn float_pow_int_exponent(
    base: f64,
    exponent: i64,
    span: Span,
) -> Result<Value, Diagnostic> {
    if base == 0.0 && exponent < 0 {
        return Err(runtime_error(
            codes::DIVZERO,
            "zero cannot be raised to a negative power",
            span,
        ));
    }
    let odd = exponent % 2 != 0;
    let sign_negative = base.is_sign_negative() && odd;
    let magnitude = if exponent == 0 || base == 1.0 || base == -1.0 {
        1.0
    } else if exponent < 0 {
        base.abs().powf(-(exponent.unsigned_abs() as f64))
    } else {
        base.abs().powf(exponent as f64)
    };
    Ok(Value::Float(if sign_negative {
        -magnitude
    } else {
        magnitude
    }))
}

pub(crate) fn float_arith(op: BinOp, a: f64, b: f64, span: Span) -> Result<Value, Diagnostic> {
    let value = match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => a * b,
        BinOp::Div => {
            if b == 0.0 {
                return Err(divzero_error(span, "division"));
            }
            a / b
        }
        BinOp::FloorDiv => {
            if b == 0.0 {
                return Err(divzero_error(span, "division"));
            }
            (a / b).floor()
        }
        BinOp::Mod => {
            if b == 0.0 {
                return Err(divzero_error(span, "modulo"));
            }
            let r = a % b;
            if r != 0.0 && (r.is_sign_negative() != b.is_sign_negative()) {
                r + b
            } else {
                r
            }
        }
        BinOp::Pow => {
            if a == 0.0 && b < 0.0 {
                return Err(runtime_error(
                    codes::DIVZERO,
                    "zero cannot be raised to a negative power",
                    span,
                ));
            }
            a.powf(b)
        }
        _ => {
            return Err(runtime_error(
                codes::INTERNAL,
                "unsupported float operation",
                span,
            ));
        }
    };
    Ok(Value::Float(value))
}

/// Exact comparison of an i64 with an f64 (no precision loss).
pub(crate) fn cmp_int_float(i: i64, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    const TWO63: f64 = 9_223_372_036_854_775_808.0;
    if f == f64::INFINITY {
        return Some(Ordering::Less);
    }
    if f == f64::NEG_INFINITY {
        return Some(Ordering::Greater);
    }
    if f >= TWO63 {
        // i64::MAX rounds up to 2^63 as f64, so compare before casting.
        return Some(Ordering::Less);
    }
    if f < -TWO63 {
        return Some(Ordering::Greater);
    }
    let floor = f.floor();
    let floor_int = floor as i64;
    match i.cmp(&floor_int) {
        Ordering::Equal => {
            if f > floor {
                Some(Ordering::Less)
            } else if f < floor {
                Some(Ordering::Greater)
            } else {
                Some(Ordering::Equal)
            }
        }
        other => Some(other),
    }
}
