//! Statement/expression execution and calls (split from interp.rs, D6).
use super::*;

impl Engine {
    pub(crate) fn exec_program(
        &mut self,
        program: &Program,
        env: &EnvRef,
    ) -> Result<RunOutcome, Diagnostic> {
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

    pub(crate) fn hoist(&mut self, stmts: &[Stmt], env: &EnvRef) {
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

    pub(crate) fn exec_block(
        &mut self,
        block: &Block,
        parent: &EnvRef,
        child: bool,
    ) -> Eval<Value> {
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

    pub(crate) fn exec_stmt(&mut self, stmt: &Stmt, env: &EnvRef) -> Eval<Value> {
        self.tick(stmt.span).map_err(Signal::Error)?;
        match &stmt.kind {
            StmtKind::Emit(exprs) => {
                let mut rendered = Vec::with_capacity(exprs.len());
                let mut total = 0usize;
                for expr in exprs {
                    let value = self.eval(expr, env)?;
                    let text = self
                        .format_value(&value)
                        .map_err(|diagnostic| Signal::Error(diagnostic.localize(expr.span)))?;
                    total = total.saturating_add(text.len());
                    if rendered.len() % 64 == 0 {
                        self.check_memory_hint(total, expr.span)
                            .map_err(Signal::Error)?;
                    }
                    rendered.push(text);
                }
                let line = rendered.join(" ");
                self.check_memory_hint(line.len(), stmt.span)
                    .map_err(Signal::Error)?;
                self.output.line(&line).map_err(Signal::Error)?;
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

    pub(crate) fn eval(&mut self, expr: &Expr, env: &EnvRef) -> Eval<Value> {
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
                self.make_str_checked(text, expr.span)
                    .map_err(Signal::Error)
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
                Ok(Value::Range(
                    RangeVal::new(start_int, end_int, step_int.unsigned_abs(), step_int > 0)
                        .expect("range step validated non-zero"),
                ))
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

    pub(crate) fn pipe(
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
}
