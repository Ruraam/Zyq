//! Reference interpreter: values, environments, evaluation and memory.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use crate::arena::Arena;
use crate::ast::{
    format_float, AssignTarget, BinOp, Block, ElseBranch, Expr, ExprKind, FuncBody, IterBody,
    Program, ReduceOp, Stmt, StmtKind, StringPiece, UnaryOp,
};
use crate::diagnostic::{codes, Diagnostic};
use crate::host::{Capability, Host, LineSource, ProcessOutput};
use crate::parser::Parser;
use crate::span::Span;
use crate::value::{
    Binding, Closure, DictObj, EnvData, EnvRef, ListObj, NativeDef, NativeFn, RangeVal, SeqKind,
    SeqVal, StrVal, StreamCore, StreamKind, Value,
};

mod collections;
mod construct;
mod exec;
mod helpers;
mod ops;
mod streams;
mod values;

#[cfg(test)]
mod tests;

use helpers::*;

pub use helpers::{runtime_error, type_error};

/// Conservative default for callers with an ordinary thread stack. Hosts
/// with a bigger stack can raise it with [`Engine::set_max_call_depth`].
pub const DEFAULT_MAX_CALL_DEPTH: usize = 64;
/// Maximum nesting traversed by value formatting, equality and host
/// conversion, so adversarial structures yield E_DEPTH instead of a stack
/// overflow.
const MAX_VALUE_DEPTH: usize = 128;

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

/// Destination for `>` emissions. The core never performs implicit I/O.
pub trait Output {
    fn line(&mut self, text: &str) -> Result<(), Diagnostic>;
}

/// In-memory output, useful for tests and embedding.
#[derive(Default, Clone)]
pub struct BufferOutput {
    pub lines: Rc<RefCell<Vec<String>>>,
    pub bytes: Rc<Cell<usize>>,
    pub limit: Rc<Cell<Option<usize>>>,
}

impl BufferOutput {
    pub fn with_limit(limit: usize) -> Self {
        let out = Self::default();
        out.limit.set(Some(limit));
        out
    }

    pub fn set_limit(&self, limit: Option<usize>) {
        self.limit.set(limit);
    }
}

