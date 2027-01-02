//! Runtime values and their heap objects.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::arena::Clearable;
use crate::ast::{BinOp, FuncBody, UnaryOp};
use crate::host::LineSource;
use crate::interp::{Engine, Iter};
use crate::span::Span;

/// Interned-ish string with a cached code-point length (`len(str)` is O(1)).
#[derive(Debug)]
pub struct StrVal {
    pub text: String,
    pub chars: usize,
}

impl StrVal {
    pub fn new(text: String) -> Self {
        let chars = text.chars().count();
        Self { text, chars }
    }
}

impl Clearable for StrVal {
    fn clear_contents(&self) {
        // String contents are immutable; dropping references releases them.
    }

    fn heap_size(&self) -> usize {
        std::mem::size_of::<StrVal>() + self.text.capacity()
    }
}

#[derive(Debug, Default)]
pub struct ListObj {
    items: RefCell<Vec<Value>>,
    /// Number of active iterations over this list (mutation guard).
    iterating: Cell<usize>,
}

impl ListObj {
    pub fn new(items: Vec<Value>) -> Self {
        Self {
            items: RefCell::new(items),
            iterating: Cell::new(0),
        }
    }
    pub fn items(&self) -> &RefCell<Vec<Value>> {
        &self.items
    }
    pub fn iterating(&self) -> &Cell<usize> {
        &self.iterating
    }
    pub fn len(&self) -> usize {
        self.items().borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn snapshot(&self) -> Vec<Value> {
        self.items().borrow().clone()
    }
}

#[derive(Debug, Default)]
pub struct DictObj {
    entries: RefCell<Vec<(Value, Value)>>,
    iterating: Cell<usize>,
}

impl DictObj {
    pub fn new(entries: Vec<(Value, Value)>) -> Self {
        Self {
            entries: RefCell::new(entries),
            iterating: Cell::new(0),
        }
    }
    pub fn entries(&self) -> &RefCell<Vec<(Value, Value)>> {
        &self.entries
    }
    pub fn iterating(&self) -> &Cell<usize> {
        &self.iterating
    }
    pub fn len(&self) -> usize {
        self.entries().borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn snapshot(&self) -> Vec<(Value, Value)> {
        self.entries().borrow().clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeVal {
    start: i64,
    end: i64,
    /// Unsigned step magnitude, always > 0.
    step: u64,
    ascending: bool,
}

impl RangeVal {
    /// Creates a validated range (`step` must be > 0).
    pub fn new(start: i64, end: i64, step: u64, ascending: bool) -> Option<Self> {
        if step == 0 {
            return None;
        }
        Some(Self {
            start,
            end,
            step,
            ascending,
        })
    }

    pub fn start(&self) -> i64 {
        self.start
    }
    pub fn end(&self) -> i64 {
        self.end
    }
    pub fn step(&self) -> u64 {
        self.step
    }
    pub fn ascending(&self) -> bool {
        self.ascending
    }

    pub fn len_u128(&self) -> u128 {
        if self.step == 0 {
            return 0;
        }
        if self.ascending {
            if self.start > self.end {
                0
            } else {
                (self.end as i128 - self.start as i128) as u128 / self.step as u128 + 1
            }
        } else if self.start < self.end {
            0
        } else {
            (self.start as i128 - self.end as i128) as u128 / self.step as u128 + 1
        }
    }

    pub fn len_i64(&self) -> Option<i64> {
        let len = self.len_u128();
        if len > i64::MAX as u128 {
            None
        } else {
            Some(len as i64)
        }
    }

    /// Element at a non-negative index, O(1).
    pub fn get(&self, index: i64) -> Option<i64> {
        if index < 0 {
            return None;
        }
        self.get_offset(index as u128)
    }

    /// Element at an unsigned offset, O(1).
    pub fn get_offset(&self, offset: u128) -> Option<i64> {
        if offset >= self.len_u128() {
            return None;
        }
        let delta = offset as i128 * self.step as i128;
        let base = self.start as i128;
        let value = if self.ascending {
            base + delta
        } else {
            base - delta
        };
        i64::try_from(value).ok()
    }

    pub fn last(&self) -> Option<i64> {
        let len = self.len_u128();
        if len == 0 {
            return None;
        }
        let offset = (len - 1) as i128 * self.step as i128;
        let base = self.start as i128;
        let value = if self.ascending {
            base + offset
        } else {
            base - offset
        };
        i64::try_from(value).ok()
    }

    pub fn reversed(&self) -> RangeVal {
        let start = self.last().unwrap_or(self.start);
        RangeVal {
            start,
            end: self.start,
            step: self.step,
            ascending: !self.ascending,
        }
    }

    pub fn contains(&self, value: i64) -> bool {
        if self.step == 0 {
            return false;
        }
        let diff = value as i128 - self.start as i128;
        if self.ascending {
            if diff < 0 {
                return false;
            }
        } else if diff > 0 {
            return false;
        }
        let diff = diff.unsigned_abs();
        let step = self.step as u128;
        if !diff.is_multiple_of(step) {
            return false;
        }
        let index = diff / step;
        index < self.len_u128()
    }

    pub fn display(&self) -> String {
        if self.ascending && self.step == 1 {
            format!("{}..{}", self.start, self.end)
        } else if self.ascending {
            format!("{}..{}..{}", self.start, self.end, self.step)
        } else {
            format!("{}..{}..-{}", self.start, self.end, self.step)
        }
    }
}

#[derive(Clone, Debug)]
pub enum SeqKind {
    Empty,
    Map {
        source: Value,
        func: Value,
    },
    Filter {
        source: Value,
        func: Value,
    },
    Map1 {
        source: Value,
        op: UnaryOp,
    },
    Map2 {
        left: Value,
        right: Value,
        op: BinOp,
    },
    Take {
        source: Value,
        count: i64,
    },
    Drop {
        source: Value,
        count: i64,
    },
    Flatten {
        source: Value,
    },
    Zip {
        left: Value,
        right: Value,
    },
    Enumerate {
        source: Value,
    },
}

#[derive(Debug)]
pub struct SeqVal {
    pub kind: RefCell<SeqKind>,
    pub span: Span,
}

/// One-shot shared stream handle. Every alias advances the same source.
pub struct StreamCore {
    kind: RefCell<StreamKind>,
    pulling: Cell<bool>,
    failed: Cell<bool>,
    span: Span,
}

pub enum StreamKind {
    Host(Box<dyn LineSource>),
    Map {
        source: Value,
        func: Value,
    },
    Filter {
        source: Value,
        func: Value,
    },
    Take {
        source: Value,
        remaining: i64,
    },
    Drop {
        source: Value,
        remaining: i64,
        dropped: bool,
    },
    Flatten {
        source: Value,
        pending: Vec<Value>,
        index: usize,
    },
    Zip {
        left: Value,
        right: Value,
    },
    Enumerate {
        source: Value,
        index: i128,
    },
    /// Wraps a non-stream iterable as a one-shot stream (used by zip).
    Iter {
        iter: Option<Iter>,
    },
    Closed,
}

impl StreamCore {
    pub fn new(kind: StreamKind, span: Span) -> Rc<Self> {
        Rc::new(Self {
            kind: RefCell::new(kind),
            pulling: Cell::new(false),
            failed: Cell::new(false),
            span,
        })
    }

    pub fn span(&self) -> Span {
        self.span
    }
    pub(crate) fn kind(&self) -> &RefCell<StreamKind> {
        &self.kind
    }
    pub(crate) fn pulling(&self) -> &Cell<bool> {
        &self.pulling
    }
    pub(crate) fn failed(&self) -> &Cell<bool> {
        &self.failed
    }
}

impl std::fmt::Debug for StreamCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamCore")
            .field("span", &self.span)
            .finish_non_exhaustive()
    }
}

pub struct Closure {
    pub params: Vec<String>,
    pub body: FuncBody,
    /// `None` only after deterministic teardown cleared a cycle.
    pub env: RefCell<Option<EnvRef>>,
    pub name: Option<String>,
    /// Source text this function was defined in (REPL diagnostics).
    pub source: Option<Rc<str>>,
}

impl std::fmt::Debug for Closure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Closure")
            .field("params", &self.params)
            .field("body", &self.body)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

pub type NativeFn = fn(&mut Engine, &[Value], Span) -> Result<Value, crate::diagnostic::Diagnostic>;

#[derive(Debug)]
pub struct NativeDef {
    pub name: String,
    pub min_arity: usize,
    pub max_arity: Option<usize>,
    pub func: NativeFn,
}

pub type EnvRef = Rc<RefCell<EnvData>>;

#[derive(Debug, Default)]
pub struct EnvData {
    pub vars: HashMap<String, Binding>,
    pub parent: Option<EnvRef>,
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub value: Value,
    pub is_const: bool,
}

#[derive(Clone, Debug)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<StrVal>),
    List(Rc<ListObj>),
    Dict(Rc<DictObj>),
    Range(RangeVal),
    Seq(Rc<SeqVal>),
    Stream(Rc<StreamCore>),
    Func(Rc<Closure>),
    Native(Rc<NativeDef>),
}

impl Value {
    pub fn str(text: impl Into<String>) -> Value {
        Value::Str(Rc::new(StrVal::new(text.into())))
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::None => "none",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "str",
            Value::List(_) => "list",
            Value::Dict(_) => "dict",
            Value::Range(_) => "range",
            Value::Seq(_) => "seq",
            Value::Stream(_) => "stream",
            Value::Func(_) | Value::Native(_) => "func",
        }
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Float(_))
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn is_collection(&self) -> bool {
        matches!(self, Value::List(_) | Value::Range(_) | Value::Seq(_))
    }

