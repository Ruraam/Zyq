//! Iteration and lazy stream pulling (split from interp.rs, D6).
use super::*;

impl Engine {
    pub fn iterate(&mut self, value: &Value) -> Result<Iter, Diagnostic> {
        self.make_iter(value)
    }

    pub(crate) fn make_iter(&mut self, value: &Value) -> Result<Iter, Diagnostic> {
        let inner = match value {
            Value::List(obj) => {
                obj.iterating().set(obj.iterating().get() + 1);
                IterInner::List {
                    obj: obj.clone(),
                    index: 0,
                }
            }
            Value::Dict(obj) => {
                obj.iterating().set(obj.iterating().get() + 1);
                IterInner::Dict {
                    obj: obj.clone(),
                    index: 0,
                }
            }
            Value::Range(range) => IterInner::Range {
                current: range.start(),
                remaining: range.len_u128(),
                step: range.step(),
                ascending: range.ascending(),
            },
            Value::Str(text) => IterInner::Str {
                text: text.clone(),
                offset: 0,
            },
            Value::Seq(seq) => IterInner::Seq {
                seq: seq.clone(),
                state: None,
            },
            Value::Stream(core) => IterInner::Stream { core: core.clone() },
            other => {
                return Err(type_error(
                    Span::default(),
                    "an iterable value",
                    other.type_name(),
                ));
            }
        };
        Ok(Iter { inner })
    }

