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
    /// Declared arities of known native globals (empty disables the check).
    pub arities: &'a HashMap<String, (usize, Option<usize>)>,
}

struct BindingKind {
    is_const: bool,
}

struct Checker<'a> {
    scopes: Vec<HashMap<String, BindingKind>>,
    function_depth: usize,
    loop_depth: usize,
    diagnostics: Vec<Diagnostic>,
    /// Unresolved captures per nested function (lexical). Top-level deferred
    /// captures (forward refs to names declared later at top level) live in
    /// `pending_top_level`.
    capture_stack: Vec<Vec<(String, Span)>>,
    pending_top_level: Vec<(String, Span)>,
    all_declared: HashSet<String>,
    globals: &'a HashSet<String>,
    capabilities: Option<&'a HashSet<Capability>>,
    capability_of: fn(&str) -> Option<Capability>,
    arities: &'a HashMap<String, (usize, Option<usize>)>,
}

/// Returns every static diagnostic, in source order.
pub fn check_program(program: &Program, options: &CheckOptions<'_>) -> Vec<Diagnostic> {
    let mut checker = Checker {
        scopes: vec![HashMap::new()],
        function_depth: 0,
        loop_depth: 0,
        diagnostics: Vec::new(),
        capture_stack: Vec::new(),
        pending_top_level: Vec::new(),
        all_declared: HashSet::new(),
        globals: options.globals,
        capabilities: options.capabilities,
        capability_of: options.capability_of,
        arities: options.arities,
    };
    checker.hoist(&program.stmts);
    for stmt in &program.stmts {
        checker.check_stmt(stmt);
    }
    // Top-level deferred captures may refer to names declared later at top level.
    let top_level: HashSet<String> = checker
        .scopes
        .first()
        .map(|s| s.keys().cloned().collect())
        .unwrap_or_default();
    let deferred = std::mem::take(&mut checker.pending_top_level);
    for (name, span) in deferred {
        if !top_level.contains(&name) && !checker.globals.contains(&name) {
            checker.diagnostics.push(Diagnostic::runtime(
                codes::UNDEFINED,
                format!("undefined name `{name}`"),
                span,
            ));
        }
    }
    checker.diagnostics
}