impl Output for BufferOutput {
    fn line(&mut self, text: &str) -> Result<(), Diagnostic> {
        let next = self
            .bytes
            .get()
            .saturating_add(text.len())
            .saturating_add(1);
        if let Some(limit) = self.limit.get() {
            if next > limit {
                return Err(runtime_error(
                    crate::diagnostic::codes::MEMORY,
                    format!("output buffer limit exceeded (approximate): {next} > {limit} bytes"),
                    crate::span::Span::default(),
                ));
            }
        }
        self.bytes.set(next);
        self.lines.borrow_mut().push(text.to_string());
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Public results
// ---------------------------------------------------------------------------

/// Raised by `exit(code)` and handed to the embedding host; the host decides
/// what to do and the interpreter never terminates it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitSignal(pub i32);

/// RAII reservation for temporary native buffers. Nested reservations add up,
/// and the bytes are released when the guard is dropped.
pub struct TemporaryGuard {
    used: Rc<Cell<usize>>,
    bytes: usize,
}

impl TemporaryGuard {
    pub fn grow(&mut self, extra: usize) {
        self.used.set(self.used.get().saturating_add(extra));
        self.bytes = self.bytes.saturating_add(extra);
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

impl Drop for TemporaryGuard {
    fn drop(&mut self) {
        self.used.set(self.used.get().saturating_sub(self.bytes));
    }
}

/// Result of one embedded evaluation.
#[derive(Debug)]
pub enum EvalOutcome {
    Value(Value),
    Exit(ExitSignal),
}

/// Owned, host-friendly copy of a runtime value: no reference to the
/// instance survives, so nothing can dangle.
#[derive(Clone, Debug, PartialEq)]
pub enum HostValue {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<HostValue>),
    Dict(Vec<(HostValue, HostValue)>),
    Range {
        start: i64,
        end: i64,
        step: u64,
        ascending: bool,
    },
    /// Lazy or callable value, not materialized by the conversion.
    Opaque(&'static str),
    /// A collection that refers to itself.
    Cycle,
}

#[derive(Debug)]
pub struct RunOutcome {
    /// Value of the final expression statement, if the program ends with one.
    pub last_value: Option<Value>,
    /// Requested exit, when the program called `exit(code)`.
    pub exit: Option<ExitSignal>,
}

// ---------------------------------------------------------------------------
// Internal control flow
// ---------------------------------------------------------------------------

pub(crate) enum Signal {
    Error(Diagnostic),
    Return(Value),
    Break,
    Continue,
}

pub(crate) type Eval<T> = Result<T, Signal>;

impl From<Diagnostic> for Signal {
    fn from(diagnostic: Diagnostic) -> Self {
        Signal::Error(diagnostic)
    }
}

// ---------------------------------------------------------------------------
// Iterators
// ---------------------------------------------------------------------------

/// A lazy iterator over a ZYQ value. Opaque outside the engine.
pub struct Iter {
    inner: IterInner,
}

enum IterInner {
    Range {
        current: i64,
        remaining: u128,
        step: u64,
        ascending: bool,
    },
    List {
        obj: Rc<ListObj>,
        index: usize,
    },
    Dict {
        obj: Rc<DictObj>,
        index: usize,
    },
    Str {
        text: Rc<StrVal>,
        offset: usize,
    },
    Seq {
        seq: Rc<SeqVal>,
        state: Option<Box<SeqState>>,
    },
    Stream {
        core: Rc<StreamCore>,
    },
}

enum SeqState {
    Map {
        inner: Iter,
        func: Value,
    },
    Filter {
        inner: Iter,
        func: Value,
    },
    Map1 {
        inner: Iter,
        op: UnaryOp,
    },
    Map2 {
        left: Option<Iter>,
        right: Option<Iter>,
        left_scalar: Option<Value>,
        right_scalar: Option<Value>,
        op: BinOp,
        done: bool,
    },
    Take {
        inner: Iter,
        remaining: i64,
    },
    Drop {
        inner: Iter,
        remaining: i64,
        dropped: bool,
    },
    Flatten {
        inner: Iter,
        pending: Vec<Value>,
        index: usize,
    },
    Zip {
        left: Iter,
        right: Iter,
    },
    Enumerate {
        inner: Iter,
        index: i128,
    },
}

impl Drop for Iter {
    fn drop(&mut self) {
        match &self.inner {
            IterInner::List { obj, .. } => {
                obj.iterating().set(obj.iterating().get().saturating_sub(1));
            }
            IterInner::Dict { obj, .. } => {
                obj.iterating().set(obj.iterating().get().saturating_sub(1));
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Engine {
    globals: EnvRef,
    arena: Arena,
    output: Box<dyn Output>,
    buffer_output: Option<BufferOutput>,
    buffer: Rc<RefCell<Vec<String>>>,
    call_depth: usize,
    max_call_depth: usize,
    last_error: Option<Value>,
    args: Vec<String>,
    host: Option<Box<dyn Host>>,
    capabilities: HashSet<Capability>,
    required_capabilities: HashSet<Capability>,
    requirements_declared: bool,
    effective_capabilities: HashSet<Capability>,
    used_capabilities: RefCell<HashSet<Capability>>,
    stdin_unavailable: Option<String>,
    current_source: Option<Rc<str>>,
    running: bool,
    fuel: Option<u64>,
    deadline: Option<Instant>,
    steps: u64,
    memory_limit: Option<usize>,
    temporary: Rc<Cell<usize>>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.teardown();
    }
}

impl Engine {
    pub fn new() -> Self {
        let buffer_output = BufferOutput::default();
        let buffer = buffer_output.lines.clone();
        Self {
            globals: new_env(None),
            arena: Arena::new(),
            output: Box::new(buffer_output.clone()),
            buffer_output: Some(buffer_output),
            buffer,
            call_depth: 0,
            max_call_depth: DEFAULT_MAX_CALL_DEPTH,
            last_error: None,
            args: Vec::new(),
            host: None,
            capabilities: HashSet::new(),
            required_capabilities: HashSet::new(),
            requirements_declared: false,
            effective_capabilities: HashSet::new(),
            used_capabilities: RefCell::new(HashSet::new()),
            stdin_unavailable: None,
            current_source: None,
            running: false,
            fuel: None,
            deadline: None,
            steps: 0,
            memory_limit: None,
            temporary: Rc::new(Cell::new(0)),
        }
    }

    pub fn set_output(&mut self, output: Box<dyn Output>) {
        self.output = output;
        self.buffer_output = None;
    }

    pub fn emitted_lines(&self) -> Vec<String> {
        self.buffer.borrow().clone()
    }

    pub fn clear_emitted(&self) {
        self.buffer.borrow_mut().clear();
    }

    /// Sets the recursion budget. The guard is depth-based: the safe value
    /// depends on the thread stack size and the build profile.
    pub fn set_max_call_depth(&mut self, depth: usize) {
        self.max_call_depth = depth.max(1);
    }

    pub fn max_call_depth(&self) -> usize {
        self.max_call_depth
    }

    pub fn set_args(&mut self, args: Vec<String>) {
        self.args = args;
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// Installs the outside world for this instance.
    pub fn set_host(&mut self, host: Box<dyn Host>) {
        self.host = Some(host);
    }

    pub fn grant_capability(&mut self, capability: Capability) {
        self.capabilities.insert(capability);
        self.recompute_capabilities();
    }

    pub fn grant_capabilities(&mut self, capabilities: impl IntoIterator<Item = Capability>) {
        self.capabilities.extend(capabilities);
        self.recompute_capabilities();
    }

    pub fn grant_all_capabilities(&mut self) {
        self.capabilities.extend(Capability::ALL);
        self.recompute_capabilities();
    }

    /// Declares the program's required scope. When a scope is declared,
    /// the effective set is `required ∩ granted`; otherwise it is all
    /// granted capabilities.
    pub fn set_required_capabilities(
        &mut self,
        capabilities: impl IntoIterator<Item = Capability>,
    ) {
        self.required_capabilities = capabilities.into_iter().collect();
        self.requirements_declared = true;
        self.recompute_capabilities();
    }

    pub fn clear_required_capabilities(&mut self) {
        self.required_capabilities.clear();
        self.requirements_declared = false;
        self.recompute_capabilities();
    }

    pub fn has_requirements_declared(&self) -> bool {
        self.requirements_declared
    }

    pub fn effective_capabilities(&self) -> Vec<Capability> {
        let mut caps: Vec<_> = self.effective_capabilities.iter().copied().collect();
        caps.sort_by_key(|cap| cap.name());
        caps
    }

    pub fn has_capability(&self, capability: Capability) -> bool {
        self.effective_capabilities.contains(&capability)
    }

    fn recompute_capabilities(&mut self) {
        self.effective_capabilities = if self.requirements_declared {
            self.capabilities
                .intersection(&self.required_capabilities)
                .copied()
                .collect()
        } else {
            self.capabilities.clone()
        };
    }

    pub fn required_capabilities(&self) -> Vec<Capability> {
        let mut caps: Vec<_> = self.required_capabilities.iter().copied().collect();
        caps.sort_by_key(|cap| cap.name());
        caps
    }

    pub fn granted_capabilities(&self) -> Vec<Capability> {
        let mut caps: Vec<_> = self.capabilities.iter().copied().collect();
        caps.sort_by_key(|cap| cap.name());
        caps
    }

    /// Capabilities actually exercised at run time (runtime observation).
    pub fn used_capabilities(&self) -> Vec<Capability> {
        let mut caps: Vec<_> = self.used_capabilities.borrow().iter().copied().collect();
        caps.sort_by_key(|cap| cap.name());
        caps
    }

    pub fn require_capability(&self, capability: Capability, span: Span) -> Result<(), Diagnostic> {
        if self.has_capability(capability) {
            self.used_capabilities.borrow_mut().insert(capability);
            Ok(())
        } else {
            Err(runtime_error(
                codes::CAPABILITY,
                format!("capability `{}` is not granted", capability.name()),
                span,
            ))
        }
    }

    /// The reason a program cannot use `stdin` (consumed program, denied
    /// capability, or no host). Iterating `stdin` reports it.
    pub fn set_stdin_unavailable(&mut self, reason: impl Into<String>) {
        self.stdin_unavailable = Some(reason.into());
    }

    pub fn set_global(&mut self, name: &str, value: Value) {
        declare(&self.globals, name, value, false);
    }

    /// Sorted names currently bound at the global scope.
    pub fn global_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.globals.borrow().vars.keys().cloned().collect();
        names.sort();
        names
    }

    /// Declared arity of a native global, for static checking.
    pub fn native_arity(&self, name: &str) -> Option<(usize, Option<usize>)> {
        let globals = self.globals.borrow();
        match globals.vars.get(name).map(|binding| &binding.value) {
            Some(Value::Native(def)) => Some((def.min_arity, def.max_arity)),
            _ => None,
        }
    }

    fn host_mut(&mut self, span: Span) -> Result<&mut Box<dyn Host>, Diagnostic> {
        self.host.as_mut().ok_or_else(|| {
            runtime_error(
                codes::CAPABILITY,
                "no host is installed for this instance",
                span,
            )
        })
    }

    pub fn host_stdin_lines(&mut self, span: Span) -> Result<Box<dyn LineSource>, Diagnostic> {
        self.require_capability(Capability::Stdin, span)?;
        let host = self.host_mut(span)?;
        host.stdin_lines().map_err(|d| d.localize(span))
    }

    pub fn host_terminal_info(
        &mut self,
        span: Span,
    ) -> Result<crate::host::TerminalInfo, Diagnostic> {
        self.require_capability(Capability::Terminal, span)?;
        let host = self.host_mut(span)?;
        host.terminal_info().map_err(|d| d.localize(span))
    }

    pub fn host_terminal_write(&mut self, text: &str, span: Span) -> Result<(), Diagnostic> {
        self.require_capability(Capability::Terminal, span)?;
        let host = self.host_mut(span)?;
        host.terminal_write(text).map_err(|d| d.localize(span))
    }

    pub fn host_terminal_session_begin(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.require_capability(Capability::Terminal, span)?;
        let host = self.host_mut(span)?;
        host.terminal_session_begin().map_err(|d| d.localize(span))
    }

    pub fn host_terminal_session_end(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.require_capability(Capability::Terminal, span)?;
        let host = self.host_mut(span)?;
        host.terminal_session_end().map_err(|d| d.localize(span))
    }

    pub fn host_terminal_read(
        &mut self,
        timeout_ms: u32,
        span: Span,
    ) -> Result<Option<String>, Diagnostic> {
        self.require_capability(Capability::Terminal, span)?;
        let host = self.host_mut(span)?;
        host.terminal_read(timeout_ms).map_err(|d| d.localize(span))
    }

    pub fn host_open_lines(
        &mut self,
        path: &str,
        span: Span,
    ) -> Result<Box<dyn LineSource>, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.open_lines(path).map_err(|d| d.localize(span))
    }

    pub fn host_read_file(&mut self, path: &str, span: Span) -> Result<String, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.read_file(path).map_err(|d| d.localize(span))
    }

    pub fn host_open_file(
        &mut self,
        path: &str,
        span: Span,
    ) -> Result<Box<dyn std::io::Read>, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.open_file(path).map_err(|d| d.localize(span))
    }

    pub fn host_atomic_replace_if_hash(
        &mut self,
        path: &str,
        expected_hash: &str,
        data: &str,
        span: Span,
    ) -> Result<crate::host::AtomicReplaceResult, Diagnostic> {
        self.require_capability(Capability::FsAtomicWrite, span)?;
        let host = self.host_mut(span)?;
        host.atomic_replace_if_hash(path, expected_hash, data)
            .map_err(|d| d.localize(span))
    }

    pub fn host_write_file(
        &mut self,
        path: &str,
        data: &str,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.require_capability(Capability::FsWrite, span)?;
        let host = self.host_mut(span)?;
        host.write_file(path, data).map_err(|d| d.localize(span))
    }

    pub fn host_list_dir(&mut self, path: &str, span: Span) -> Result<Vec<String>, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.list_dir(path).map_err(|d| d.localize(span))
    }

    pub fn host_env_var(&mut self, name: &str, span: Span) -> Result<Option<String>, Diagnostic> {
        self.require_capability(Capability::Env, span)?;
        let host = self.host_mut(span)?;
        host.env_var(name).map_err(|d| d.localize(span))
    }

    pub fn host_append_file(
        &mut self,
        path: &str,
        data: &str,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.require_capability(Capability::FsWrite, span)?;
        let host = self.host_mut(span)?;
        host.append_file(path, data).map_err(|d| d.localize(span))
    }

    pub fn host_path_exists(&mut self, path: &str, span: Span) -> Result<bool, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.path_exists(path).map_err(|d| d.localize(span))
    }

    pub fn host_path_is_file(&mut self, path: &str, span: Span) -> Result<bool, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.path_is_file(path).map_err(|d| d.localize(span))
    }

    pub fn host_path_is_dir(&mut self, path: &str, span: Span) -> Result<bool, Diagnostic> {
        self.require_capability(Capability::FsRead, span)?;
        let host = self.host_mut(span)?;
        host.path_is_dir(path).map_err(|d| d.localize(span))
    }

    pub fn host_run_process(
        &mut self,
        argv: &[String],
        span: Span,
    ) -> Result<ProcessOutput, Diagnostic> {
        self.require_capability(Capability::Process, span)?;
        if let Some(diag) = self.budget_interrupt() {
            return Err(diag.localize(span));
        }
        let fuel = self.fuel;
        let deadline = self.deadline;
        let mut cancel = || {
            if matches!(fuel, Some(0)) {
                return Some(runtime_error(
                    codes::FUEL,
                    "fuel exhausted",
                    Span::default(),
                ));
            }
            if let Some(deadline) = deadline {
                if Instant::now() >= deadline {
                    return Some(runtime_error(
                        codes::DEADLINE,
                        "deadline exceeded",
                        Span::default(),
                    ));
                }
            }
            None
        };
        let host = self.host_mut(span)?;
        host.run_process_cancellable(argv, &mut cancel)
            .map_err(|d| d.localize(span))
    }

    pub fn register_native(
        &mut self,
        name: &str,
        min_arity: usize,
        max_arity: Option<usize>,
        func: NativeFn,
    ) {
        let def = Rc::new(NativeDef {
            name: name.to_string(),
            min_arity,
            max_arity,
            func,
        });
        self.globals.borrow_mut().vars.insert(
            name.to_string(),
            Binding {
                value: Value::Native(def),
                is_const: false,
            },
        );
    }

    pub fn last_error_value(&self) -> Value {
        self.last_error.clone().unwrap_or(Value::None)
    }

    /// Deterministic instance teardown: breaks remaining cycles and drops
    /// every global binding.
    pub fn teardown(&mut self) {
        self.arena.teardown();
        self.globals = new_env(None);
        self.last_error = None;
        self.host = None;
    }

    pub fn arena_allocations(&self) -> u64 {
        self.arena.allocations()
    }

    pub fn arena_live_objects(&self) -> usize {
        self.arena.live_objects()
    }

    pub fn arena_slots(&self) -> usize {
        self.arena.slot_count()
    }

    pub fn arena_scans(&self) -> u64 {
        self.arena.scans()
    }

    pub fn arena_live_bytes(&self) -> usize {
        self.arena.live_bytes()
    }

    // -- running -----------------------------------------------------------

    pub fn run(&mut self, source: &str) -> Result<RunOutcome, Diagnostic> {
        if self.running {
            return Err(runtime_error(
                codes::REENTRANT,
                "instance is already running",
                Span::default(),
            ));
        }
        self.running = true;
        let result = self.run_inner(source);
        self.running = false;
        result
    }

    fn run_inner(&mut self, source: &str) -> Result<RunOutcome, Diagnostic> {
        self.current_source = Some(Rc::from(source));
        // Each evaluation re-checks the budget, even with no statement to run.
        if self.fuel == Some(0) {
            return Err(runtime_error(
                codes::FUEL,
                "fuel exhausted",
                Span::default(),
            ));
        }
        if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline {
                return Err(runtime_error(
                    codes::DEADLINE,
                    "deadline exceeded",
                    Span::default(),
                ));
            }
        }
        let program = Parser::parse_program(source)?;
        let env = self.globals.clone();
        let outcome = self.exec_program(&program, &env)?;
        if outcome.exit.is_none() {
            self.check_memory(Span::default())?;
        }
        Ok(outcome)
    }