    pub fn next_item(&mut self, iter: &mut Iter) -> Result<Option<Value>, Diagnostic> {
        self.tick(Span::default())?;
        match &mut iter.inner {
            IterInner::Range {
                current,
                remaining,
                step,
                ascending,
            } => {
                if *remaining == 0 {
                    return Ok(None);
                }
                let value = *current;
                *remaining -= 1;
                if *remaining > 0 {
                    let delta = *step as i128;
                    let next = if *ascending {
                        *current as i128 + delta
                    } else {
                        *current as i128 - delta
                    };
                    *current = i64::try_from(next).map_err(|_| {
                        runtime_error(
                            codes::RANGE,
                            "range element is not representable",
                            Span::default(),
                        )
                    })?;
                }
                Ok(Some(Value::Int(value)))
            }
            IterInner::List { obj, index } => {
                let item = obj.items().borrow().get(*index).cloned();
                match item {
                    Some(item) => {
                        *index += 1;
                        Ok(Some(item))
                    }
                    None => Ok(None),
                }
            }
            IterInner::Dict { obj, index } => {
                let item = obj
                    .entries()
                    .borrow()
                    .get(*index)
                    .map(|(key, _)| key.clone());
                match item {
                    Some(item) => {
                        *index += 1;
                        Ok(Some(item))
                    }
                    None => Ok(None),
                }
            }
            IterInner::Str { text, offset } => {
                let rest = &text.text[*offset..];
                match rest.chars().next() {
                    Some(c) => {
                        *offset += c.len_utf8();
                        let v = self.make_str_checked(c.to_string(), Span::default())?;
                        Ok(Some(v))
                    }
                    None => Ok(None),
                }
            }
            IterInner::Stream { core } => self.stream_next(core),
            IterInner::Seq { .. } => {
                let span = match &iter.inner {
                    IterInner::Seq { seq, .. } => seq.span,
                    _ => Span::default(),
                };
                self.seq_state_init(iter)?;
                let state = match &mut iter.inner {
                    IterInner::Seq { state, .. } => state,
                    _ => return Ok(None),
                };
                let Some(state) = state else {
                    return Ok(None);
                };
                match &mut **state {
                    SeqState::Map { inner, func } => match self.next_item(inner)? {
                        Some(item) => self.call_value(func, vec![item], span).map(Some),
                        None => Ok(None),
                    },
                    SeqState::Filter { inner, func } => loop {
                        let Some(item) = self.next_item(inner)? else {
                            return Ok(None);
                        };
                        let keep = self.call_value(func, vec![item.clone()], span)?;
                        let keep = self.require_bool(keep, span)?;
                        if keep {
                            return Ok(Some(item));
                        }
                    },
                    SeqState::Map1 { inner, op } => match self.next_item(inner)? {
                        Some(item) => self.scalar_unary(*op, &item, span).map(Some),
                        None => Ok(None),
                    },
                    SeqState::Map2 {
                        left,
                        right,
                        left_scalar,
                        right_scalar,
                        op,
                        done,
                    } => {
                        if *done {
                            return Ok(None);
                        }
                        let both_collections = left.is_some() && right.is_some();
                        let l = match left_scalar {
                            Some(scalar) => Some(scalar.clone()),
                            None => match left {
                                Some(inner) => self.next_item(inner)?,
                                None => None,
                            },
                        };
                        let r = match right_scalar {
                            Some(scalar) => Some(scalar.clone()),
                            None => match right {
                                Some(inner) => self.next_item(inner)?,
                                None => None,
                            },
                        };
                        match (l, r) {
                            (Some(l), Some(r)) => self.binary(*op, l, r, span).map(Some),
                            (None, None) => {
                                *done = true;
                                Ok(None)
                            }
                            _ => {
                                if both_collections {
                                    Err(runtime_error(
                                        codes::LENGTH,
                                        "length mismatch between vector operands",
                                        span,
                                    ))
                                } else {
                                    *done = true;
                                    Ok(None)
                                }
                            }
                        }
                    }
                    SeqState::Take { inner, remaining } => {
                        if *remaining <= 0 {
                            return Ok(None);
                        }
                        match self.next_item(inner)? {
                            Some(item) => {
                                *remaining -= 1;
                                Ok(Some(item))
                            }
                            None => {
                                *remaining = 0;
                                Ok(None)
                            }
                        }
                    }
                    SeqState::Drop {
                        inner,
                        remaining,
                        dropped,
                    } => {
                        if !*dropped {
                            for _ in 0..(*remaining).max(0) {
                                if self.next_item(inner)?.is_none() {
                                    *dropped = true;
                                    return Ok(None);
                                }
                            }
                            *dropped = true;
                        }
                        self.next_item(inner)
                    }
                    SeqState::Flatten {
                        inner,
                        pending,
                        index,
                    } => loop {
                        if *index < pending.len() {
                            let value = pending[*index].clone();
                            *index += 1;
                            return Ok(Some(value));
                        }
                        match self.next_item(inner)? {
                            Some(Value::List(obj)) => {
                                let items = self.snapshot_budgeted(&obj, span)?;
                                *pending = items;
                                *index = 0;
                            }
                            Some(other) => return Ok(Some(other)),
                            None => return Ok(None),
                        }
                    },
                    SeqState::Zip { left, right } => {
                        let l = self.next_item(left)?;
                        let r = self.next_item(right)?;
                        match (l, r) {
                            (Some(l), Some(r)) => Ok(Some(self.alloc_list(vec![l, r]))),
                            (None, None) => Ok(None),
                            _ => Err(runtime_error(
                                codes::LENGTH,
                                "length mismatch between zip operands",
                                span,
                            )),
                        }
                    }
                    SeqState::Enumerate { inner, index } => match self.next_item(inner)? {
                        Some(item) => {
                            let current = *index;
                            *index += 1;
                            if current > i64::MAX as i128 {
                                Err(runtime_error(
                                    codes::OVERFLOW,
                                    "enumerate index overflow",
                                    span,
                                ))
                            } else {
                                Ok(Some(
                                    self.alloc_list(vec![Value::Int(current as i64), item]),
                                ))
                            }
                        }
                        None => Ok(None),
                    },
                }
            }
        }
    }