    pub fn is_iterable(&self) -> bool {
        matches!(
            self,
            Value::List(_)
                | Value::Dict(_)
                | Value::Range(_)
                | Value::Seq(_)
                | Value::Stream(_)
                | Value::Str(_)
        )
    }

    pub fn ptr_id(&self) -> usize {
        match self {
            Value::List(rc) => Rc::as_ptr(rc) as usize,
            Value::Dict(rc) => Rc::as_ptr(rc) as usize,
            Value::Seq(rc) => Rc::as_ptr(rc) as usize,
            Value::Stream(rc) => Rc::as_ptr(rc) as usize,
            Value::Func(rc) => Rc::as_ptr(rc) as usize,
            Value::Native(rc) => Rc::as_ptr(rc) as usize,
            Value::Str(rc) => Rc::as_ptr(rc) as usize,
            _ => 0,
        }
    }
}

impl Clearable for ListObj {
    fn clear_contents(&self) {
        if let Ok(mut items) = self.items().try_borrow_mut() {
            items.clear();
        }
    }

    fn heap_size(&self) -> usize {
        self.items
            .try_borrow()
            .map(|items| 64 + items.capacity() * std::mem::size_of::<Value>())
            .unwrap_or(64)
    }
}

impl Clearable for DictObj {
    fn clear_contents(&self) {
        if let Ok(mut entries) = self.entries().try_borrow_mut() {
            entries.clear();
        }
    }

