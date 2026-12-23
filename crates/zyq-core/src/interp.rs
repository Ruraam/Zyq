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
#[derive(Default)]
pub struct BufferOutput {
    pub lines: Rc<RefCell<Vec<String>>>,
}

impl Output for BufferOutput {
    fn line(&mut self, text: &str) -> Result<(), Diagnostic> {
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

enum Signal {
    Error(Diagnostic),
    Return(Value),
    Break,
    Continue,
}

type Eval<T> = Result<T, Signal>;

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
                obj.iterating.set(obj.iterating.get().saturating_sub(1));
            }
            IterInner::Dict { obj, .. } => {
                obj.iterating.set(obj.iterating.get().saturating_sub(1));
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
        let buffer = Rc::new(RefCell::new(Vec::new()));
        Self {
            globals: new_env(None),
            arena: Arena::new(),
            output: Box::new(BufferOutput {
                lines: buffer.clone(),
            }),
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
        let host = self.host_mut(span)?;
        host.run_process(argv).map_err(|d| d.localize(span))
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

    pub fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    pub fn set_deadline_after(&mut self, duration: std::time::Duration) {
        // An unrepresentable deadline is not installed (no panic).
        self.deadline = Instant::now().checked_add(duration);
    }

    pub fn set_memory_limit(&mut self, bytes: Option<usize>) {
        self.memory_limit = bytes;
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Cooperative budget checkpoint for native library loops.
    pub fn checkpoint(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.tick(span)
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
            if (self.steps == 1 || self.steps % 1024 == 0) && Instant::now() >= deadline {
                return Err(runtime_error(codes::DEADLINE, "deadline exceeded", span));
            }
        }
        if self.memory_limit.is_some() && self.steps % 32 == 0 {
            self.check_memory(span)?;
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

    fn exec_program(&mut self, program: &Program, env: &EnvRef) -> Result<RunOutcome, Diagnostic> {
        self.hoist(&program.stmts, env);
        let mut last_value = None;
        for stmt in &program.stmts {
            match self.exec_stmt(stmt, env) {
                Ok(value) => {
                    last_value = if matches!(&stmt.kind, StmtKind::Expr(_)) {
                        Some(value)
                    } else {
                        None
                    };
                }
                Err(Signal::Error(diagnostic)) => {
                    if diagnostic.code == codes::EXIT {
                        return Ok(RunOutcome {
                            last_value: None,
                            exit: Some(ExitSignal(diagnostic.exit_signal().unwrap_or(0))),
                        });
                    }
                    return Err(diagnostic);
                }
                Err(Signal::Return(_)) => {
                    return Err(runtime_error(
                        codes::RETURN,
                        "`return` outside a function",
                        stmt.span,
                    ));
                }
                Err(Signal::Break) => {
                    return Err(runtime_error(
                        codes::BREAK,
                        "`break` outside a loop",
                        stmt.span,
                    ));
                }
                Err(Signal::Continue) => {
                    return Err(runtime_error(
                        codes::BREAK,
                        "`continue` outside a loop",
                        stmt.span,
                    ));
                }
            }
        }
        Ok(RunOutcome {
            last_value,
            exit: None,
        })
    }

    fn hoist(&mut self, stmts: &[Stmt], env: &EnvRef) {
        for stmt in stmts {
            if let StmtKind::FuncDecl { name, params, body } = &stmt.kind {
                let closure = Closure {
                    params: params.clone(),
                    body: body.clone(),
                    env: RefCell::new(Some(env.clone())),
                    name: Some(name.clone()),
                    source: self.current_source.clone(),
                };
                let value = self.alloc_closure(closure);
                env.borrow_mut().vars.insert(
                    name.clone(),
                    Binding {
                        value,
                        is_const: false,
                    },
                );
            }
        }
    }

    // -- statements --------------------------------------------------------

    fn exec_block(&mut self, block: &Block, parent: &EnvRef, child: bool) -> Eval<Value> {
        let env = if child {
            env_child(parent)
        } else {
            parent.clone()
        };
        self.hoist(&block.stmts, &env);
        let mut last = Value::None;
        for stmt in &block.stmts {
            let value = self.exec_stmt(stmt, &env)?;
            if matches!(&stmt.kind, StmtKind::Expr(_)) {
                last = value;
            } else {
                last = Value::None;
            }
        }
        Ok(last)
    }

    fn exec_stmt(&mut self, stmt: &Stmt, env: &EnvRef) -> Eval<Value> {
        self.tick(stmt.span).map_err(Signal::Error)?;
        match &stmt.kind {
            StmtKind::Emit(exprs) => {
                let mut rendered = Vec::with_capacity(exprs.len());
                for expr in exprs {
                    let value = self.eval(expr, env)?;
                    rendered.push(
                        self.format_value(&value)
                            .map_err(|diagnostic| Signal::Error(diagnostic.localize(expr.span)))?,
                    );
                }
                self.output
                    .line(&rendered.join(" "))
                    .map_err(Signal::Error)?;
                Ok(Value::None)
            }
            StmtKind::Const { name, value } => {
                let value = self.eval(value, env)?;
                declare(env, name, value, true);
                Ok(Value::None)
            }
            StmtKind::Local { name, value } => {
                let value = self.eval(value, env)?;
                declare(env, name, value, false);
                Ok(Value::None)
            }
            StmtKind::FuncDecl { .. } => Ok(Value::None),
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let cond_value = self.eval(cond, env)?;
                let cond_bool = self
                    .require_bool(cond_value, cond.span)
                    .map_err(Signal::Error)?;
                if cond_bool {
                    self.exec_block(then_block, env, true)
                } else {
                    match else_branch {
                        Some(ElseBranch::Block(block)) => self.exec_block(block, env, true),
                        Some(ElseBranch::If(stmt)) => self.exec_stmt(stmt, env),
                        None => Ok(Value::None),
                    }
                }
            }
            StmtKind::While { cond, body } => {
                loop {
                    self.tick(cond.span).map_err(Signal::Error)?;
                    let cond_value = self.eval(cond, env)?;
                    let keep = self
                        .require_bool(cond_value, cond.span)
                        .map_err(Signal::Error)?;
                    if !keep {
                        break;
                    }
                    match self.exec_block(body, env, true) {
                        Ok(_) => {}
                        Err(Signal::Break) => break,
                        Err(Signal::Continue) => continue,
                        Err(other) => return Err(other),
                    }
                }
                Ok(Value::None)
            }
            StmtKind::Iter { var, source, body } => {
                let source_value = self.eval(source, env)?;
                let mut iter = self.make_iter(&source_value).map_err(Signal::Error)?;
                loop {
                    self.tick(source.span).map_err(Signal::Error)?;
                    let item = self
                        .next_item(&mut iter)
                        .map_err(|diagnostic| Signal::Error(diagnostic.localize(source.span)))?;
                    let Some(item) = item else {
                        break;
                    };
                    let loop_env = env_child(env);
                    declare(&loop_env, var, item, false);
                    let result = match body {
                        IterBody::Block(block) => self.exec_block(block, &loop_env, true),
                        IterBody::Stmt(stmt) => self.exec_stmt(stmt, &loop_env),
                    };
                    match result {
                        Ok(_) => {}
                        Err(Signal::Break) => break,
                        Err(Signal::Continue) => {}
                        Err(other) => return Err(other),
                    }
                }
                Ok(Value::None)
            }
            StmtKind::Return(value) => {
                let value = match value {
                    Some(expr) => self.eval(expr, env)?,
                    None => Value::None,
                };
                Err(Signal::Return(value))
            }
            StmtKind::Break => Err(Signal::Break),
            StmtKind::Continue => Err(Signal::Continue),
            StmtKind::Assign { target, value } => {
                let value = self.eval(value, env)?;
                match target {
                    AssignTarget::Name(name) => {
                        assign_var(env, name, value, stmt.span).map_err(Signal::Error)?;
                    }
                    AssignTarget::Index { base, index } => {
                        let base_value = self.eval(base, env)?;
                        let index_value = self.eval(index, env)?;
                        self.assign_index(base_value, index_value, value, stmt.span)
                            .map_err(Signal::Error)?;
                    }
                }
                Ok(Value::None)
            }
            StmtKind::Expr(expr) => self.eval(expr, env),
        }
    }

    // -- expressions -------------------------------------------------------

    fn eval(&mut self, expr: &Expr, env: &EnvRef) -> Eval<Value> {
        match &expr.kind {
            ExprKind::NoneLit => Ok(Value::None),
            ExprKind::BoolLit(value) => Ok(Value::Bool(*value)),
            ExprKind::IntLit(value) => Ok(Value::Int(*value)),
            ExprKind::FloatLit(value) => Ok(Value::Float(*value)),
            ExprKind::StrLit(pieces) => {
                let mut text = String::new();
                for piece in pieces {
                    match piece {
                        StringPiece::Text(part) => text.push_str(part),
                        StringPiece::Expr(expr) => {
                            let value = self.eval(expr, env)?;
                            text.push_str(&self.format_value(&value).map_err(|diagnostic| {
                                Signal::Error(diagnostic.localize(expr.span))
                            })?);
                        }
                    }
                }
                Ok(Value::str(text))
            }
            ExprKind::Ident(name) => match lookup(env, name) {
                Some(value) => Ok(value),
                None if name == "stdin" => Err(Signal::Error(runtime_error(
                    codes::CAPABILITY,
                    self.stdin_unavailable
                        .clone()
                        .unwrap_or_else(|| "stdin is not available in this instance".to_string()),
                    expr.span,
                ))),
                None => Err(Signal::Error(runtime_error(
                    codes::UNDEFINED,
                    format!("undefined name `{name}`"),
                    expr.span,
                ))),
            },
            ExprKind::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(item, env)?);
                }
                Ok(self.alloc_list(values))
            }
            ExprKind::Dict(entries) => {
                let mut values = Vec::with_capacity(entries.len());
                for (key, value) in entries {
                    let key = self.eval(key, env)?;
                    let value = self.eval(value, env)?;
                    values.push((key, value));
                }
                self.make_dict_at(values, expr.span).map_err(Signal::Error)
            }
            ExprKind::Lambda { params, body } => {
                let closure = Closure {
                    params: params.clone(),
                    body: body.clone(),
                    env: RefCell::new(Some(env.clone())),
                    name: None,
                    source: self.current_source.clone(),
                };
                Ok(self.alloc_closure(closure))
            }
            ExprKind::Unary { op, operand } => {
                let value = self.eval(operand, env)?;
                self.unary(*op, value, expr.span).map_err(Signal::Error)
            }
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                op_span,
            } => match op {
                BinOp::Coalesce => match self.eval(lhs, env) {
                    Ok(Value::None) => self.eval(rhs, env),
                    Ok(value) => Ok(value),
                    Err(Signal::Error(diagnostic)) if diagnostic.recoverable => {
                        self.last_error = Some(self.error_value(&diagnostic));
                        self.eval(rhs, env)
                    }
                    Err(other) => Err(other),
                },
                BinOp::And => {
                    let left = self.eval(lhs, env)?;
                    let left = self.require_bool(left, lhs.span).map_err(Signal::Error)?;
                    if !left {
                        return Ok(Value::Bool(false));
                    }
                    let right = self.eval(rhs, env)?;
                    self.require_bool(right, rhs.span)
                        .map(Value::Bool)
                        .map_err(Signal::Error)
                }
                BinOp::Or => {
                    let left = self.eval(lhs, env)?;
                    let left = self.require_bool(left, lhs.span).map_err(Signal::Error)?;
                    if left {
                        return Ok(Value::Bool(true));
                    }
                    let right = self.eval(rhs, env)?;
                    self.require_bool(right, rhs.span)
                        .map(Value::Bool)
                        .map_err(Signal::Error)
                }
                _ => {
                    let left = self.eval(lhs, env)?;
                    let right = self.eval(rhs, env)?;
                    self.binary(*op, left, right, *op_span)
                        .map_err(Signal::Error)
                }
            },
            ExprKind::Range { start, end, step } => {
                let start_value = self.eval(start, env)?;
                let end_value = self.eval(end, env)?;
                let start_int = self
                    .require_int(start_value, start.span)
                    .map_err(Signal::Error)?;
                let end_int = self
                    .require_int(end_value, end.span)
                    .map_err(Signal::Error)?;
                let (step_int, step_span) = match step {
                    Some(expr) => {
                        let value = self.eval(expr, env)?;
                        (
                            self.require_int(value, expr.span).map_err(Signal::Error)?,
                            expr.span,
                        )
                    }
                    None => (1, expr.span),
                };
                if step_int == 0 {
                    return Err(Signal::Error(runtime_error(
                        codes::RANGE,
                        "range step cannot be zero",
                        step_span,
                    )));
                }
                Ok(Value::Range(RangeVal {
                    start: start_int,
                    end: end_int,
                    step: step_int.unsigned_abs(),
                    ascending: step_int > 0,
                }))
            }
            ExprKind::Pipe {
                source,
                stage,
                filter,
            } => {
                let source = self.eval(source, env)?;
                let stage = self.eval(stage, env)?;
                self.pipe(source, stage, *filter, expr.span)
                    .map_err(Signal::Error)
            }
            ExprKind::Call { callee, args } => {
                let callee = self.eval(callee, env)?;
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(arg, env)?);
                }
                self.call_value(&callee, values, expr.span)
                    .map_err(Signal::Error)
            }
            ExprKind::Index { base, index } => {
                let base = self.eval(base, env)?;
                let index = self.eval(index, env)?;
                self.index_value(base, index, expr.span)
                    .map_err(Signal::Error)
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let cond_value = self.eval(cond, env)?;
                let cond_bool = self
                    .require_bool(cond_value, cond.span)
                    .map_err(Signal::Error)?;
                if cond_bool {
                    self.exec_block(then_block, env, true)
                } else {
                    self.exec_block(else_block, env, true)
                }
            }
            ExprKind::Block(block) => self.exec_block(block, env, true),
            ExprKind::Reduction { op, operand } => {
                let value = self.eval(operand, env)?;
                self.reduce(*op, value, expr.span).map_err(Signal::Error)
            }
        }
    }

    // -- calls -------------------------------------------------------------

    pub fn call_value(
        &mut self,
        func: &Value,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.tick(span)?;
        match func {
            Value::Func(closure) => {
                if args.len() != closure.params.len() {
                    return Err(runtime_error(
                        codes::ARITY,
                        format!(
                            "function expects {} argument(s), got {}",
                            closure.params.len(),
                            args.len()
                        ),
                        span,
                    ));
                }
                if self.call_depth >= self.max_call_depth {
                    return Err(runtime_error(
                        codes::DEPTH,
                        "maximum call depth exceeded",
                        span,
                    ));
                }
                let captured = closure.env.borrow().clone();
                let Some(captured) = captured else {
                    return Err(runtime_error(
                        codes::INTERNAL,
                        "closure environment was released",
                        span,
                    ));
                };
                let call_env = env_child(&captured);
                for (name, value) in closure.params.iter().zip(args) {
                    declare(&call_env, name, value, false);
                }
                self.call_depth += 1;
                // Nested closures created in this body inherit the source
                // of the function that creates them, not the caller entry.
                let saved_source = self.current_source.clone();
                if let Some(source) = &closure.source {
                    self.current_source = Some(source.clone());
                }
                let result = match &closure.body {
                    FuncBody::Expr(expr) => self.eval(expr, &call_env),
                    FuncBody::Block(block) => self.exec_block(block, &call_env, true),
                };
                self.current_source = saved_source;
                self.call_depth -= 1;
                match result {
                    Ok(value) => Ok(value),
                    Err(Signal::Return(value)) => Ok(value),
                    Err(Signal::Error(diagnostic)) => Err(diagnostic
                        .with_origin(closure.source.as_ref().map(|source| source.to_string()))),
                    Err(Signal::Break) | Err(Signal::Continue) => Err(runtime_error(
                        codes::BREAK,
                        "`break`/`continue` escaped a function",
                        span,
                    )),
                }
            }
            Value::Native(def) => {
                if args.len() < def.min_arity
                    || def.max_arity.map(|max| args.len() > max).unwrap_or(false)
                {
                    return Err(runtime_error(
                        codes::ARITY,
                        format!("`{}` called with {} argument(s)", def.name, args.len()),
                        span,
                    ));
                }
                (def.func)(self, &args, span).map_err(|diagnostic| diagnostic.localize(span))
            }
            other => Err(runtime_error(
                codes::TYPE,
                format!("value of type {} is not callable", other.type_name()),
                span,
            )),
        }
    }

    // -- pipes and higher-order helpers ------------------------------------

    fn pipe(
        &mut self,
        source: Value,
        stage: Value,
        filter: bool,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match &source {
            Value::List(obj) => {
                let items = list_snapshot(obj);
                let mut out = Vec::new();
                for item in items {
                    let result = self.call_value(&stage, vec![item.clone()], span)?;
                    if filter {
                        if self.require_bool(result, span)? {
                            out.push(item);
                        }
                    } else {
                        out.push(result);
                    }
                }
                Ok(self.alloc_list(out))
            }
            Value::Range(_) | Value::Seq(_) => {
                let kind = if filter {
                    SeqKind::Filter {
                        source,
                        func: stage,
                    }
                } else {
                    SeqKind::Map {
                        source,
                        func: stage,
                    }
                };
                Ok(self.alloc_seq(kind, span))
            }
            Value::Stream(_) => Ok(self.stream_map(source.clone(), stage, filter, span)),
            other => Err(runtime_error(
                codes::TYPE,
                format!("pipe on a scalar value of type {}", other.type_name()),
                span,
            )),
        }
    }

    // -- unary, binary and reductions --------------------------------------

    fn unary(&mut self, op: UnaryOp, value: Value, span: Span) -> Result<Value, Diagnostic> {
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

    fn scalar_unary(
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

    fn binary(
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

    fn apply_scalar(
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

    fn vectorize(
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

    fn known_len(&self, value: &Value) -> Option<u128> {
        match value {
            Value::List(obj) => Some(obj.items.borrow().len() as u128),
            Value::Range(range) => Some(range.len_u128()),
            _ => None,
        }
    }

    fn scalar_arith(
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

    fn scalar_compare(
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
                    if work % 256 == 0 {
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

    fn reduce(&mut self, op: ReduceOp, value: Value, span: Span) -> Result<Value, Diagnostic> {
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

    fn equal(&mut self, left: &Value, right: &Value, span: Span) -> Result<bool, Diagnostic> {
        let mut seen = Vec::new();
        self.equal_inner(left, right, span, &mut seen, 0)
    }

    fn equal_inner(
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
                let left_entries = a.entries.borrow().clone();
                let right_entries = b.entries.borrow().clone();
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
                guard_mutation(obj.iterating.get() > 0, span)?;
                obj.items.borrow_mut().push(item);
                Ok(list.clone())
            }
            other => Err(type_error(span, "a list", other.type_name())),
        }
    }

    fn membership(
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
                    let items = obj.items.borrow();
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
                            Ok(Value::str(c.to_string()))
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
                    Ok(Value::str(out))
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

    fn assign_index(
        &mut self,
        base: Value,
        index: Value,
        value: Value,
        span: Span,
    ) -> Result<(), Diagnostic> {
        match &base {
            Value::List(obj) => {
                guard_mutation(obj.iterating.get() > 0, span)?;
                match index {
                    Value::Int(i) => {
                        let mut items = obj.items.borrow_mut();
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
                guard_mutation(obj.iterating.get() > 0, span)?;
                self.validate_key(&index, span)?;
                let entries = obj.entries.borrow().clone();
                let mut position = None;
                for (i, (key, _)) in entries.iter().enumerate() {
                    if key_identical(&index, key) {
                        position = Some(i);
                        break;
                    }
                }
                match position {
                    Some(i) => {
                        obj.entries.borrow_mut()[i].1 = value;
                    }
                    None => obj.entries.borrow_mut().push((index, value)),
                }
                Ok(())
            }
            other => Err(type_error(span, "a mutable collection", other.type_name())),
        }
    }

    pub fn dict_lookup(&self, dict: &DictObj, key: &Value) -> Option<Value> {
        let entries = dict.entries.borrow();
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

    fn validate_key(&self, key: &Value, span: Span) -> Result<(), Diagnostic> {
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

    fn require_bool(&self, value: Value, span: Span) -> Result<bool, Diagnostic> {
        match value {
            Value::Bool(b) => Ok(b),
            other => Err(type_error(span, "a bool", other.type_name())),
        }
    }

    fn require_int(&self, value: Value, span: Span) -> Result<i64, Diagnostic> {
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
        let len = obj.items.borrow().len();
        self.check_memory_hint(len.saturating_mul(std::mem::size_of::<Value>()), span)?;
        let mut out: Vec<Value> = Vec::new();
        out.try_reserve_exact(len).map_err(|_| {
            runtime_error(codes::MEMORY, "cannot allocate a collection snapshot", span)
        })?;
        let mut index = 0usize;
        loop {
            let item = {
                let items = obj.items.borrow();
                items.get(index).cloned()
            };
            let Some(item) = item else {
                break;
            };
            out.push(item);
            index += 1;
            if index % 256 == 0 {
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
            if pairs.len() % 256 == 0 {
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
    fn merge_sort(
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
                    if copied % 256 == 0 {
                        self.checkpoint(span)?;
                    }
                }
                while j < end {
                    buffer[k] = items[j].clone();
                    j += 1;
                    k += 1;
                    copied += 1;
                    if copied % 256 == 0 {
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
    fn wrap_as_stream(&mut self, value: Value, span: Span) -> Result<Value, Diagnostic> {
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
            let snapshot = obj.entries.borrow().clone();
            let mut position = None;
            for (i, (candidate, _)) in snapshot.iter().enumerate() {
                if key_identical(&key, candidate) {
                    position = Some(i);
                    break;
                }
            }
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

    fn alloc_closure(&mut self, closure: Closure) -> Value {
        let rc = Rc::new(closure);
        self.arena.register(&rc);
        Value::Func(rc)
    }

    // -- iteration ---------------------------------------------------------

    pub fn iterate(&mut self, value: &Value) -> Result<Iter, Diagnostic> {
        self.make_iter(value)
    }

    fn make_iter(&mut self, value: &Value) -> Result<Iter, Diagnostic> {
        let inner = match value {
            Value::List(obj) => {
                obj.iterating.set(obj.iterating.get() + 1);
                IterInner::List {
                    obj: obj.clone(),
                    index: 0,
                }
            }
            Value::Dict(obj) => {
                obj.iterating.set(obj.iterating.get() + 1);
                IterInner::Dict {
                    obj: obj.clone(),
                    index: 0,
                }
            }
            Value::Range(range) => IterInner::Range {
                current: range.start,
                remaining: range.len_u128(),
                step: range.step,
                ascending: range.ascending,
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
                let item = obj.items.borrow().get(*index).cloned();
                match item {
                    Some(item) => {
                        *index += 1;
                        Ok(Some(item))
                    }
                    None => Ok(None),
                }
            }
            IterInner::Dict { obj, index } => {
                let item = obj.entries.borrow().get(*index).map(|(key, _)| key.clone());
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
                        Ok(Some(Value::str(c.to_string())))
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

    fn stream_next(&mut self, core: &Rc<StreamCore>) -> Result<Option<Value>, Diagnostic> {
        if core.failed.get() {
            return Err(stream_closed_error(core.span));
        }
        self.tick(core.span)?;
        match self.stream_next_inner(core) {
            Ok(Some(value)) => Ok(Some(value)),
            Ok(None) => {
                // Exhausted: release the source chain.
                if let Ok(mut kind) = core.kind.try_borrow_mut() {
                    *kind = StreamKind::Closed;
                }
                Ok(None)
            }
            Err(diagnostic) => {
                // Any error poisons the derived stream and releases its
                // resources; later pulls are E_STREAM_CLOSED. Never
                // overwrite an existing span.
                core.failed.set(true);
                if let Ok(mut kind) = core.kind.try_borrow_mut() {
                    *kind = StreamKind::Closed;
                }
                Err(diagnostic.localize(core.span))
            }
        }
    }

    fn stream_next_inner(&mut self, core: &Rc<StreamCore>) -> Result<Option<Value>, Diagnostic> {
        match stream_plan(core) {
            PullPlan::Done => Ok(None),
            PullPlan::Host => self.stream_next_host(core),
            PullPlan::Map { source, func } => match self.next_stream_value(&source)? {
                Some(value) => self.call_value(&func, vec![value], core.span).map(Some),
                None => Ok(None),
            },
            PullPlan::Filter { source, func } => loop {
                let Some(value) = self.next_stream_value(&source)? else {
                    return Ok(None);
                };
                match self.call_value(&func, vec![value.clone()], core.span)? {
                    Value::Bool(true) => return Ok(Some(value)),
                    Value::Bool(false) => {}
                    other => {
                        return Err(type_error(core.span, "a bool", other.type_name()));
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
                            let items = self.snapshot_budgeted(&obj, core.span)?;
                            if let Ok(mut kind) = core.kind.try_borrow_mut() {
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
                            core.span,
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
                        core.span,
                    )),
                }
            }
            PullPlan::Enumerate { source, index } => match self.next_stream_value(&source)? {
                Some(item) => {
                    if index > i64::MAX as i128 {
                        Err(runtime_error(
                            codes::OVERFLOW,
                            "enumerate index overflow",
                            core.span,
                        ))
                    } else {
                        Ok(Some(self.alloc_list(vec![Value::Int(index as i64), item])))
                    }
                }
                None => Ok(None),
            },
            PullPlan::Iter => {
                if core.pulling.replace(true) {
                    return Err(runtime_error(
                        codes::REENTRANT,
                        "stream is already being pulled",
                        core.span,
                    ));
                }
                let mut taken = {
                    let mut kind = core.kind.borrow_mut();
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
                    if let Ok(mut kind) = core.kind.try_borrow_mut() {
                        if let StreamKind::Iter { iter } = &mut *kind {
                            *iter = taken;
                        }
                    }
                }
                core.pulling.set(false);
                result
            }
        }
    }

    fn next_stream_value(&mut self, value: &Value) -> Result<Option<Value>, Diagnostic> {
        match value {
            Value::Stream(core) => self.stream_next(core),
            other => Err(type_error(
                Span::default(),
                "a stream in a stream chain",
                other.type_name(),
            )),
        }
    }

    fn stream_next_host(&mut self, core: &Rc<StreamCore>) -> Result<Option<Value>, Diagnostic> {
        if core.pulling.replace(true) {
            return Err(runtime_error(
                codes::REENTRANT,
                "stream is already being pulled",
                core.span,
            ));
        }
        let kind = core.kind.replace(StreamKind::Closed);
        let result = match kind {
            StreamKind::Host(mut source) => match source.next_line() {
                Ok(Some(line)) => {
                    core.kind.replace(StreamKind::Host(source));
                    Ok(Some(Value::str(line)))
                }
                Ok(None) => Ok(None),
                Err(diagnostic) => {
                    core.failed.set(true);
                    Err(diagnostic.localize(core.span))
                }
            },
            other => {
                core.kind.replace(other);
                Err(runtime_error(
                    codes::INTERNAL,
                    "stream chain is inconsistent",
                    core.span,
                ))
            }
        };
        core.pulling.set(false);
        result
    }

    fn seq_state_init(&mut self, iter: &mut Iter) -> Result<(), Diagnostic> {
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
    fn host_value_inner(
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
                    let entries = obj.entries.borrow().clone();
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
                start: range.start,
                end: range.end,
                step: range.step,
                ascending: range.ascending,
            },
            Value::Seq(_) | Value::Stream(_) | Value::Func(_) | Value::Native(_) => {
                HostValue::Opaque(value.type_name())
            }
        })
    }

    fn format_inner(
        &mut self,
        value: &Value,
        seen: &mut Vec<usize>,
        nested: bool,
        depth: usize,
    ) -> Result<String, Diagnostic> {
        if depth > MAX_VALUE_DEPTH {
            return Err(runtime_error(
                codes::DEPTH,
                "value nesting is too deep",
                Span::default(),
            ));
        }
        Ok(match value {
            Value::None => "none".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => format_float(*f),
            Value::Str(text) => {
                if nested {
                    quote_string(&text.text)
                } else {
                    text.text.clone()
                }
            }
            Value::List(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if seen.contains(&id) {
                    return Ok("[...]".to_string());
                }
                seen.push(id);
                let items = list_snapshot(obj);
                let mut parts = Vec::with_capacity(items.len());
                for item in &items {
                    parts.push(self.format_inner(item, seen, true, depth + 1)?);
                }
                seen.pop();
                format!("[{}]", parts.join(", "))
            }
            Value::Dict(obj) => {
                let id = Rc::as_ptr(obj) as usize;
                if seen.contains(&id) {
                    return Ok("{...}".to_string());
                }
                seen.push(id);
                let entries = obj.entries.borrow().clone();
                let mut parts = Vec::with_capacity(entries.len());
                for (key, item) in &entries {
                    parts.push(format!(
                        "{}: {}",
                        self.format_inner(key, seen, true, depth + 1)?,
                        self.format_inner(item, seen, true, depth + 1)?
                    ));
                }
                seen.pop();
                format!("{{{}}}", parts.join(", "))
            }
            Value::Range(range) => range.display(),
            Value::Stream(_) => "<stream>".to_string(),
            Value::Seq(seq) => {
                let id = Rc::as_ptr(seq) as usize;
                if seen.contains(&id) {
                    return Ok("[...]".to_string());
                }
                seen.push(id);
                let mut iter = self.make_iter(value)?;
                let mut parts = Vec::new();
                while let Some(item) = self.next_item(&mut iter)? {
                    parts.push(self.format_inner(&item, seen, true, depth + 1)?);
                }
                seen.pop();
                format!("[{}]", parts.join(", "))
            }
            Value::Func(_) | Value::Native(_) => "<func>".to_string(),
        })
    }

    fn error_value(&mut self, diagnostic: &Diagnostic) -> Value {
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

// ---------------------------------------------------------------------------
// Environments
// ---------------------------------------------------------------------------

fn new_env(parent: Option<EnvRef>) -> EnvRef {
    Rc::new(RefCell::new(EnvData {
        vars: HashMap::new(),
        parent,
    }))
}

fn env_child(parent: &EnvRef) -> EnvRef {
    new_env(Some(parent.clone()))
}

fn declare(env: &EnvRef, name: &str, value: Value, is_const: bool) {
    env.borrow_mut()
        .vars
        .insert(name.to_string(), Binding { value, is_const });
}

fn lookup(env: &EnvRef, name: &str) -> Option<Value> {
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

fn assign_var(env: &EnvRef, name: &str, value: Value, span: Span) -> Result<(), Diagnostic> {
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

fn quote_string(text: &str) -> String {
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

fn list_snapshot(obj: &ListObj) -> Vec<Value> {
    obj.items.borrow().clone()
}

fn slice_indices(range: &RangeVal, len: usize, span: Span) -> Result<Vec<usize>, Diagnostic> {
    // v1 rule (spec §8): slice bounds are non-negative. Negative bounds
    // count from the end only after a dedicated slice specification.
    if range.start < 0 || range.end < 0 {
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
    let step = range.step as i128;
    let end = range.end as i128;
    let mut current = range.start as i128;
    if range.ascending {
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

enum PullPlan {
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
fn stream_plan(core: &StreamCore) -> PullPlan {
    let mut kind = core.kind.borrow_mut();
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

fn stream_closed_error(span: Span) -> Diagnostic {
    runtime_error(
        codes::STREAM_CLOSED,
        "stream is closed after an error",
        span,
    )
}

/// Type-first key identity used by dictionaries, `in` and `group_by`.
fn key_identical(left: &Value, right: &Value) -> bool {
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

fn guard_mutation(iterating: bool, span: Span) -> Result<(), Diagnostic> {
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

fn overflow_error(span: Span) -> Diagnostic {
    runtime_error(codes::OVERFLOW, "integer overflow", span)
}

fn divzero_error(span: Span, what: &str) -> Diagnostic {
    runtime_error(codes::DIVZERO, format!("{what} by zero"), span)
}

fn length_error(span: Span, left: u128, right: u128) -> Diagnostic {
    runtime_error(
        codes::LENGTH,
        format!("length mismatch: {left} and {right}"),
        span,
    )
}

fn index_error(span: Span, index: i64, len: u128) -> Diagnostic {
    Diagnostic::runtime(
        codes::INDEX,
        format!("index {index} out of bounds for length {len}"),
        span,
    )
    .recoverable()
}

/// Resolves a possibly negative index against a materialized length.
fn resolve_index(index: i64, len: usize) -> Option<usize> {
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
fn resolve_range_index(index: i64, len: u128) -> Option<u128> {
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

fn int_arith(op: BinOp, a: i64, b: i64, span: Span) -> Result<Value, Diagnostic> {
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
fn int_pow(base: i64, exponent: i64, span: Span) -> Result<Value, Diagnostic> {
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
fn float_pow_int_exponent(base: f64, exponent: i64, span: Span) -> Result<Value, Diagnostic> {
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

fn float_arith(op: BinOp, a: f64, b: f64, span: Span) -> Result<Value, Diagnostic> {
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
fn cmp_int_float(i: i64, f: f64) -> Option<Ordering> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_length_and_index_are_extreme_safe() {
        let billion = RangeVal {
            start: 1,
            end: 1_000_000_000,
            step: 1,
            ascending: true,
        };
        assert_eq!(billion.len_u128(), 1_000_000_000);
        assert_eq!(billion.get(500), Some(501));

        let full = RangeVal {
            start: i64::MIN,
            end: i64::MAX,
            step: 1,
            ascending: true,
        };
        assert_eq!(full.len_u128(), 1u128 << 64);
        assert_eq!(full.get(i64::MAX), Some(-1));
        assert_eq!(full.last(), Some(i64::MAX));

        let descending = RangeVal {
            start: 10,
            end: 1,
            step: 2,
            ascending: false,
        };
        assert_eq!(descending.len_u128(), 5);
        assert_eq!(descending.get(4), Some(2));
        assert_eq!(descending.reversed().get(0), Some(2));
    }

    #[test]
    fn int_float_comparison_is_exact() {
        assert_eq!(
            cmp_int_float(i64::MAX, 9_223_372_036_854_775_808.0),
            Some(Ordering::Less)
        );
        assert_eq!(
            cmp_int_float(i64::MIN, -9_223_372_036_854_775_808.0),
            Some(Ordering::Equal)
        );
        assert_eq!(cmp_int_float(1, 1.0), Some(Ordering::Equal));
        assert_eq!(cmp_int_float(1, 1.5), Some(Ordering::Less));
        assert_eq!(cmp_int_float(2, 1.5), Some(Ordering::Greater));
        assert_eq!(cmp_int_float(0, f64::NAN), None);
    }

    #[test]
    fn integer_overflow_never_wraps() {
        assert!(int_arith(BinOp::Add, i64::MAX, 1, Span::default()).is_err());
        assert!(int_arith(BinOp::FloorDiv, i64::MIN, -1, Span::default()).is_err());
        let zero = int_arith(BinOp::Mod, i64::MIN, -1, Span::default()).unwrap();
        assert!(matches!(zero, Value::Int(0)));
        let floored = int_arith(BinOp::FloorDiv, -7, 2, Span::default()).unwrap();
        assert!(matches!(floored, Value::Int(-4)));
        let modulo = int_arith(BinOp::Mod, -7, 2, Span::default()).unwrap();
        assert!(matches!(modulo, Value::Int(1)));
        let signed = int_arith(BinOp::Mod, 7, -2, Span::default()).unwrap();
        assert!(matches!(signed, Value::Int(-1)));
    }

    #[test]
    fn arena_reuses_dead_slots() {
        let mut engine = Engine::new();
        {
            let first = engine.alloc_list(vec![]);
            drop(first);
        }
        let _second = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_slots(), 1);
        assert_eq!(engine.arena_allocations(), 2);
    }

    #[test]
    fn teardown_breaks_collection_cycles() {
        let mut engine = Engine::new();
        let list = engine.alloc_list(vec![]);
        let weak = match &list {
            Value::List(obj) => {
                obj.items.borrow_mut().push(list.clone());
                Rc::downgrade(obj)
            }
            _ => unreachable!(),
        };
        drop(list);
        assert!(weak.upgrade().is_some(), "cycle keeps the object alive");
        engine.teardown();
        assert!(weak.upgrade().is_none(), "teardown must break the cycle");
        assert_eq!(engine.arena_live_objects(), 0);
    }

    #[test]
    fn excessive_recursion_is_an_error_not_a_crash() {
        // Debug-build frames are large; the guard is checked on a generous
        // stack so the test exercises E_DEPTH rather than the OS stack.
        let code = std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                let err = engine
                    .run("f(n)=if n==0 {0} else {f(n-1)}; >f(1000)")
                    .unwrap_err();
                err.code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }
}

#[cfg(test)]
mod lot1_bis_tests {
    use super::*;

    fn run_lines(source: &str) -> Vec<String> {
        let mut engine = Engine::new();
        engine.run(source).unwrap();
        engine.emitted_lines()
    }

    fn run_error(source: &str) -> Diagnostic {
        let mut engine = Engine::new();
        engine.run(source).unwrap_err()
    }

    #[test]
    fn integer_power_semantics_at_limits() {
        assert_eq!(
            run_lines(">1^4294967296, 0^4294967296, (-1)^4294967297"),
            vec!["1 0 -1"]
        );
        assert_eq!(
            run_lines(">1^9223372036854775807, 0^9223372036854775807, (-1)^9223372036854775807, (-1)^9223372036854775806"),
            vec!["1 0 -1 1"]
        );
        assert_eq!(run_lines(">0^0, 1^0, (-1)^0"), vec!["1 1 1"]);
        assert_eq!(run_lines(">(-2)^63"), vec!["-9223372036854775808"]);
        assert_eq!(run_lines(">2^-2, (-2)^-1"), vec!["0.25 -0.5"]);
        assert_eq!(run_error(">2^64").code, codes::OVERFLOW);
        assert_eq!(run_error(">2^4294967296").code, codes::OVERFLOW);
        assert_eq!(run_error(">(-2)^64").code, codes::OVERFLOW);
        assert_eq!(run_error(">0^-1").code, codes::DIVZERO);
    }

    #[test]
    fn negative_indexing_for_lists_ranges_and_strings() {
        assert_eq!(
            run_lines(">[1,2,3][-1], [1,2,3][-2], [1,2,3][-3]"),
            vec!["3 2 1"]
        );
        assert_eq!(
            run_lines(">(1..10)[-1], (10..2..-2)[-1], \"abc\"[-1]"),
            vec!["10 2 c"]
        );
        assert_eq!(
            run_lines(">(-9223372036854775808..9223372036854775807)[-1]"),
            vec!["9223372036854775807"]
        );
        assert_eq!(run_error(">[][-1]").code, codes::INDEX);
        assert_eq!(run_error(">[1,2,3][-4]").code, codes::INDEX);
        assert_eq!(
            run_error(">[1,2,3][-9223372036854775808]").code,
            codes::INDEX
        );
        assert_eq!(
            run_error(">(1..10)[-9223372036854775808]").code,
            codes::INDEX
        );
        assert_eq!(
            run_error(">(1..10)[9223372036854775807]").code,
            codes::INDEX
        );
    }

    #[test]
    fn negative_index_assignment_and_slice_rule() {
        assert_eq!(run_lines("a=[1,2,3]; a[-1]=9; >a"), vec!["[1, 2, 9]"]);
        assert_eq!(run_error("a=[1,2,3]; a[-4]=0").code, codes::INDEX);
        assert_eq!(run_error(">[1,2,3][0..-1]").code, codes::RANGE);
    }

    #[test]
    fn negative_index_on_lazy_seq_never_materializes() {
        assert_eq!(run_error("s=1..5|(_*2); >s[-1]").code, codes::INDEX);
        assert_eq!(run_lines("s=1..5|(_*2); >s[2]"), vec!["6"]);
    }

    #[test]
    fn range_extremes_are_safe() {
        assert_eq!(
            run_lines(">(-9223372036854775808..9223372036854775807)[-1]"),
            vec!["9223372036854775807"]
        );
        assert_eq!(
            run_lines(">(9223372036854775807..-9223372036854775808..-1)[0], (9223372036854775807..-9223372036854775808..-1)[-1]"),
            vec!["9223372036854775807 -9223372036854775808"]
        );
    }

    #[test]
    fn arena_accounting_matches_guarantees() {
        let mut engine = Engine::new();
        let baseline = engine.arena_allocations();
        let first = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_allocations(), baseline + 1);
        assert_eq!(engine.arena_live_objects(), 1);
        drop(first);
        assert_eq!(engine.arena_live_objects(), 0);
        let second = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_slots(), 1, "dead slot is reused");
        assert_eq!(engine.arena_live_objects(), 1);
        drop(second);
        let _third = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_slots(), 1);
    }

    #[test]
    fn depth_guard_is_effective_on_a_small_stack() {
        let code = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                engine.set_max_call_depth(8);
                engine
                    .run("f(n)=if n==0 {0} else {f(n-1)}; >f(100)")
                    .unwrap_err()
                    .code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }

    #[test]
    fn mutual_recursion_is_bounded() {
        let code = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                engine.set_max_call_depth(8);
                engine
                    .run("even(n)=if n==0 {true} else {odd(n-1)}; odd(n)=if n==0 {false} else {even(n-1)}; >even(100)")
                    .unwrap_err()
                    .code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }

    #[test]
    fn nested_functions_count_towards_the_depth() {
        let code = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                engine.set_max_call_depth(8);
                engine
                    .run("outer(n)={ inner(m)=if m==0 {0} else {inner(m-1)}; inner(n) }; >outer(100)")
                    .unwrap_err()
                    .code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }
}

#[cfg(test)]
mod bug04_tests {
    use super::*;

    fn run_lines(source: &str) -> Vec<String> {
        let mut engine = Engine::new();
        engine.run(source).unwrap();
        engine.emitted_lines()
    }

    fn run_error(source: &str) -> Diagnostic {
        let mut engine = Engine::new();
        engine.run(source).unwrap_err()
    }

    #[test]
    fn negative_exponent_parity_is_exact() {
        // Reproduced cases: parity was lost beyond 2^53.
        assert_eq!(run_lines(">(-1)^-9007199254740993"), vec!["-1.0"]);
        assert_eq!(run_lines(">(-1)^-9223372036854775807"), vec!["-1.0"]);
        assert_eq!(run_lines(">(-2)^-9007199254740993"), vec!["-0.0"]);

        // Boundaries around 2^53 (odd / even / odd) and i64 extremes.
        assert_eq!(
            run_lines(">(-1)^-9007199254740991, (-1)^-9007199254740992, (-1)^-9007199254740994"),
            vec!["-1.0 1.0 1.0"]
        );
        assert_eq!(
            run_lines(">(-1)^9223372036854775807, (-1)^9223372036854775806"),
            vec!["-1 1"]
        );
        assert_eq!(
            run_lines(">(-1)^-9223372036854775808, (-1)^-9223372036854775806"),
            vec!["1.0 1.0"]
        );
        assert_eq!(run_lines(">(-2)^-9007199254740991"), vec!["-0.0"]);
        assert_eq!(run_lines(">(-2)^-9007199254740992"), vec!["0.0"]);
        assert_eq!(run_lines(">(-2)^-9223372036854775808"), vec!["0.0"]);
    }

    #[test]
    fn float_base_with_integer_exponent_keeps_parity() {
        assert_eq!(run_lines(">(-1.0)^-9007199254740993"), vec!["-1.0"]);
        assert_eq!(run_lines(">(-1.0)^-9007199254740992"), vec!["1.0"]);
        assert_eq!(run_lines(">(-2.0)^-9007199254740993"), vec!["-0.0"]);
        assert_eq!(run_lines(">(-2.0)^-9007199254740992"), vec!["0.0"]);
        assert_eq!(run_lines(">(-0.5)^9007199254740993"), vec!["-0.0"]);
        assert_eq!(run_lines(">(-0.5)^9007199254740992"), vec!["0.0"]);
        assert_eq!(run_lines(">(-2.0)^-9223372036854775808"), vec!["0.0"]);
        assert_eq!(run_lines(">2.0^-2, 2.0^3"), vec!["0.25 8.0"]);
    }

    #[test]
    fn power_base_rules_at_extremes() {
        assert_eq!(
            run_lines(">0^0, 0^9223372036854775807, 1^-9223372036854775808, (-1)^0"),
            vec!["1 0 1.0 1"]
        );
        assert_eq!(run_error(">0^-9223372036854775808").code, codes::DIVZERO);
        assert_eq!(run_error(">0.0^-9223372036854775808").code, codes::DIVZERO);
        // i64::MIN as base and exponent must not overflow while handling.
        assert_eq!(
            run_lines(">(-9223372036854775808)^-9223372036854775808"),
            vec!["0.0"]
        );
        assert_eq!(
            run_lines(">(-9223372036854775807)^-9223372036854775807"),
            vec!["-0.0"]
        );
    }
}

#[cfg(test)]
mod lot2_core_tests {
    use super::*;
    use crate::host::Capability;
    use std::cell::Cell;

    struct FakeLines {
        lines: Vec<Result<String, &'static str>>,
        index: usize,
        pulls: Rc<Cell<usize>>,
        dropped: Rc<Cell<bool>>,
    }

    impl LineSource for FakeLines {
        fn next_line(&mut self) -> Result<Option<String>, Diagnostic> {
            self.pulls.set(self.pulls.get() + 1);
            match self.lines.get(self.index) {
                None => Ok(None),
                Some(Ok(line)) => {
                    let line = line.clone();
                    self.index += 1;
                    Ok(Some(line))
                }
                Some(Err(code)) => {
                    self.index += 1;
                    let diagnostic = runtime_error(code, "fake source error", Span::default());
                    if *code == codes::IO {
                        Err(diagnostic.recoverable())
                    } else {
                        Err(diagnostic)
                    }
                }
            }
        }
    }

    impl Drop for FakeLines {
        fn drop(&mut self) {
            self.dropped.set(true);
        }
    }

    fn fake(
        lines: Vec<Result<String, &'static str>>,
        pulls: &Rc<Cell<usize>>,
        dropped: &Rc<Cell<bool>>,
    ) -> Box<dyn LineSource> {
        Box::new(FakeLines {
            lines,
            index: 0,
            pulls: pulls.clone(),
            dropped: dropped.clone(),
        })
    }

    #[test]
    fn stream_is_a_one_shot_shared_handle() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(
                vec![Ok("a".to_string()), Ok("b".to_string())],
                &pulls,
                &dropped,
            ),
            Span::default(),
        );
        let mut first = engine.iterate(&stream).unwrap();
        let value = engine.next_item(&mut first).unwrap().unwrap();
        assert_eq!(engine.format_value(&value).unwrap(), "a");
        drop(first);
        let mut second = engine.iterate(&stream).unwrap();
        let value = engine.next_item(&mut second).unwrap().unwrap();
        assert_eq!(engine.format_value(&value).unwrap(), "b");
        assert_eq!(pulls.get(), 2);
    }

    #[test]
    fn take_zero_pulls_nothing() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Ok("a".to_string())], &pulls, &dropped),
            Span::default(),
        );
        let zero = engine.stream_take(stream.clone(), 0, Span::default());
        let mut iter = engine.iterate(&zero).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_none());
        assert_eq!(pulls.get(), 0);
        let mut iter = engine.iterate(&stream).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_some());
        assert_eq!(pulls.get(), 1);
    }

    #[test]
    fn dropping_the_last_reference_closes_the_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        {
            let stream = engine.make_line_stream(
                fake(vec![Ok("a".to_string())], &pulls, &dropped),
                Span::default(),
            );
            let mut iter = engine.iterate(&stream).unwrap();
            engine.next_item(&mut iter).unwrap();
        }
        assert!(dropped.get(), "source must close with its last reference");
    }

    #[test]
    fn stream_error_closes_and_poisons_further_pulls() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        let mut iter = engine.iterate(&stream).unwrap();
        let error = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert!(dropped.get(), "source must close on error");
        let second = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(second.code, codes::STREAM_CLOSED);
    }

    #[test]
    fn capabilities_never_bypass_the_host() {
        let mut engine = Engine::new();
        let error = engine.host_read_file("x", Span::default()).unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY);
        engine.grant_capability(Capability::FsRead);
        let error = engine.host_read_file("x", Span::default()).unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY);
    }

    #[test]
    fn deferred_capability_error_is_not_recovered() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::CAPABILITY)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run(">+/s ?? 0").unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY);

        let mut engine = Engine::new();
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        engine.run(">+/s ?? 0").unwrap();
        assert_eq!(engine.emitted_lines(), vec!["0"]);
    }

    #[test]
    fn json_diagnostics_escape_and_match_text_positions() {
        let message = "quote \" backslash \\ newline\n tab\t control \u{1} unicode é";
        let diagnostic = Diagnostic::syntax(codes::SYNTAX, message, Span::new(2, 4))
            .with_suggestion("try \\ this \"now\"");
        let source = "éabc";
        let json = diagnostic.render_json(source);
        assert!(json.contains("\\\""), "{json}");
        assert!(json.contains("\\\\"), "{json}");
        assert!(json.contains("\\n"), "{json}");
        assert!(json.contains("\\t"), "{json}");
        assert!(json.contains("\\u0001"), "{json}");
        assert!(json.contains('é'), "{json}");
        assert!(json.contains("\"line\":1"), "{json}");
        assert!(json.contains("\"column\":2"), "{json}");
        assert!(json.contains("\"start\":2"), "{json}");
        assert!(json.contains("\"end\":4"), "{json}");
        assert!(diagnostic.render(source).contains("--> 1:2"));
    }
    #[test]
    fn derived_stream_error_closes_the_chain_but_not_an_aliased_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(
                vec![Ok("a".to_string()), Ok("b".to_string())],
                &pulls,
                &dropped,
            ),
            Span::default(),
        );
        let derived = engine.stream_map(stream.clone(), Value::Int(1), false, Span::default());
        let mut iter = engine.iterate(&derived).unwrap();
        let error = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(error.code, codes::TYPE);
        let closed = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(closed.code, codes::STREAM_CLOSED);
        // The source is still referenced by `stream` and keeps its position.
        let mut source_iter = engine.iterate(&stream).unwrap();
        let next = engine.next_item(&mut source_iter).unwrap().unwrap();
        assert_eq!(engine.format_value(&next).unwrap(), "b");
        assert!(!dropped.get());
    }

    #[test]
    fn derived_stream_exhaustion_releases_the_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(fake(Vec::new(), &pulls, &dropped), Span::default());
        let derived = engine.stream_map(stream, Value::Int(1), false, Span::default());
        let mut iter = engine.iterate(&derived).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_none());
        assert!(
            dropped.get(),
            "exhausted derived stream releases its source"
        );
    }

    #[test]
    fn derived_stream_error_releases_an_unaliased_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        let derived = engine.stream_map(stream, Value::Int(1), false, Span::default());
        let mut iter = engine.iterate(&derived).unwrap();
        assert!(engine.next_item(&mut iter).is_err());
        assert!(dropped.get(), "errored derived stream releases its source");
    }

    fn consume_native(
        engine: &mut Engine,
        args: &[Value],
        _span: Span,
    ) -> Result<Value, Diagnostic> {
        let mut iter = engine.iterate(&args[0])?;
        engine.next_item(&mut iter)?;
        Ok(Value::None)
    }

    #[test]
    fn deferred_host_error_uses_the_consuming_call_span() {
        let mut engine = Engine::new();
        engine.register_native("consume", 1, Some(1), consume_native);
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run(">consume(s)").unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert_eq!(error.span.start, 1, "span of the consuming call");
        assert!(error.span.end > error.span.start);
    }
    #[test]
    fn loop_and_reduction_localize_deferred_errors() {
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));

        let mut engine = Engine::new();
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run("i:s { >i }").unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert_eq!(error.span.start, 2, "span of the iteration source");

        let mut engine = Engine::new();
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run(">+/s").unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert_eq!(error.span.start, 1, "span of the reduction");
    }

    #[test]
    fn fuel_covers_stream_traversal() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let lines: Vec<Result<String, &'static str>> =
            (0..100).map(|i| Ok(i.to_string())).collect();
        let stream = engine.make_line_stream(fake(lines, &pulls, &dropped), Span::default());
        engine.set_fuel(4);
        let mut iter = engine.iterate(&stream).unwrap();
        let mut error = None;
        loop {
            match engine.next_item(&mut iter) {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(diagnostic) => {
                    error = Some(diagnostic);
                    break;
                }
            }
        }
        assert_eq!(error.unwrap().code, codes::FUEL);
    }

    #[test]
    fn enumerate_stream_max_index_is_valid_then_honest() {
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let mut engine = Engine::new();
        let source = engine.make_line_stream(
            fake(vec![Ok("a".to_string())], &pulls, &dropped),
            Span::default(),
        );
        let stream = engine.alloc_stream(
            StreamKind::Enumerate {
                source,
                index: i64::MAX as i128,
            },
            Span::default(),
        );
        let mut iter = engine.iterate(&stream).unwrap();
        let value = engine.next_item(&mut iter).unwrap().unwrap();
        assert_eq!(
            engine.format_value(&value).unwrap(),
            "[9223372036854775807, \"a\"]"
        );
        // Exhaustion is not a false overflow.
        assert!(engine.next_item(&mut iter).unwrap().is_none());

        let mut engine = Engine::new();
        let source = engine.make_line_stream(
            fake(
                vec![Ok("a".to_string()), Ok("b".to_string())],
                &pulls,
                &dropped,
            ),
            Span::default(),
        );
        let stream = engine.alloc_stream(
            StreamKind::Enumerate {
                source,
                index: i64::MAX as i128,
            },
            Span::default(),
        );
        let mut iter = engine.iterate(&stream).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_some());
        // A second element would need i64::MAX + 1.
        assert_eq!(
            engine.next_item(&mut iter).unwrap_err().code,
            codes::OVERFLOW
        );
    }

    #[test]
    fn flatten_stream_buffer_is_counted_in_live_memory() {
        let mut engine = Engine::new();
        let before = engine.arena_live_bytes();
        let stream = engine.alloc_stream(
            StreamKind::Flatten {
                source: Value::None,
                pending: vec![Value::Int(1); 1000],
                index: 0,
            },
            Span::default(),
        );
        let after = engine.arena_live_bytes();
        assert!(
            after >= before + 1000 * std::mem::size_of::<Value>(),
            "persistent flatten buffer is not accounted"
        );
        drop(stream);
    }
}

#[cfg(test)]
mod lot4_tests {
    use super::*;

    fn reenter_native(
        engine: &mut Engine,
        _args: &[Value],
        _span: Span,
    ) -> Result<Value, Diagnostic> {
        engine.run("1")?;
        Ok(Value::None)
    }

    #[test]
    fn instances_are_isolated() {
        let mut first = Engine::new();
        let mut second = Engine::new();
        first.run("x=1").unwrap();
        second.run("x=2").unwrap();
        first.run(">x").unwrap();
        second.run(">x").unwrap();
        assert_eq!(first.emitted_lines(), vec!["1"]);
        assert_eq!(second.emitted_lines(), vec!["2"]);
        assert!(second.run(">y").is_err());
    }

    #[test]
    fn fuel_stops_an_infinite_program() {
        let mut engine = Engine::new();
        engine.set_fuel(10_000);
        let error = engine.run("while true {}").unwrap_err();
        assert_eq!(error.code, codes::FUEL);
    }

    #[test]
    fn deadline_stops_an_infinite_program() {
        let mut engine = Engine::new();
        engine.set_deadline_after(std::time::Duration::from_millis(20));
        let error = engine.run("while true {}").unwrap_err();
        assert_eq!(error.code, codes::DEADLINE);
    }

    #[test]
    fn memory_limit_is_accounted_and_structured() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(16 * 1024));
        let error = engine.run("a=[1]; i:1..100000 { a=[a] }").unwrap_err();
        assert_eq!(error.code, codes::MEMORY);

        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024 * 1024));
        engine.run("a=[1]; i:1..1000 { a=[a] }").unwrap();
    }

    #[test]
    fn reentrancy_is_an_error_not_a_panic() {
        let mut engine = Engine::new();
        engine.register_native("reenter", 0, Some(0), reenter_native);
        let error = engine.run("reenter()").unwrap_err();
        assert_eq!(error.code, codes::REENTRANT);
        // The instance is still usable after the rejected re-entry.
        engine.run(">1").unwrap();
        assert_eq!(engine.emitted_lines(), vec!["1"]);
    }

    #[test]
    fn host_values_are_owned_copies() {
        let mut engine = Engine::new();
        engine.run("x=[1,2.5,\"a\",true,none]").unwrap();
        let value = engine.run("x").unwrap().last_value.unwrap();
        let host = engine.to_host_value(&value).unwrap();
        assert_eq!(
            host,
            HostValue::List(vec![
                HostValue::Int(1),
                HostValue::Float(2.5),
                HostValue::Str("a".to_string()),
                HostValue::Bool(true),
                HostValue::None,
            ])
        );

        engine.run("d={}; d[\"self\"]=d").unwrap();
        let value = engine.run("d").unwrap().last_value.unwrap();
        let host = engine.to_host_value(&value).unwrap();
        let HostValue::Dict(entries) = host else {
            panic!("expected a dict");
        };
        assert_eq!(entries[0].0, HostValue::Str("self".to_string()));
        assert_eq!(entries[0].1, HostValue::Cycle);

        assert!(matches!(
            engine.eval_source("2+3").unwrap(),
            EvalOutcome::Value(Value::Int(5))
        ));
    }

    #[test]
    fn arena_registration_is_amortized() {
        let mut engine = Engine::new();
        let mut kept = Vec::new();
        for _ in 0..10_000 {
            kept.push(engine.alloc_list(vec![]));
        }
        kept.truncate(5_000);
        for _ in 0..10_000 {
            let temporary = engine.alloc_list(vec![]);
            drop(temporary);
        }
        assert!(
            engine.arena_slots() < 25_000,
            "slots grew to {}",
            engine.arena_slots()
        );
        assert!(
            engine.arena_scans() < 10_000,
            "scans={}",
            engine.arena_scans()
        );
        drop(kept);
        engine.teardown();
        assert_eq!(engine.arena_live_objects(), 0);
    }
    #[test]
    fn capability_scope_is_intersected_with_the_granted_set() {
        let mut engine = Engine::new();
        engine.grant_all_capabilities();
        engine.set_required_capabilities([Capability::FsRead]);
        assert!(engine.has_capability(Capability::FsRead));
        assert!(!engine.has_capability(Capability::Env));

        let mut engine = Engine::new();
        engine.grant_capability(Capability::FsRead);
        engine.set_required_capabilities([Capability::FsRead, Capability::Env]);
        assert!(engine.has_capability(Capability::FsRead));
        assert!(!engine.has_capability(Capability::Env));

        let mut engine = Engine::new();
        engine.grant_capability(Capability::FsRead);
        assert!(engine.has_capability(Capability::FsRead));
        assert!(!engine.has_capability(Capability::Env));

        let mut engine = Engine::new();
        engine.grant_all_capabilities();
        engine.clear_required_capabilities();
        assert!(engine.has_capability(Capability::Env));
    }

    #[test]
    fn fuel_covers_collection_traversal() {
        let mut engine = Engine::new();
        engine.set_fuel(4);
        assert_eq!(engine.run("+/(1..100000)").unwrap_err().code, codes::FUEL);
    }

    #[test]
    fn an_already_expired_deadline_fails_immediately() {
        let mut engine = Engine::new();
        engine.set_deadline(std::time::Instant::now());
        assert_eq!(engine.run("1+1").unwrap_err().code, codes::DEADLINE);
    }

    #[test]
    fn memory_limit_is_checked_at_the_host_boundary() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024));
        let literal = format!(
            "a=[{}]",
            (1..=50)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        assert_eq!(engine.run(&literal).unwrap_err().code, codes::MEMORY);
    }

    #[test]
    fn deep_value_traversals_are_bounded() {
        let mut engine = Engine::new();
        let error = engine.run("a=1; i:1..2000 { a=[a] }; >a").unwrap_err();
        assert_eq!(error.code, codes::DEPTH);

        let mut engine = Engine::new();
        engine.run("a=1; i:1..2000 { a=[a] }").unwrap();
        let value = engine.run("a").unwrap().last_value.unwrap();
        assert_eq!(engine.to_host_value(&value).unwrap_err().code, codes::DEPTH);

        let mut engine = Engine::new();
        let error = engine
            .run("a=1; b=1; i:1..2000 { a=[a]; b=[b] }; >a==b")
            .unwrap_err();
        assert_eq!(error.code, codes::DEPTH);
    }
    #[test]
    fn an_expired_deadline_is_checked_on_each_new_evaluation() {
        let mut engine = Engine::new();
        engine.set_deadline(std::time::Instant::now());
        assert_eq!(engine.run("1+1").unwrap_err().code, codes::DEADLINE);
        // Reused instance: the second evaluation must fail too.
        assert_eq!(engine.run("1+1").unwrap_err().code, codes::DEADLINE);
        // Even an evaluation with no statement to tick.
        assert_eq!(engine.run("").unwrap_err().code, codes::DEADLINE);
    }

    #[test]
    fn exhausted_fuel_fails_before_the_first_instruction() {
        let mut engine = Engine::new();
        engine.set_fuel(0);
        assert_eq!(engine.run("").unwrap_err().code, codes::FUEL);
    }

    #[test]
    fn memory_hint_accounts_in_progress_materialization() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024));
        assert_eq!(
            engine
                .check_memory_hint(2048, Span::default())
                .unwrap_err()
                .code,
            codes::MEMORY
        );
        assert!(engine.check_memory_hint(512, Span::default()).is_ok());
    }
    #[test]
    fn collection_snapshots_are_budgeted_and_temporary() {
        let mut engine = Engine::new();
        let list = engine.alloc_list((0..10_000).map(Value::Int).collect());
        let Value::List(obj) = &list else {
            unreachable!()
        };
        let before = engine.arena_live_bytes();
        engine.set_fuel(4);
        let error = engine.snapshot_budgeted(obj, Span::default()).unwrap_err();
        assert_eq!(error.code, codes::FUEL);
        assert_eq!(engine.arena_live_bytes(), before);

        let mut engine = Engine::new();
        let list = engine.alloc_list((0..10_000).map(Value::Int).collect());
        let Value::List(obj) = &list else {
            unreachable!()
        };
        engine.set_memory_limit(Some(1024));
        let error = engine.snapshot_budgeted(obj, Span::default()).unwrap_err();
        assert_eq!(error.code, codes::MEMORY);

        let mut engine = Engine::new();
        let list = engine.alloc_list((0..1000).map(Value::Int).collect());
        let Value::List(obj) = &list else {
            unreachable!()
        };
        let before = engine.arena_live_bytes();
        let snapshot = engine.snapshot_budgeted(obj, Span::default()).unwrap();
        assert_eq!(snapshot.len(), 1000);
        drop(snapshot);
        assert_eq!(engine.arena_live_bytes(), before);
    }
    #[test]
    fn temporary_allocations_are_cumulative_and_released() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024));
        let mut first = engine.temporary_guard();
        first.grow(600);
        assert!(engine.check_temporary_memory(Span::default()).is_ok());
        let mut second = engine.temporary_guard();
        second.grow(600);
        assert_eq!(
            engine
                .check_temporary_memory(Span::default())
                .unwrap_err()
                .code,
            codes::MEMORY
        );
        assert_eq!(engine.temporary_bytes(), 1200);
        drop(second);
        assert!(engine.check_temporary_memory(Span::default()).is_ok());
        drop(first);
        assert_eq!(engine.temporary_bytes(), 0);
    }
}