    pub(crate) fn stream_next(
        &mut self,
        core: &Rc<StreamCore>,
    ) -> Result<Option<Value>, Diagnostic> {
        if core.failed().get() {
            return Err(stream_closed_error(core.span()));
        }
        self.tick(core.span())?;
        match self.stream_next_inner(core) {
            Ok(Some(value)) => Ok(Some(value)),
            Ok(None) => {
                // Exhausted: release the source chain.
                if let Ok(mut kind) = core.kind().try_borrow_mut() {
                    *kind = StreamKind::Closed;
                }
                Ok(None)
            }
            Err(diagnostic) => {
                // Any error poisons the derived stream and releases its
                // resources; later pulls are E_STREAM_CLOSED. Never
                // overwrite an existing span.
                core.failed().set(true);
                if let Ok(mut kind) = core.kind().try_borrow_mut() {
                    *kind = StreamKind::Closed;
                }
                Err(diagnostic.localize(core.span()))
            }
        }
    }

    pub(crate) fn stream_next_inner(
        &mut self,
        core: &Rc<StreamCore>,
    ) -> Result<Option<Value>, Diagnostic> {
        match stream_plan(core) {
            PullPlan::Done => Ok(None),
            PullPlan::Host => self.stream_next_host(core),
            PullPlan::Map { source, func } => match self.next_stream_value(&source)? {
                Some(value) => self.call_value(&func, vec![value], core.span()).map(Some),
                None => Ok(None),
            },
            PullPlan::Filter { source, func } => loop {
                let Some(value) = self.next_stream_value(&source)? else {
                    return Ok(None);
                };
                match self.call_value(&func, vec![value.clone()], core.span())? {
                    Value::Bool(true) => return Ok(Some(value)),
                    Value::Bool(false) => {}
                    other => {
                        return Err(type_error(core.span(), "a bool", other.type_name()));
                    }
                }
            },
            PullPlan::Pull { source } => self.next_stream_value(&source),
            PullPlan::Drop { source, skip } => {
                for _ in 0..skip.max(0) {
                    if self.next_stream_value(&source)?.is_none() {
                        return Ok(None);
                    }
                }
                self.next_stream_value(&source)
            }
            PullPlan::Value(value) => Ok(Some(value)),
            PullPlan::Flatten { source: _ } => loop {
                match stream_plan(core) {
                    PullPlan::Value(value) => return Ok(Some(value)),
                    PullPlan::Flatten { source } => match self.next_stream_value(&source)? {
                        Some(Value::List(obj)) => {
                            let items = self.snapshot_budgeted(&obj, core.span())?;
                            if let Ok(mut kind) = core.kind().try_borrow_mut() {
                                if let StreamKind::Flatten { pending, index, .. } = &mut *kind {
                                    *pending = items;
                                    *index = 0;
                                }
                            }
                        }
                        Some(other) => return Ok(Some(other)),
                        None => return Ok(None),
                    },
                    _ => {
                        return Err(runtime_error(
                            codes::INTERNAL,
                            "inconsistent flatten plan",
                            core.span(),
                        ));
                    }
                }
            },
            PullPlan::Zip { left, right } => {
                let l = self.next_stream_value(&left)?;
                let r = self.next_stream_value(&right)?;
                match (l, r) {
                    (Some(l), Some(r)) => Ok(Some(self.alloc_list(vec![l, r]))),
                    (None, None) => Ok(None),
                    _ => Err(runtime_error(
                        codes::LENGTH,
                        "length mismatch between zip operands",
                        core.span(),
                    )),
                }
            }
            PullPlan::Enumerate { source, index } => match self.next_stream_value(&source)? {
                Some(item) => {
                    if index > i64::MAX as i128 {
                        Err(runtime_error(
                            codes::OVERFLOW,
                            "enumerate index overflow",
                            core.span(),
                        ))
                    } else {
                        Ok(Some(self.alloc_list(vec![Value::Int(index as i64), item])))
                    }
                }
                None => Ok(None),
            },
            PullPlan::Iter => {
                if core.pulling().replace(true) {
                    return Err(runtime_error(
                        codes::REENTRANT,
                        "stream is already being pulled",
                        core.span(),
                    ));
                }
                let mut taken = {
                    let mut kind = core.kind().borrow_mut();
                    match &mut *kind {
                        StreamKind::Iter { iter } => iter.take(),
                        _ => None,
                    }
                };
                let result = match taken.as_mut() {
                    Some(iter) => self.next_item(iter),
                    None => Ok(None),
                };
                if let Ok(Some(_)) = &result {
                    if let Ok(mut kind) = core.kind().try_borrow_mut() {
                        if let StreamKind::Iter { iter } = &mut *kind {
                            *iter = taken;
                        }
                    }
                }
                core.pulling().set(false);
                result
            }
        }
    }

