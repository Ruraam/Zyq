//! Scalar/vectorised operators, comparison and equality (split from interp.rs, D6).
use super::*;

impl Engine {
    pub(crate) fn unary(
        &mut self,
        op: UnaryOp,
        value: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match &value {
            Value::List(obj) if matches!(op, UnaryOp::Neg | UnaryOp::Not) => {
                let items = list_snapshot(obj);
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.scalar_unary(op, &item, span)?);
                }
                Ok(self.alloc_list(out))
            }
            Value::Range(_) | Value::Seq(_) if matches!(op, UnaryOp::Neg | UnaryOp::Not) => {
                Ok(self.alloc_seq(SeqKind::Map1 { source: value, op }, span))
            }
            _ => self.scalar_unary(op, &value, span),
        }
    }

    pub(crate) fn scalar_unary(
        &mut self,
        op: UnaryOp,
        value: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match (op, value) {
            (UnaryOp::Neg, Value::Int(i)) => i
                .checked_neg()
                .map(Value::Int)
                .ok_or_else(|| overflow_error(span)),
            (UnaryOp::Neg, Value::Float(f)) => Ok(Value::Float(-f)),
            (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
            (UnaryOp::Neg, other) => Err(type_error(span, "a number", other.type_name())),
            (UnaryOp::Not, other) => Err(type_error(span, "a bool", other.type_name())),
        }
    }

    pub(crate) fn binary(
        &mut self,
        op: BinOp,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match op {
            BinOp::Eq | BinOp::Ne | BinOp::In | BinOp::And | BinOp::Or | BinOp::Coalesce => {
                self.apply_scalar(op, &left, &right, span)
            }
            _ if left.is_collection() || right.is_collection() => {
                self.vectorize(op, left, right, span)
            }
            _ => self.apply_scalar(op, &left, &right, span),
        }
    }

    pub(crate) fn apply_scalar(
        &mut self,
        op: BinOp,
        left: &Value,
        right: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match op {
            BinOp::Eq => Ok(Value::Bool(self.equal(left, right, span)?)),
            BinOp::Ne => Ok(Value::Bool(!self.equal(left, right, span)?)),
            BinOp::In => self.membership(left, right, span),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                Ok(Value::Bool(self.scalar_compare(op, left, right, span)?))
            }
            BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::FloorDiv
            | BinOp::Mod
            | BinOp::Pow => self.scalar_arith(op, left.clone(), right.clone(), span),
            BinOp::And => {
                let a = self.require_bool(left.clone(), span)?;
                let b = self.require_bool(right.clone(), span)?;
                Ok(Value::Bool(a && b))
            }
            BinOp::Or => {
                let a = self.require_bool(left.clone(), span)?;
                let b = self.require_bool(right.clone(), span)?;
                Ok(Value::Bool(a || b))
            }
            BinOp::Coalesce => Ok(if matches!(left, Value::None) {
                right.clone()
            } else {
                left.clone()
            }),
        }
    }

    pub(crate) fn vectorize(
        &mut self,
        op: BinOp,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let left_coll = left.is_collection();
        let right_coll = right.is_collection();
        if !left_coll && !right_coll {
            return self.apply_scalar(op, &left, &right, span);
        }
        if let (Some(a), Some(b)) = (self.known_len(&left), self.known_len(&right)) {
            if a != b {
                return Err(length_error(span, a, b));
            }
        }
        match (&left, &right) {
            (Value::List(l), Value::List(r)) => {
                let left_items = self.snapshot_budgeted(l, span)?;
                let right_items = self.snapshot_budgeted(r, span)?;
                if left_items.len() != right_items.len() {
                    return Err(length_error(
                        span,
                        left_items.len() as u128,
                        right_items.len() as u128,
                    ));
                }
                let mut out = Vec::with_capacity(left_items.len());
                for (a, b) in left_items.into_iter().zip(right_items) {
                    out.push(self.apply_scalar(op, &a, &b, span)?);
                }
                Ok(self.alloc_list(out))
            }
            (Value::List(l), _) if !right_coll => {
                let items = list_snapshot(l);
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.apply_scalar(op, &item, &right, span)?);
                }
                Ok(self.alloc_list(out))
            }
            (_, Value::List(r)) if !left_coll => {
                let items = list_snapshot(r);
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.apply_scalar(op, &left, &item, span)?);
                }
                Ok(self.alloc_list(out))
            }
            _ => Ok(self.alloc_seq(SeqKind::Map2 { left, right, op }, span)),
        }
    }

    pub(crate) fn known_len(&self, value: &Value) -> Option<u128> {
        match value {
            Value::List(obj) => Some(obj.items().borrow().len() as u128),
            Value::Range(range) => Some(range.len_u128()),
            _ => None,
        }
    }

    pub(crate) fn scalar_arith(
        &mut self,
        op: BinOp,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match (&left, &right) {
            (Value::Int(a), Value::Int(b)) => int_arith(op, *a, *b, span),
            (Value::Float(a), Value::Int(b)) if op == BinOp::Pow => {
                float_pow_int_exponent(*a, *b, span)
            }
            _ if left.is_number() && right.is_number() => float_arith(
                op,
                left.as_f64().unwrap_or(f64::NAN),
                right.as_f64().unwrap_or(f64::NAN),
                span,
            ),
            _ => Err(type_error(
                span,
                "two numbers",
                &format!("{} and {}", left.type_name(), right.type_name()),
            )),
        }
    }

    pub(crate) fn scalar_compare(
        &mut self,
        op: BinOp,
        left: &Value,
        right: &Value,
        span: Span,
    ) -> Result<bool, Diagnostic> {
        let ordering = match (left, right) {
            (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
            (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
            (Value::Int(a), Value::Float(b)) => cmp_int_float(*a, *b),
            (Value::Float(a), Value::Int(b)) => cmp_int_float(*b, *a).map(Ordering::reverse),
            (Value::Str(a), Value::Str(b)) => Some(a.text.cmp(&b.text)),
            _ => {
                return Err(type_error(
                    span,
                    "two numbers or two strings",
                    &format!("{} and {}", left.type_name(), right.type_name()),
                ));
            }
        };
        let Some(ordering) = ordering else {
            // NaN is unordered: every comparison is false.
            return Ok(false);
        };
        Ok(match op {
            BinOp::Lt => ordering == Ordering::Less,
            BinOp::Le => ordering != Ordering::Greater,
            BinOp::Gt => ordering == Ordering::Greater,
            BinOp::Ge => ordering != Ordering::Less,
            _ => false,
        })
    }

    pub fn compare_order(
        &mut self,
        left: &Value,
        right: &Value,
        span: Span,
    ) -> Result<Ordering, Diagnostic> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(a.cmp(b)),
            (Value::Float(a), Value::Float(b)) => a
                .partial_cmp(b)
                .ok_or_else(|| type_error(span, "orderable values", "NaN")),
            (Value::Int(a), Value::Float(b)) => {
                cmp_int_float(*a, *b).ok_or_else(|| type_error(span, "orderable values", "NaN"))
            }
            (Value::Float(a), Value::Int(b)) => cmp_int_float(*b, *a)
                .map(Ordering::reverse)
                .ok_or_else(|| type_error(span, "orderable values", "NaN")),
            (Value::Str(a), Value::Str(b)) => {
                let left = a.text.as_bytes();
                let right = b.text.as_bytes();
                let common = left.len().min(right.len());
                let mut work = 0usize;
                for index in 0..common {
                    work += 1;
                    if work.is_multiple_of(256) {
                        self.checkpoint(span)?;
                    }
                    match left[index].cmp(&right[index]) {
                        Ordering::Equal => {}
                        other => return Ok(other),
                    }
                }
                Ok(left.len().cmp(&right.len()))
            }
            (Value::Bool(a), Value::Bool(b)) => Ok(a.cmp(b)),
            _ => Err(type_error(
                span,
                "values of one orderable type",
                &format!("{} and {}", left.type_name(), right.type_name()),
            )),
        }
    }

    pub(crate) fn reduce(
        &mut self,
        op: ReduceOp,
        value: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let mut iter = self.make_iter(&value)?;
        let mut acc = match op {
            ReduceOp::Sum => Value::Int(0),
            ReduceOp::Product => Value::Int(1),
        };
        loop {
            let item = self
                .next_item(&mut iter)
                .map_err(|diagnostic| diagnostic.localize(span))?;
            let Some(item) = item else {
                break;
            };
            let bin = match op {
                ReduceOp::Sum => BinOp::Add,
                ReduceOp::Product => BinOp::Mul,
            };
            acc = self.binary(bin, acc, item, span)?;
        }
        Ok(acc)
    }

    // -- equality and membership ------------------------------------------

    pub fn values_equal(
        &mut self,
        left: &Value,
        right: &Value,
        span: Span,
    ) -> Result<bool, Diagnostic> {
        self.equal(left, right, span)
    }

    pub(crate) fn equal(
        &mut self,
        left: &Value,
        right: &Value,
        span: Span,
    ) -> Result<bool, Diagnostic> {
        let mut seen = Vec::new();
        self.equal_inner(left, right, span, &mut seen, 0)
    }

    pub(crate) fn equal_inner(
        &mut self,
        left: &Value,
        right: &Value,
        span: Span,
        seen: &mut Vec<(usize, usize)>,
        depth: usize,
    ) -> Result<bool, Diagnostic> {
        if depth > MAX_VALUE_DEPTH {
            return Err(runtime_error(
                codes::DEPTH,
                "value nesting is too deep",
                span,
            ));
        }
        match (left, right) {
            (Value::None, Value::None) => Ok(true),
            (Value::Bool(a), Value::Bool(b)) => Ok(a == b),
            (Value::Int(a), Value::Int(b)) => Ok(a == b),
            (Value::Float(a), Value::Float(b)) => Ok(a == b),
            (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => {
                Ok(cmp_int_float(*a, *b) == Some(Ordering::Equal))
            }
            (Value::Bool(_), Value::Int(_))
            | (Value::Bool(_), Value::Float(_))
            | (Value::Int(_), Value::Bool(_))
            | (Value::Float(_), Value::Bool(_)) => Err(type_error(
                span,
                "values of comparable types",
                "bool and number",
            )),
            (Value::Str(a), Value::Str(b)) => Ok(a.text == b.text),
            (Value::List(a), Value::List(b)) => {
                if Rc::ptr_eq(a, b) {
                    return Ok(true);
                }
                let pair = (Rc::as_ptr(a) as usize, Rc::as_ptr(b) as usize);
                if seen.contains(&pair) {
                    return Ok(true);
                }
                let left_items = list_snapshot(a);
                let right_items = list_snapshot(b);
                if left_items.len() != right_items.len() {
                    return Ok(false);
                }
                seen.push(pair);
                for (x, y) in left_items.iter().zip(right_items.iter()) {
                    self.tick(span)?;
                    if !self.equal_inner(x, y, span, seen, depth + 1)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Value::Dict(a), Value::Dict(b)) => {
                if Rc::ptr_eq(a, b) {
                    return Ok(true);
                }
                let pair = (Rc::as_ptr(a) as usize, Rc::as_ptr(b) as usize);
                if seen.contains(&pair) {
                    return Ok(true);
                }
                let left_entries = a.entries().borrow().clone();
                let right_entries = b.entries().borrow().clone();
                if left_entries.len() != right_entries.len() {
                    return Ok(false);
                }
                seen.push(pair);
                for (key, value) in &left_entries {
                    self.tick(span)?;
                    let mut found = false;
                    for (other_key, other_value) in &right_entries {
                        if key_identical(key, other_key) {
                            if !self.equal_inner(value, other_value, span, seen, depth + 1)? {
                                return Ok(false);
                            }
                            found = true;
                            break;
                        }
                    }
                    if !found {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Value::Range(a), Value::Range(b)) => Ok(a == b),
            (Value::Seq(a), Value::Seq(b)) => {
                if Rc::ptr_eq(a, b) {
                    return Ok(true);
                }
                let mut left_iter = self.make_iter(left)?;
                let mut right_iter = self.make_iter(right)?;
                loop {
                    self.tick(span)?;
                    let x = self.next_item(&mut left_iter)?;
                    let y = self.next_item(&mut right_iter)?;
                    match (x, y) {
                        (None, None) => return Ok(true),
                        (Some(x), Some(y)) => {
                            if !self.equal_inner(&x, &y, span, seen, depth + 1)? {
                                return Ok(false);
                            }
                        }
                        _ => return Ok(false),
                    }
                }
            }
            (Value::Stream(a), Value::Stream(b)) => Ok(Rc::ptr_eq(a, b)),
            (Value::Func(a), Value::Func(b)) => Ok(Rc::ptr_eq(a, b)),
            (Value::Native(a), Value::Native(b)) => Ok(Rc::ptr_eq(a, b)),
            _ => Ok(false),
        }
    }

    pub fn elementwise_eq(
        &mut self,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.vectorize(BinOp::Eq, left, right, span)
    }

    pub fn apply_binop(
        &mut self,
        op: BinOp,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.binary(op, left, right, span)
    }

    pub fn list_append(
        &mut self,
        list: &Value,
        item: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match list {
            Value::List(obj) => {
                guard_mutation(obj.iterating().get() > 0, span)?;
                obj.items().borrow_mut().push(item);
                Ok(list.clone())
            }
            other => Err(type_error(span, "a list", other.type_name())),
        }
    }
}