    /// Embeds one evaluation: the final value or the requested exit.
    pub fn eval_source(&mut self, source: &str) -> Result<EvalOutcome, Diagnostic> {
        match self.run(source)? {
            RunOutcome {
                exit: Some(signal), ..
            } => Ok(EvalOutcome::Exit(signal)),
            RunOutcome { last_value, .. } => {
                Ok(EvalOutcome::Value(last_value.unwrap_or(Value::None)))
            }
        }
    }

    pub fn set_fuel(&mut self, fuel: u64) {
        self.fuel = Some(fuel);
    }

    /// Installs an absolute deadline, replacing any existing one. This is
    /// the explicit host operation (for example the REPL re-arming its
    /// per-entry budget before each entry).
    pub fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    /// Installs a deadline `duration` from now, but never loosens protection:
    /// an existing deadline is kept, and only an earlier candidate
    /// replaces it. An unrepresentable candidate leaves any existing
    /// deadline untouched (never erased, never a panic).
    pub fn set_deadline_after(&mut self, duration: std::time::Duration) {
        if let Some(candidate) = Instant::now().checked_add(duration) {
            self.deadline = Some(match self.deadline {
                Some(existing) => existing.min(candidate),
                None => candidate,
            });
        }
    }

    pub fn set_memory_limit(&mut self, bytes: Option<usize>) {
        self.memory_limit = bytes;
        if let Some(out) = &self.buffer_output {
            out.set_limit(bytes);
        }
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Cooperative budget checkpoint for native library loops.
    pub fn checkpoint(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.tick(span)
    }

    /// Read-only budget probe (no fuel consumption). Used for cancellable host calls.
    pub fn budget_interrupt(&self) -> Option<Diagnostic> {
        if matches!(self.fuel, Some(0)) {
            return Some(runtime_error(
                codes::FUEL,
                "fuel exhausted",
                Span::default(),
            ));
        }
        if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline {
                return Some(runtime_error(
                    codes::DEADLINE,
                    "deadline exceeded",
                    Span::default(),
                ));
            }
        }
        None
    }

