//! `zyq check`: static analysis of syntax (done by the parser), scopes and
//! declared capabilities. It never executes the program.
//!
//! Capabilities actually used can only be observed at run time; the checker
//! reports only what is statically visible (direct references and calls).

use std::collections::{HashMap, HashSet};

use crate::ast::{
    AssignTarget, Block, ElseBranch, Expr, ExprKind, FuncBody, IterBody, Program, Stmt, StmtKind,
    StringPiece,
};
use crate::diagnostic::{codes, Diagnostic};
use crate::host::Capability;
use crate::span::Span;

pub struct CheckOptions<'a> {
    /// Names available before the program runs (standard library, `stdin`).
    pub globals: &'a HashSet<String>,
    /// Declared capabilities; `None` means the host grants everything.
    pub capabilities: Option<&'a HashSet<Capability>>,
    /// Maps a global name to the capability it needs.
    pub capability_of: fn(&str) -> Option<Capability>,
}

struct BindingKind {
    is_const: bool,
}

struct Checker<'a> {
    scopes: Vec<HashMap<String, BindingKind>>,
    function_depth: usize,
    loop_depth: usize,
    diagnostics: Vec<Diagnostic>,
    globals: &'a HashSet<String>,
    capabilities: Option<&'a HashSet<Capability>>,
    capability_of: fn(&str) -> Option<Capability>,
}

/// Returns every static diagnostic, in source order.
pub fn check_program(program: &Program, options: &CheckOptions<'_>) -> Vec<Diagnostic> {
    let mut checker = Checker {
        scopes: vec![HashMap::new()],
        function_depth: 0,
        loop_depth: 0,
        diagnostics: Vec::new(),
        globals: options.globals,
        capabilities: options.capabilities,
        capability_of: options.capability_of,
    };
    checker.hoist(&program.stmts);
    for stmt in &program.stmts {
        checker.check_stmt(stmt);
    }
    checker.diagnostics
}