impl Checker<'_> {
    fn declare(&mut self, name: &str, is_const: bool) {
        self.all_declared.insert(name.to_string());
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
        if self.function_depth > 0 {
            if let Some(frame) = self.capture_stack.last_mut() {
                frame.push((name.to_string(), span));
            } else {
                self.pending_top_level.push((name.to_string(), span));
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
                self.capture_stack.push(Vec::new());
                let saved_loop_depth = std::mem::replace(&mut self.loop_depth, 0);
                self.check_body(body);
                self.loop_depth = saved_loop_depth;
                let captures = self.capture_stack.pop().unwrap_or_default();
                self.function_depth -= 1;
                self.scopes.pop();
                for (name, span) in captures {
                    if self.lookup(&name).is_some() || self.globals.contains(&name) {
                        continue;
                    }
                    if self.function_depth > 0 {
                        if let Some(parent) = self.capture_stack.last_mut() {
                            parent.push((name, span));
                        } else {
                            self.pending_top_level.push((name, span));
                        }
                    } else {
                        // Defer to end of program: may be a forward ref to top-level name.
                        self.pending_top_level.push((name, span));
                    }
                }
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
                self.capture_stack.push(Vec::new());
                let saved_loop_depth = std::mem::replace(&mut self.loop_depth, 0);
                self.check_body(body);
                self.loop_depth = saved_loop_depth;
                let captures = self.capture_stack.pop().unwrap_or_default();
                self.function_depth -= 1;
                self.scopes.pop();
                for (name, span) in captures {
                    if self.lookup(&name).is_some() || self.globals.contains(&name) {
                        continue;
                    }
                    if self.function_depth > 0 {
                        if let Some(parent) = self.capture_stack.last_mut() {
                            parent.push((name, span));
                        } else {
                            self.pending_top_level.push((name, span));
                        }
                    } else {
                        self.pending_top_level.push((name, span));
                    }
                }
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
                if let ExprKind::Ident(name) = &callee.kind {
                    // A local binding, parameter or user function shadows
                    // the native primitive: never report a false E_ARITY.
                    let native_arity = if self.lookup(name).is_none() {
                        self.arities.get(name).copied()
                    } else {
                        None
                    };
                    if let Some((min, max)) = native_arity {
                        let count = args.len();
                        if count < min || max.map(|max| count > max).unwrap_or(false) {
                            let expected = match max {
                                Some(max) if max == min => format!("{min}"),
                                Some(max) => format!("{min}..={max}"),
                                None => format!("at least {min}"),
                            };
                            self.diagnostics.push(Diagnostic::runtime(
                                codes::ARITY,
                                format!("`{name}` expects {expected} argument(s), got {count}"),
                                expr.span,
                            ));
                        }
                    }
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;
    use std::collections::HashSet;

    fn no_capability(_: &str) -> Option<Capability> {
        None
    }

    fn diagnostics(source: &str) -> Vec<Diagnostic> {
        let program = Parser::parse_program(source).unwrap();
        let globals = HashSet::new();
        let arities = HashMap::new();
        let options = CheckOptions {
            globals: &globals,
            capabilities: None,
            capability_of: no_capability,
            arities: &arities,
        };
        check_program(&program, &options)
    }

    #[test]
    fn forward_capture_is_not_an_error() {
        assert!(diagnostics("f()=x\nx=1\n>f()").is_empty());
    }

    #[test]
    fn truly_undefined_names_are_reported() {
        let found = diagnostics("f()=x");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, codes::UNDEFINED);
    }

    #[test]
    fn native_arity_respects_shadowing() {
        let globals: HashSet<String> = ["from_json".to_string()].into_iter().collect();
        let arities = HashMap::from([("from_json".to_string(), (1usize, Some(1usize)))]);
        let options = CheckOptions {
            globals: &globals,
            capabilities: None,
            capability_of: no_capability,
            arities: &arities,
        };

        let program = Parser::parse_program("from_json(a,b)=a+b\n>from_json(1,2)").unwrap();
        assert!(check_program(&program, &options).is_empty());

        let program = Parser::parse_program("f(from_json)=from_json(1,2)\n>f(1)").unwrap();
        assert!(check_program(&program, &options).is_empty());

        let program =
            Parser::parse_program("f()={ local from_json=1; from_json(1,2) }\n>f()").unwrap();
        assert!(check_program(&program, &options).is_empty());

        let program = Parser::parse_program("from_json=1\nfrom_json(1,2)").unwrap();
        assert!(check_program(&program, &options).is_empty());

        let program = Parser::parse_program("from_json()").unwrap();
        let found = check_program(&program, &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, codes::ARITY);
    }

    #[test]
    fn string_primitive_arity_respects_shadowing() {
        let globals: HashSet<String> = ["find".to_string()].into_iter().collect();
        let arities = HashMap::from([("find".to_string(), (2usize, Some(2usize)))]);
        let options = CheckOptions {
            globals: &globals,
            capabilities: None,
            capability_of: no_capability,
            arities: &arities,
        };
        let program = Parser::parse_program("find(a,b,c)=a\n>find(1,2,3)").unwrap();
        assert!(check_program(&program, &options).is_empty());
        let program = Parser::parse_program("find(1)").unwrap();
        let found = check_program(&program, &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, codes::ARITY);
    }

    #[test]
    fn file_primitive_arity_respects_shadowing() {
        let globals: HashSet<String> = ["append_file".to_string()].into_iter().collect();
        let arities = HashMap::from([("append_file".to_string(), (2usize, Some(2usize)))]);
        let options = CheckOptions {
            globals: &globals,
            capabilities: None,
            capability_of: no_capability,
            arities: &arities,
        };
        let program = Parser::parse_program("append_file(a,b,c)=a\n>append_file(1,2,3)").unwrap();
        assert!(check_program(&program, &options).is_empty());
        let program = Parser::parse_program("append_file(1)").unwrap();
        let found = check_program(&program, &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, codes::ARITY);
    }

    #[test]
    fn math_primitive_arity_respects_shadowing() {
        let globals: HashSet<String> = ["clamp".to_string()].into_iter().collect();
        let arities = HashMap::from([("clamp".to_string(), (3usize, Some(3usize)))]);
        let options = CheckOptions {
            globals: &globals,
            capabilities: None,
            capability_of: no_capability,
            arities: &arities,
        };
        let program = Parser::parse_program("clamp(a,b,c,d)=a\n>clamp(1,2,3,4)").unwrap();
        assert!(check_program(&program, &options).is_empty());
        let program = Parser::parse_program("clamp(1,2)").unwrap();
        let found = check_program(&program, &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, codes::ARITY);
    }

    #[test]
    fn break_inside_a_function_does_not_see_the_outer_loop() {
        let found = diagnostics("i:1..1 { f()={break}; f() }");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, codes::BREAK);
    }
}
