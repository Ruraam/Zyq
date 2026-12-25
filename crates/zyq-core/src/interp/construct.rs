//! Allocation/construction of lists, dicts, seqs and streams (split from interp.rs, D6).
use super::*;

impl Engine {
    pub fn alloc_list(&mut self, items: Vec<Value>) -> Value {
        let obj = Rc::new(ListObj {
            items: RefCell::new(items),
            iterating: std::cell::Cell::new(0),
        });
        self.arena.register(&obj);
        Value::List(obj)
    }

    pub fn make_list(&mut self, items: Vec<Value>) -> Value {
        self.alloc_list(items)
    }

    pub fn make_str(&mut self, text: impl Into<String>) -> Value {
        let text = text.into();
        let s = Rc::new(StrVal::new(text));
        self.arena.register(&s);
        Value::Str(s)
    }

    pub fn make_str_checked(
        &mut self,
        text: impl Into<String>,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let text = text.into();
        self.check_memory_hint(text.len(), span)?;
        let s = Rc::new(StrVal::new(text));
        self.arena.register(&s);
        self.check_memory(span)?;
        Ok(Value::Str(s))
    }

    pub fn make_dict(&mut self, entries: Vec<(Value, Value)>) -> Result<Value, Diagnostic> {
        self.make_dict_at(entries, Span::default())
    }

    pub fn make_dict_at(
        &mut self,
        entries: Vec<(Value, Value)>,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let obj = Rc::new(DictObj::default());
        self.arena.register(&obj);
        for (key, value) in entries {
            self.validate_key(&key, span)?;
            let position = {
                let entries_ref = obj.entries.borrow();
                entries_ref
                    .iter()
                    .position(|(candidate, _)| key_identical(&key, candidate))
            };
            match position {
                Some(i) => {
                    obj.entries.borrow_mut()[i].1 = value;
                }
                None => obj.entries.borrow_mut().push((key, value)),
            }
        }
        Ok(Value::Dict(obj))
    }

    /// Registers a dictionary whose keys the caller already guaranteed to
    /// be distinct and valid (used by JSON parsing after its temporary
    /// duplicate-key index, so parsing stays O(n) average).
    pub fn make_dict_distinct(&mut self, entries: Vec<(Value, Value)>) -> Value {
        let obj = Rc::new(DictObj::default());
        self.arena.register(&obj);
        *obj.entries.borrow_mut() = entries;
        Value::Dict(obj)
    }

    pub fn alloc_seq(&mut self, kind: SeqKind, span: Span) -> Value {
        let seq = Rc::new(SeqVal {
            kind: RefCell::new(kind),
            span,
        });
        self.arena.register(&seq);
        Value::Seq(seq)
    }

    pub fn make_seq(&mut self, kind: SeqKind, span: Span) -> Value {
        self.alloc_seq(kind, span)
    }

    pub fn alloc_stream(&mut self, kind: StreamKind, span: Span) -> Value {
        let core = StreamCore::new(kind, span);
        self.arena.register(&core);
        Value::Stream(core)
    }

    pub fn make_line_stream(&mut self, source: Box<dyn LineSource>, span: Span) -> Value {
        self.alloc_stream(StreamKind::Host(source), span)
    }

    pub fn stream_map(&mut self, source: Value, func: Value, filter: bool, span: Span) -> Value {
        let kind = if filter {
            StreamKind::Filter { source, func }
        } else {
            StreamKind::Map { source, func }
        };
        self.alloc_stream(kind, span)
    }

    pub fn stream_take(&mut self, source: Value, count: i64, span: Span) -> Value {
        self.alloc_stream(
            StreamKind::Take {
                source,
                remaining: count,
            },
            span,
        )
    }

    pub fn stream_drop(&mut self, source: Value, count: i64, span: Span) -> Value {
        self.alloc_stream(
            StreamKind::Drop {
                source,
                remaining: count,
                dropped: false,
            },
            span,
        )
    }

    pub(crate) fn alloc_closure(&mut self, closure: Closure) -> Value {
        let rc = Rc::new(closure);
        self.arena.register(&rc);
        Value::Func(rc)
    }

    // -- iteration ---------------------------------------------------------
}