impl Checker<'_> {
    fn declare(&mut self, name: &str, is_const: bool) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), BindingKind { is_const });
        }
    }

    fn lookup(&self, name: &str) -> Option<&BindingKind> {
        for scope in self.scopes.iter().rev() {
            if let Some(binding) = scope.get(name) {
                return Some(binding);
            }
        }
        None
    }

    fn hoist(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            if let StmtKind::FuncDecl { name, .. } = &stmt.kind {
                self.declare(name, false);
            }
        }
    }

    fn require_capability(&mut self, capability: Capability, span: Span) {
        if let Some(allowed) = self.capabilities {
            if !allowed.contains(&capability) {
                self.diagnostics.push(Diagnostic::runtime(
                    codes::CAPABILITY,
                    format!(
                        "capability `{}` is required but not declared",
                        capability.name()
                    ),
                    span,
                ));
            }
        }
    }

    fn check_name(&mut self, name: &str, span: Span) {
        if self.lookup(name).is_some() {
            return;
        }
        if self.globals.contains(name) {
            if let Some(capability) = (self.capability_of)(name) {
                self.require_capability(capability, span);
            }
            return;
        }
        self.diagnostics.push(Diagnostic::runtime(
            codes::UNDEFINED,
            format!("undefined name `{name}`"),
            span,
        ));
    }

    fn check_block(&mut self, block: &Block) {
        self.scopes.push(HashMap::new());
        self.hoist(&block.stmts);
        for stmt in &block.stmts {
            self.check_stmt(stmt);
        }
        self.scopes.pop();
    }

    fn check_body(&mut self, body: &FuncBody) {
        match body {
            FuncBody::Expr(expr) => self.check_expr(expr),
            FuncBody::Block(block) => self.check_block(block),
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Emit(exprs) => {
                for expr in exprs {
                    self.check_expr(expr);
                }
            }
            StmtKind::Const { name, value } => {
                self.check_expr(value);
                self.declare(name, true);
            }
            StmtKind::Local { name, value } => {
                self.check_expr(value);
                self.declare(name, false);
            }
            StmtKind::FuncDecl { params, body, .. } => {
                self.scopes.push(HashMap::new());
                for param in params {
                    self.declare(param, false);
                }
                self.function_depth += 1;
                self.check_body(body);
                self.function_depth -= 1;
                self.scopes.pop();
            }
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.check_expr(cond);
                self.check_block(then_block);
                match else_branch {
                    Some(ElseBranch::Block(block)) => self.check_block(block),
                    Some(ElseBranch::If(stmt)) => self.check_stmt(stmt),
                    None => {}
                }
            }
            StmtKind::While { cond, body } => {
                self.check_expr(cond);
                self.loop_depth += 1;
                self.check_block(body);
                self.loop_depth -= 1;
            }
            StmtKind::Iter { var, source, body } => {
                self.check_expr(source);
                self.scopes.push(HashMap::new());
                self.declare(var, false);
                self.loop_depth += 1;
                match body {
                    IterBody::Block(block) => self.check_block(block),
                    IterBody::Stmt(stmt) => self.check_stmt(stmt),
                }
                self.loop_depth -= 1;
                self.scopes.pop();
            }
            StmtKind::Return(value) => {
                if self.function_depth == 0 {
                    self.diagnostics.push(Diagnostic::runtime(
                        codes::RETURN,
                        "`return` outside a function",
                        stmt.span,
                    ));
                }
                if let Some(value) = value {
                    self.check_expr(value);
                }
            }
            StmtKind::Break | StmtKind::Continue => {
                if self.loop_depth == 0 {
                    let keyword = if matches!(stmt.kind, StmtKind::Break) {
                        "break"
                    } else {
                        "continue"
                    };
                    self.diagnostics.push(Diagnostic::runtime(
                        codes::BREAK,
                        format!("`{keyword}` outside a loop"),
                        stmt.span,
                    ));
                }
            }
            StmtKind::Assign { target, value } => {
                self.check_expr(value);
                match target {
                    AssignTarget::Name(name) => {
                        let existing = self.lookup(name).map(|binding| binding.is_const);
                        match existing {
                            Some(true) => self.diagnostics.push(Diagnostic::runtime(
                                codes::CONST,
                                format!("cannot reassign constant `{name}`"),
                                stmt.span,
                            )),
                            Some(false) => {}
                            None => self.declare(name, false),
                        }
                    }
                    AssignTarget::Index { base, index } => {
                        self.check_expr(base);
                        self.check_expr(index);
                    }
                }
            }
            StmtKind::Expr(expr) => self.check_expr(expr),
        }
    }

    fn check_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::NoneLit
            | ExprKind::BoolLit(_)
            | ExprKind::IntLit(_)
            | ExprKind::FloatLit(_) => {}
            ExprKind::StrLit(pieces) => {
                for piece in pieces {
                    if let StringPiece::Expr(expr) = piece {
                        self.check_expr(expr);
                    }
                }
            }
            ExprKind::Ident(name) => self.check_name(name, expr.span),
            ExprKind::List(items) => {
                for item in items {
                    self.check_expr(item);
                }
            }
            ExprKind::Dict(entries) => {
                for (key, value) in entries {
                    self.check_expr(key);
                    self.check_expr(value);
                }
            }
            ExprKind::Lambda { params, body } => {
                self.scopes.push(HashMap::new());
                for param in params {
                    self.declare(param, false);
                }
                self.function_depth += 1;
                self.check_body(body);
                self.function_depth -= 1;
                self.scopes.pop();
            }
            ExprKind::Unary { operand, .. } => self.check_expr(operand),
            ExprKind::Binary { lhs, rhs, .. } => {
                self.check_expr(lhs);
                self.check_expr(rhs);
            }
            ExprKind::Range { start, end, step } => {
                self.check_expr(start);
                self.check_expr(end);
                if let Some(step) = step {
                    self.check_expr(step);
                }
            }
            ExprKind::Pipe { source, stage, .. } => {
                self.check_expr(source);
                self.check_expr(stage);
            }
            ExprKind::Call { callee, args } => {
                self.check_expr(callee);
                for arg in args {
                    self.check_expr(arg);
                }
            }
            ExprKind::Index { base, index } => {
                self.check_expr(base);
                self.check_expr(index);
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.check_expr(cond);
                self.check_block(then_block);
                self.check_block(else_block);
            }
            ExprKind::Block(block) => self.check_block(block),
            ExprKind::Reduction { operand, .. } => self.check_expr(operand),
        }
    }
}