    pub(crate) fn next_stream_value(&mut self, value: &Value) -> Result<Option<Value>, Diagnostic> {
        match value {
            Value::Stream(core) => self.stream_next(core),
            other => Err(type_error(
                Span::default(),
                "a stream in a stream chain",
                other.type_name(),
            )),
        }
    }

    pub(crate) fn stream_next_host(
        &mut self,
        core: &Rc<StreamCore>,
    ) -> Result<Option<Value>, Diagnostic> {
        if core.pulling().replace(true) {
            return Err(runtime_error(
                codes::REENTRANT,
                "stream is already being pulled",
                core.span(),
            ));
        }
        let kind = core.kind().replace(StreamKind::Closed);
        let result = match kind {
            StreamKind::Host(mut source) => match source.next_line() {
                Ok(Some(line)) => {
                    core.kind().replace(StreamKind::Host(source));
                    let v = self.make_str_checked(line, core.span())?;
                    Ok(Some(v))
                }
                Ok(None) => Ok(None),
                Err(diagnostic) => {
                    core.failed().set(true);
                    Err(diagnostic.localize(core.span()))
                }
            },
            other => {
                core.kind().replace(other);
                Err(runtime_error(
                    codes::INTERNAL,
                    "stream chain is inconsistent",
                    core.span(),
                ))
            }
        };
        core.pulling().set(false);
        result
    }

    pub(crate) fn seq_state_init(&mut self, iter: &mut Iter) -> Result<(), Diagnostic> {
        let kind = match &iter.inner {
            IterInner::Seq { seq, .. } => seq.kind.borrow().clone(),
            _ => return Ok(()),
        };
        if matches!(&iter.inner, IterInner::Seq { state: Some(_), .. }) {
            return Ok(());
        }
        let state = match kind {
            SeqKind::Empty => return Ok(()),
            SeqKind::Map { source, func } => SeqState::Map {
                inner: self.make_iter(&source)?,
                func,
            },
            SeqKind::Filter { source, func } => SeqState::Filter {
                inner: self.make_iter(&source)?,
                func,
            },
            SeqKind::Map1 { source, op } => SeqState::Map1 {
                inner: self.make_iter(&source)?,
                op,
            },
            SeqKind::Map2 { left, right, op } => {
                let left_iter = if left.is_iterable() {
                    Some(self.make_iter(&left)?)
                } else {
                    None
                };
                let right_iter = if right.is_iterable() {
                    Some(self.make_iter(&right)?)
                } else {
                    None
                };
                SeqState::Map2 {
                    left: left_iter,
                    right: right_iter,
                    left_scalar: if left.is_iterable() { None } else { Some(left) },
                    right_scalar: if right.is_iterable() {
                        None
                    } else {
                        Some(right)
                    },
                    op,
                    done: false,
                }
            }
            SeqKind::Take { source, count } => SeqState::Take {
                inner: self.make_iter(&source)?,
                remaining: count,
            },
            SeqKind::Drop { source, count } => SeqState::Drop {
                inner: self.make_iter(&source)?,
                remaining: count,
                dropped: false,
            },
            SeqKind::Flatten { source } => SeqState::Flatten {
                inner: self.make_iter(&source)?,
                pending: Vec::new(),
                index: 0,
            },
            SeqKind::Zip { left, right } => SeqState::Zip {
                left: self.make_iter(&left)?,
                right: self.make_iter(&right)?,
            },
            SeqKind::Enumerate { source } => SeqState::Enumerate {
                inner: self.make_iter(&source)?,
                index: 0,
            },
        };
        if let IterInner::Seq { state: slot, .. } = &mut iter.inner {
            *slot = Some(Box::new(state));
        }
        Ok(())
    }

    // -- formatting --------------------------------------------------------
}