    fn heap_size(&self) -> usize {
        self.entries
            .try_borrow()
            .map(|entries| 64 + entries.capacity() * std::mem::size_of::<(Value, Value)>())
            .unwrap_or(64)
    }
}

impl Clearable for SeqVal {
    fn clear_contents(&self) {
        if let Ok(mut kind) = self.kind.try_borrow_mut() {
            *kind = SeqKind::Empty;
        }
    }

    fn heap_size(&self) -> usize {
        64
    }
}

impl Clearable for Closure {
    fn clear_contents(&self) {
        if let Ok(mut env) = self.env.try_borrow_mut() {
            env.take();
        }
    }

    fn heap_size(&self) -> usize {
        64 + self.params.capacity() * std::mem::size_of::<String>() + 128
    }
}

impl Clearable for StreamCore {
    fn clear_contents(&self) {
        if let Ok(mut kind) = self.kind.try_borrow_mut() {
            *kind = StreamKind::Closed;
        }
    }

    fn heap_size(&self) -> usize {
        let mut size = 64;
        if let Ok(kind) = self.kind.try_borrow() {
            if let StreamKind::Flatten { pending, .. } = &*kind {
                // Persistent buffer: counted for its whole lifetime.
                size += pending.capacity() * std::mem::size_of::<Value>();
            }
        }
        size
    }
}

#[cfg(test)]
mod tests {
    use super::RangeVal;

    #[test]
    fn range_contains_step_zero_is_safe() {
        let r = RangeVal {
            start: 1,
            end: 10,
            step: 0,
            ascending: true,
        };
        assert!(!r.contains(1));
        assert!(!r.contains(0));
    }

    #[test]
    fn range_new_rejects_zero_step() {
        assert!(RangeVal::new(1, 10, 0, true).is_none());
        assert!(RangeVal::new(1, 10, 1, true).is_some());
    }

    #[test]
    fn list_dict_constructors_preserve_contents() {
        let list = super::ListObj::new(vec![super::Value::Int(1), super::Value::Int(2)]);
        assert_eq!(list.len(), 2);
        assert_eq!(list.snapshot().len(), 2);
        let dict = super::DictObj::new(vec![(super::Value::str("a"), super::Value::Int(1))]);
        assert_eq!(dict.len(), 1);
        assert_eq!(dict.snapshot().len(), 1);
    }
}
