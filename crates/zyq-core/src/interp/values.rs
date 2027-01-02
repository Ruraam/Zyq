//! Value formatting and host conversion (split from interp.rs, D6).
use super::*;

impl Engine {
    pub fn format_value(&mut self, value: &Value) -> Result<String, Diagnostic> {
        let mut seen = Vec::new();
        self.format_inner(value, &mut seen, false, 0)
    }

    /// Converts a runtime value into an owned host-facing copy. Lazy and
    /// callable values are opaque; cyclic collections become `Cycle`.
    pub fn to_host_value(&mut self, value: &Value) -> Result<HostValue, Diagnostic> {
        let mut seen = Vec::new();
        self.host_value_inner(value, &mut seen)
    }

    // Clippy 1.85 false positive: `seen` is read, pushed and popped here,
    // not only forwarded to the recursive call.
    #[allow(clippy::only_used_in_recursion)]
    pub(crate) fn host_value_inner(
        &mut self,
        value: &Value,
        seen: &mut Vec<usize>,
    ) -> Result<HostValue, Diagnostic> {
        if seen.len() > MAX_VALUE_DEPTH {
            return Err(runtime_error(
                codes::DEPTH,
                "value nesting is too deep",
                Span::default(),
            ));
        }
        Ok(match value {
            Value::None => HostValue::None,
            Value::Bool(b) => HostValue::Bool(*b),
            Value::Int(i) => HostValue::Int(*i),
            Value::Float(f) => HostValue::Float(*f),
            Value::Str(text) => HostValue::Str(text.text.clone()),
            Value::List(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if seen.contains(&id) {
                    HostValue::Cycle
                } else {
                    seen.push(id);
                    let items = list_snapshot(obj);
                    let mut out = Vec::with_capacity(items.len());
                    for item in &items {
                        out.push(self.host_value_inner(item, seen)?);
                    }
                    seen.pop();
                    HostValue::List(out)
                }
            }
            Value::Dict(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if seen.contains(&id) {
                    HostValue::Cycle
                } else {
                    seen.push(id);
                    let entries = obj.entries().borrow().clone();
                    let mut out = Vec::with_capacity(entries.len());
                    for (key, item) in &entries {
                        out.push((
                            self.host_value_inner(key, seen)?,
                            self.host_value_inner(item, seen)?,
                        ));
                    }
                    seen.pop();
                    HostValue::Dict(out)
                }
            }
            Value::Range(range) => HostValue::Range {
                start: range.start(),
                end: range.end(),
                step: range.step(),
                ascending: range.ascending(),
            },
            Value::Seq(_) | Value::Stream(_) | Value::Func(_) | Value::Native(_) => {
                HostValue::Opaque(value.type_name())
            }
        })
    }

    pub(crate) fn format_inner(
        &mut self,
        value: &Value,
        seen: &mut Vec<usize>,
        nested: bool,
        depth: usize,
    ) -> Result<String, Diagnostic> {
        let mut estimated = 0usize;
        self.format_inner_budgeted(value, seen, nested, depth, &mut estimated)
    }

    fn format_inner_budgeted(
        &mut self,
        value: &Value,
        seen: &mut Vec<usize>,
        nested: bool,
        depth: usize,
        estimated: &mut usize,
    ) -> Result<String, Diagnostic> {
        if depth > MAX_VALUE_DEPTH {
            return Err(runtime_error(
                codes::DEPTH,
                "value nesting is too deep",
                Span::default(),
            ));
        }
        self.checkpoint(Span::default())?;
        let out = match value {
            Value::None => "none".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => format_float(*f),
            Value::Str(text) => {
                let extra = text.text.len().saturating_add(2);
                *estimated = estimated.saturating_add(extra);
                self.check_memory_hint(*estimated, Span::default())?;
                if nested {
                    quote_string(&text.text)
                } else {
                    text.text.clone()
                }
            }
            Value::List(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if seen.contains(&id) {
                    "[...]".to_string()
                } else {
                    seen.push(id);
                    let items = list_snapshot(obj);
                    let mut out = String::from("[");
                    *estimated = estimated.saturating_add(1);
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                            *estimated = estimated.saturating_add(2);
                        }
                        if i % 64 == 0 {
                            self.checkpoint(Span::default())?;
                            *estimated = estimated.saturating_add(out.len());
                            self.check_memory_hint(*estimated, Span::default())?;
                        }
                        let part =
                            self.format_inner_budgeted(item, seen, true, depth + 1, estimated)?;
                        out.push_str(&part);
                    }
                    seen.pop();
                    out.push(']');
                    *estimated = estimated.saturating_add(1);
                    out
                }
            }
            Value::Dict(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if seen.contains(&id) {
                    "{...}".to_string()
                } else {
                    seen.push(id);
                    let entries = obj.entries().borrow().clone();
                    let mut out = String::from("{");
                    *estimated = estimated.saturating_add(1);
                    for (i, (key, item)) in entries.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                            *estimated = estimated.saturating_add(2);
                        }
                        if i % 64 == 0 {
                            self.checkpoint(Span::default())?;
                            *estimated = estimated.saturating_add(out.len());
                            self.check_memory_hint(*estimated, Span::default())?;
                        }
                        let k =
                            self.format_inner_budgeted(key, seen, true, depth + 1, estimated)?;
                        let v =
                            self.format_inner_budgeted(item, seen, true, depth + 1, estimated)?;
                        out.push_str(&k);
                        *estimated = estimated.saturating_add(k.len());
                        out.push_str(": ");
                        *estimated = estimated.saturating_add(2);
                        out.push_str(&v);
                        *estimated = estimated.saturating_add(v.len());
                    }
                    seen.pop();
                    out.push('}');
                    *estimated = estimated.saturating_add(1);
                    out
                }
            }
            Value::Range(range) => range.display(),
            Value::Stream(_) => "<stream>".to_string(),
            Value::Seq(seq) => {
                let id = Rc::as_ptr(seq) as usize;
                if seen.contains(&id) {
                    "[...]".to_string()
                } else {
                    seen.push(id);
                    let mut iter = self.make_iter(value)?;
                    let mut out = String::from("[");
                    *estimated = estimated.saturating_add(1);
                    let mut i = 0usize;
                    while let Some(item) = self.next_item(&mut iter)? {
                        if i > 0 {
                            out.push_str(", ");
                            *estimated = estimated.saturating_add(2);
                        }
                        if i.is_multiple_of(64) {
                            self.checkpoint(Span::default())?;
                            *estimated = estimated.saturating_add(out.len());
                            self.check_memory_hint(*estimated, Span::default())?;
                        }
                        let part =
                            self.format_inner_budgeted(&item, seen, true, depth + 1, estimated)?;
                        out.push_str(&part);
                        i += 1;
                    }
                    seen.pop();
                    out.push(']');
                    *estimated = estimated.saturating_add(1);
                    out
                }
            }
            Value::Func(_) | Value::Native(_) => "<func>".to_string(),
        };
        *estimated = estimated.saturating_add(out.len());
        self.check_memory_hint(*estimated, Span::default())?;
        Ok(out)
    }

    pub(crate) fn error_value(&mut self, diagnostic: &Diagnostic) -> Value {
        let entries = vec![
            (Value::str("code"), Value::str(diagnostic.code.to_string())),
            (
                Value::str("message"),
                Value::str(diagnostic.message.clone()),
            ),
        ];
        self.make_dict(entries).unwrap_or(Value::None)
    }
}