    /// Cooperative budget check. Blocking native calls are not preempted.
    fn tick(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.steps += 1;
        if let Some(fuel) = &mut self.fuel {
            if *fuel == 0 {
                return Err(runtime_error(codes::FUEL, "fuel exhausted", span));
            }
            *fuel -= 1;
        }
        if let Some(deadline) = self.deadline {
            if (self.steps == 1 || self.steps.is_multiple_of(1024)) && Instant::now() >= deadline {
                return Err(runtime_error(codes::DEADLINE, "deadline exceeded", span));
            }
        }
        if self.memory_limit.is_some() && self.steps.is_multiple_of(32) {
            self.check_memory(span)?;
        }
        if self.steps.is_multiple_of(1024) {
            if let Some(host) = &mut self.host {
                if let Some(diagnostic) = host.poll_interrupt() {
                    return Err(diagnostic);
                }
            }
        }
        Ok(())
    }

    /// Reserves temporary native buffer space; the returned guard releases it
    /// on drop and lets nested materializations add up.
    pub fn temporary_guard(&self) -> TemporaryGuard {
        TemporaryGuard {
            used: self.temporary.clone(),
            bytes: 0,
        }
    }

    pub fn temporary_bytes(&self) -> usize {
        self.temporary.get()
    }

    /// Checks the budget against arena objects plus all live temporary
    /// reservations (no extra hint).
    pub fn check_temporary_memory(&self, span: Span) -> Result<(), Diagnostic> {
        if let Some(limit) = self.memory_limit {
            let used = self.arena.live_bytes().saturating_add(self.temporary.get());
            if used > limit {
                return Err(runtime_error(
                    codes::MEMORY,
                    format!("instance memory limit exceeded (approximate): {used} > {limit} bytes"),
                    span,
                ));
            }
        }
        Ok(())
    }

    /// Checks the approximate memory budget including bytes that a native
    /// is still materializing (not yet registered in the arena).
    pub fn check_memory_hint(&self, hint: usize, span: Span) -> Result<(), Diagnostic> {
        if let Some(limit) = self.memory_limit {
            let used = self
                .arena
                .live_bytes()
                .saturating_add(self.temporary.get())
                .saturating_add(hint);
            if used > limit {
                return Err(runtime_error(
                    codes::MEMORY,
                    format!("instance memory limit exceeded (approximate): {used} > {limit} bytes"),
                    span,
                ));
            }
        }
        Ok(())
    }

    fn check_memory(&self, span: Span) -> Result<(), Diagnostic> {
        if let Some(limit) = self.memory_limit {
            let used = self.arena.live_bytes();
            if used > limit {
                return Err(runtime_error(
                    codes::MEMORY,
                    format!("instance memory limit exceeded (approximate): {used} > {limit} bytes"),
                    span,
                ));
            }
        }
        Ok(())
    }
}
