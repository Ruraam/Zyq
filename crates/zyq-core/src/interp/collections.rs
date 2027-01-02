//! Membership, indexing, dictionaries and materialisation (split from interp.rs, D6).
use super::*;

impl Engine {
    pub(crate) fn membership(
        &mut self,
        needle: &Value,
        collection: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match collection {
            Value::List(obj) => {
                for item in list_snapshot(obj) {
                    self.tick(span)?;
                    if self.equal(needle, &item, span)? {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            Value::Range(range) => Ok(Value::Bool(match needle {
                Value::Int(i) => range.contains(*i),
                _ => false,
            })),
            Value::Str(text) => match needle {
                Value::Str(needle) => Ok(Value::Bool(text.text.contains(&needle.text))),
                _ => Err(type_error(span, "a string needle", needle.type_name())),
            },
            Value::Dict(obj) => Ok(Value::Bool(self.dict_lookup(obj, needle).is_some())),
            Value::Seq(_) | Value::Stream(_) => {
                let mut iter = self.make_iter(collection)?;
                loop {
                    self.tick(span)?;
                    let item = self
                        .next_item(&mut iter)
                        .map_err(|diagnostic| diagnostic.localize(span))?;
                    let Some(item) = item else {
                        break;
                    };
                    if self.equal(needle, &item, span)? {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            other => Err(type_error(span, "a collection", other.type_name())),
        }
    }

    // -- indexing ----------------------------------------------------------

    pub fn index_value(
        &mut self,
        base: Value,
        index: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match &base {
            Value::List(obj) => match &index {
                Value::Int(i) => {
                    let items = obj.items().borrow();
                    let len = items.len();
                    match resolve_index(*i, len) {
                        Some(index) => Ok(items[index].clone()),
                        None => Err(index_error(span, *i, len as u128)),
                    }
                }
                Value::List(mask_obj) => {
                    let mask = list_snapshot(mask_obj);
                    let items = list_snapshot(obj);
                    if mask.len() != items.len() {
                        return Err(length_error(span, items.len() as u128, mask.len() as u128));
                    }
                    let mut out = Vec::new();
                    for (keep, item) in mask.into_iter().zip(items) {
                        match keep {
                            Value::Bool(true) => out.push(item),
                            Value::Bool(false) => {}
                            other => {
                                return Err(type_error(span, "a bool mask", other.type_name()));
                            }
                        }
                    }
                    Ok(self.alloc_list(out))
                }
                Value::Range(range) => {
                    let items = list_snapshot(obj);
                    let selected = slice_indices(range, items.len(), span)?;
                    let mut out = Vec::with_capacity(selected.len());
                    for i in selected {
                        out.push(items[i].clone());
                    }
                    Ok(self.alloc_list(out))
                }
                other => Err(type_error(
                    span,
                    "an int, range or bool mask",
                    other.type_name(),
                )),
            },
            Value::Dict(obj) => {
                self.validate_key(&index, span)?;
                match self.dict_lookup(obj, &index) {
                    Some(value) => Ok(value),
                    None => Err(Diagnostic::runtime(
                        codes::KEY,
                        format!("key {} not found in dictionary", self.format_value(&index)?),
                        span,
                    )
                    .recoverable()),
                }
            }
            Value::Str(text) => match &index {
                Value::Int(i) => {
                    let len = text.chars;
                    match resolve_index(*i, len) {
                        Some(index) => {
                            let c = text.text.chars().nth(index).unwrap_or_default();
                            self.make_str_checked(c.to_string(), span)
                        }
                        None => Err(index_error(span, *i, len as u128)),
                    }
                }
                Value::Range(range) => {
                    let chars: Vec<char> = text.text.chars().collect();
                    let selected = slice_indices(range, chars.len(), span)?;
                    let mut out = String::new();
                    for i in selected {
                        out.push(chars[i]);
                    }
                    self.make_str_checked(out, span)
                }
                other => Err(type_error(span, "an int or range", other.type_name())),
            },
            Value::Range(range) => match &index {
                Value::Int(i) => {
                    let len = range.len_u128();
                    match resolve_range_index(*i, len) {
                        Some(offset) => range
                            .get_offset(offset)
                            .map(Value::Int)
                            .ok_or_else(|| index_error(span, *i, len)),
                        None => Err(index_error(span, *i, len)),
                    }
                }
                _ => Err(type_error(span, "an int", index.type_name())),
            },
            Value::Seq(_) => match &index {
                Value::Int(i) => {
                    if *i < 0 {
                        // Explicit rule: never silently materialize a lazy seq.
                        return Err(Diagnostic::runtime(
                            codes::INDEX,
                            "negative index on a lazy seq; materialize it with list(s) first",
                            span,
                        )
                        .recoverable());
                    }
                    let mut iter = self.make_iter(&base)?;
                    let mut current = 0i64;
                    while let Some(item) = self.next_item(&mut iter)? {
                        if current == *i {
                            return Ok(item);
                        }
                        current += 1;
                    }
                    Err(index_error(span, *i, current as u128))
                }
                other => Err(type_error(span, "an int", other.type_name())),
            },
            other => Err(type_error(span, "an indexable value", other.type_name())),
        }
    }

    pub(crate) fn assign_index(
        &mut self,
        base: Value,
        index: Value,
        value: Value,
        span: Span,
    ) -> Result<(), Diagnostic> {
        match &base {
            Value::List(obj) => {
                guard_mutation(obj.iterating().get() > 0, span)?;
                match index {
                    Value::Int(i) => {
                        let mut items = obj.items().borrow_mut();
                        let len = items.len();
                        match resolve_index(i, len) {
                            Some(index) => {
                                items[index] = value;
                                Ok(())
                            }
                            None => Err(index_error(span, i, len as u128)),
                        }
                    }
                    other => Err(type_error(span, "an int index", other.type_name())),
                }
            }
            Value::Dict(obj) => {
                guard_mutation(obj.iterating().get() > 0, span)?;
                self.validate_key(&index, span)?;
                let entries = obj.entries().borrow().clone();
                let mut position = None;
                for (i, (key, _)) in entries.iter().enumerate() {
                    if key_identical(&index, key) {
                        position = Some(i);
                        break;
                    }
                }
                match position {
                    Some(i) => {
                        obj.entries().borrow_mut()[i].1 = value;
                    }
                    None => obj.entries().borrow_mut().push((index, value)),
                }
                Ok(())
            }
            other => Err(type_error(span, "a mutable collection", other.type_name())),
        }
    }

    pub fn dict_lookup(&self, dict: &DictObj, key: &Value) -> Option<Value> {
        let entries = dict.entries().borrow();
        entries
            .iter()
            .find(|(candidate, _)| key_identical(key, candidate))
            .map(|(_, value)| value.clone())
    }

    /// Dictionary key identity: type first, then equality inside the type.
    /// Numbers compare exactly across int/float (`1` = `1.0`, `-0.0` = `0.0`),
    /// while `true` and `1` are distinct keys.
    pub fn key_identical(&self, left: &Value, right: &Value) -> bool {
        key_identical(left, right)
    }

    pub(crate) fn validate_key(&self, key: &Value, span: Span) -> Result<(), Diagnostic> {
        match key {
            Value::None | Value::Bool(_) | Value::Int(_) | Value::Str(_) => Ok(()),
            Value::Float(f) => {
                if f.is_nan() {
                    Err(runtime_error(
                        codes::KEY_TYPE,
                        "NaN cannot be a dictionary key",
                        span,
                    ))
                } else {
                    Ok(())
                }
            }
            other => Err(runtime_error(
                codes::KEY_TYPE,
                format!("{} cannot be a dictionary key", other.type_name()),
                span,
            )),
        }
    }

    // -- requirement helpers ----------------------------------------------

    pub(crate) fn require_bool(&self, value: Value, span: Span) -> Result<bool, Diagnostic> {
        match value {
            Value::Bool(b) => Ok(b),
            other => Err(type_error(span, "a bool", other.type_name())),
        }
    }

    pub(crate) fn require_int(&self, value: Value, span: Span) -> Result<i64, Diagnostic> {
        match value {
            Value::Int(i) => Ok(i),
            other => Err(type_error(span, "an int", other.type_name())),
        }
    }

    // -- allocation --------------------------------------------------------

    /// Budgeted copy of a list's elements. Dimensions and memory are
    /// checked before allocation; the copy checkpoints every 256 elements,
    /// and the temporary buffer is not retained afterwards.
    pub fn snapshot_budgeted(
        &mut self,
        obj: &ListObj,
        span: Span,
    ) -> Result<Vec<Value>, Diagnostic> {
        let len = obj.items().borrow().len();
        self.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
        let mut out: Vec<Value> = Vec::new();
        out.try_reserve_exact(len).map_err(|_| {
            runtime_error(codes::MEMORY, "cannot allocate a collection snapshot", span)
        })?;
        let mut index = 0usize;
        loop {
            let item = {
                let items = obj.items().borrow();
                items.get(index).cloned()
            };
            let Some(item) = item else {
                break;
            };
            out.push(item);
            index += 1;
            if index.is_multiple_of(256) {
                self.checkpoint(span)?;
                self.check_memory_hint(out.capacity() * std::mem::size_of::<Value>(), span)?;
            }
        }
        Ok(out)
    }

    /// Stable `sort_by`: the key function is called exactly once per
    /// element and the input is never mutated.
    pub fn sort_by_value(
        &mut self,
        iterable: &Value,
        key: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let mut iter = self.make_iter(iterable)?;
        let mut pairs: Vec<(Value, Value)> = Vec::new();
        while let Some(item) = self.next_item(&mut iter)? {
            let key = self.call_value(key, vec![item.clone()], span)?;
            pairs.push((key, item));
            if pairs.len().is_multiple_of(256) {
                self.check_memory_hint(
                    pairs.capacity() * std::mem::size_of::<(Value, Value)>(),
                    span,
                )?;
            }
        }
        self.merge_sort(&mut pairs, span)?;
        let values: Vec<Value> = pairs.into_iter().map(|(_, value)| value).collect();
        Ok(self.make_list(values))
    }

    /// Stable merge sort that aborts on the first comparison or budget error.
    /// No comparison is performed after an error and no partial result is
    /// exposed.
    pub(crate) fn merge_sort(
        &mut self,
        items: &mut Vec<(Value, Value)>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let len = items.len();
        if len <= 1 {
            return Ok(());
        }
        self.check_memory_hint(len * std::mem::size_of::<(Value, Value)>() * 2, span)?;
        let mut buffer: Vec<(Value, Value)> = Vec::new();
        buffer.try_reserve_exact(len).map_err(|_| {
            runtime_error(
                codes::MEMORY,
                "cannot allocate the stable sort buffer",
                span,
            )
        })?;
        buffer.resize(len, (Value::None, Value::None));
        let mut width = 1usize;
        while width < len {
            let mut start = 0usize;
            while start < len {
                let mid = (start + width).min(len);
                let end = (start + 2 * width).min(len);
                let (mut i, mut j, mut k) = (start, mid, start);
                while i < mid && j < end {
                    self.checkpoint(span)?;
                    let ordering = self.compare_order(&items[i].0, &items[j].0, span)?;
                    if ordering == Ordering::Greater {
                        buffer[k] = items[j].clone();
                        j += 1;
                    } else {
                        buffer[k] = items[i].clone();
                        i += 1;
                    }
                    k += 1;
                }
                let mut copied = 0usize;
                while i < mid {
                    buffer[k] = items[i].clone();
                    i += 1;
                    k += 1;
                    copied += 1;
                    if copied.is_multiple_of(256) {
                        self.checkpoint(span)?;
                    }
                }
                while j < end {
                    buffer[k] = items[j].clone();
                    j += 1;
                    k += 1;
                    copied += 1;
                    if copied.is_multiple_of(256) {
                        self.checkpoint(span)?;
                    }
                }
                start = end;
            }
            std::mem::swap(items, &mut buffer);
            width *= 2;
        }
        Ok(())
    }

    /// `flatten`: one level of immediate sub-lists.
    pub fn flatten_value(&mut self, value: &Value, span: Span) -> Result<Value, Diagnostic> {
        match value {
            Value::List(obj) => {
                let items = self.snapshot_budgeted(obj, span)?;
                let mut out = Vec::new();
                for item in items {
                    match item {
                        Value::List(inner) => {
                            // Copy element by element: a whole sub-list copy
                            // must not escape the cooperative budget.
                            for value in self.snapshot_budgeted(&inner, span)? {
                                out.push(value);
                                if out.len() % 256 == 0 {
                                    self.checkpoint(span)?;
                                    self.check_memory_hint(
                                        out.capacity() * std::mem::size_of::<Value>(),
                                        span,
                                    )?;
                                }
                            }
                        }
                        other => {
                            out.push(other);
                            if out.len() % 256 == 0 {
                                self.checkpoint(span)?;
                                self.check_memory_hint(
                                    out.capacity() * std::mem::size_of::<Value>(),
                                    span,
                                )?;
                            }
                        }
                    }
                }
                Ok(self.make_list(out))
            }
            Value::Range(_) | Value::Seq(_) => Ok(self.alloc_seq(
                SeqKind::Flatten {
                    source: value.clone(),
                },
                span,
            )),
            Value::Stream(_) => Ok(self.alloc_stream(
                StreamKind::Flatten {
                    source: value.clone(),
                    pending: Vec::new(),
                    index: 0,
                },
                span,
            )),
            other => Err(type_error(
                span,
                "a list, range, seq or stream",
                other.type_name(),
            )),
        }
    }

    pub fn zip_values(
        &mut self,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        if !left.is_iterable() || !right.is_iterable() {
            return Err(type_error(span, "two iterables", "non-iterable operand"));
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
                    out.push(self.alloc_list(vec![a, b]));
                    if out.len() % 256 == 0 {
                        self.checkpoint(span)?;
                        self.check_memory_hint(
                            out.capacity() * std::mem::size_of::<Value>(),
                            span,
                        )?;
                    }
                }
                Ok(self.make_list(out))
            }
            _ if matches!(left, Value::Stream(_)) || matches!(right, Value::Stream(_)) => {
                let left = self.wrap_as_stream(left, span)?;
                let right = self.wrap_as_stream(right, span)?;
                Ok(self.alloc_stream(StreamKind::Zip { left, right }, span))
            }
            _ => Ok(self.alloc_seq(SeqKind::Zip { left, right }, span)),
        }
    }

    /// Wraps any iterable as a one-shot lazy stream (used by zip when one
    /// operand is a stream).
    pub(crate) fn wrap_as_stream(&mut self, value: Value, span: Span) -> Result<Value, Diagnostic> {
        match value {
            Value::Stream(_) => Ok(value),
            other => {
                let iter = self.make_iter(&other)?;
                Ok(self.alloc_stream(StreamKind::Iter { iter: Some(iter) }, span))
            }
        }
    }

    pub fn enumerate_value(&mut self, value: &Value, span: Span) -> Result<Value, Diagnostic> {
        match value {
            Value::List(obj) => {
                let items = self.snapshot_budgeted(obj, span)?;
                let mut out = Vec::with_capacity(items.len());
                for (index, item) in items.into_iter().enumerate() {
                    let index = i64::try_from(index).map_err(|_| {
                        runtime_error(codes::OVERFLOW, "enumerate index overflow", span)
                    })?;
                    out.push(self.alloc_list(vec![Value::Int(index), item]));
                    if out.len() % 256 == 0 {
                        self.checkpoint(span)?;
                        self.check_memory_hint(
                            out.capacity() * std::mem::size_of::<Value>(),
                            span,
                        )?;
                    }
                }
                Ok(self.make_list(out))
            }
            Value::Range(_) | Value::Seq(_) => Ok(self.alloc_seq(
                SeqKind::Enumerate {
                    source: value.clone(),
                },
                span,
            )),
            Value::Stream(_) => Ok(self.alloc_stream(
                StreamKind::Enumerate {
                    source: value.clone(),
                    index: 0,
                },
                span,
            )),
            other => Err(type_error(span, "an iterable value", other.type_name())),
        }
    }

    pub fn find_first_value(
        &mut self,
        iterable: &Value,
        predicate: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let mut iter = self.make_iter(iterable)?;
        while let Some(item) = self.next_item(&mut iter)? {
            match self.call_value(predicate, vec![item.clone()], span)? {
                Value::Bool(true) => return Ok(item),
                Value::Bool(false) => {}
                other => return Err(type_error(span, "a bool predicate", other.type_name())),
            }
        }
        Ok(Value::None)
    }
}
