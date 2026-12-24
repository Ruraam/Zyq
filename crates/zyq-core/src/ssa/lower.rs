use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{
    AssignTarget, BinOp, Block as AstBlock, ElseBranch, Expr, ExprKind, FuncBody, Program, Stmt,
    StmtKind, UnaryOp,
};

use super::model::{
    BinOp as SBinOp, Block, CmpOp, ConstValue, Function, Instr, Module, Param, Phi, PhiInput, Term,
    Type,
};
use super::verify::verify;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LowerError {
    pub message: String,
    deferred: bool,
}
impl LowerError {
    fn new(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            deferred: false,
        }
    }
    fn deferred(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            deferred: true,
        }
    }
    fn is_deferred(&self) -> bool {
        self.deferred
    }
}
impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for LowerError {}

pub fn lower_program(program: &Program) -> Result<Module, LowerError> {
    let sigs = collect_signatures(program)?;
    let mut decls: Vec<(&str, &[String], &FuncBody)> = program
        .stmts
        .iter()
        .filter_map(|s| match &s.kind {
            StmtKind::FuncDecl { name, params, body } => {
                Some((name.as_str(), params.as_slice(), body))
            }
            _ => None,
        })
        .collect();
    decls.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));

    let mut functions = Vec::new();
    for (name, params, body) in decls {
        let sig = sigs
            .get(name)
            .ok_or_else(|| LowerError::new("missing signature"))?
            .clone();
        functions.push(lower_function(name, params, body, &sig, &sigs)?);
    }
    let module = Module {
        entry: "main".to_string(),
        functions,
        externs: Vec::new(),
    };
    verify(&module).map_err(|e| LowerError::new(format!("internal verifier rejection: {e}")))?;
    Ok(module)
}

#[derive(Clone, Debug)]
struct FuncSig {
    params: Vec<Type>,
    ret: Type,
}

fn is_symbol(name: &str) -> bool {
    let mut bytes = name.bytes();
    match bytes.next() {
        Some(b) if b.is_ascii_alphabetic() || b == b'_' => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn collect_signatures(program: &Program) -> Result<BTreeMap<String, FuncSig>, LowerError> {
    let mut names = BTreeSet::new();
    for stmt in &program.stmts {
        match &stmt.kind {
            StmtKind::FuncDecl { name, .. } => {
                if !is_symbol(name) {
                    return Err(LowerError::new(format!("invalid function name `{name}`")));
                }
                if !names.insert(name.clone()) {
                    return Err(LowerError::new(format!("duplicate function `{name}`")));
                }
            }
            _ => {
                return Err(LowerError::new(
                    "M1 requires a program consisting only of function declarations",
                ))
            }
        }
    }
    if !names.contains("main") {
        return Err(LowerError::new("entry function `main` is required"));
    }

    let mut param_types: BTreeMap<String, Vec<Option<Type>>> = BTreeMap::new();
    let mut ret_types: BTreeMap<String, Option<Type>> = BTreeMap::new();
    let mut decls: BTreeMap<String, (&[String], &FuncBody)> = BTreeMap::new();
    for stmt in &program.stmts {
        if let StmtKind::FuncDecl { name, params, body } = &stmt.kind {
            param_types.insert(name.clone(), vec![None; params.len()]);
            ret_types.insert(name.clone(), None);
            decls.insert(name.clone(), (params.as_slice(), body));
        }
    }

    let limit = decls
        .len()
        .saturating_mul(decls.len())
        .saturating_add(decls.len())
        .saturating_add(8);
    let mut converged = false;
    for _ in 0..limit {
        let mut changed = false;
        let mut had_deferred = false;
        let sigs_snapshot = make_sigs(&param_types, &ret_types);
        for (name, (params, body)) in &decls {
            let mut inf = Infer::new(
                name,
                params,
                param_types.get(name).unwrap().clone(),
                *ret_types.get(name).unwrap(),
                &names,
                &sigs_snapshot,
                &ret_types,
            );
            let body_result = (|| {
                let falls = inf.func_body(body)?;
                if let Some(t) = falls {
                    inf.note_ret(t)?;
                }
                Ok::<(), LowerError>(())
            })();
            // Merge any parameter constraints learned even on deferred failure.
            let new_params = inf.param_types.clone();
            let new_ret = inf.ret;
            let p = param_types.get_mut(name).unwrap();
            for (i, t) in new_params.iter().enumerate() {
                if p[i].is_none() && t.is_some() {
                    p[i] = *t;
                    changed = true;
                }
            }
            let r = ret_types.get_mut(name).unwrap();
            match body_result {
                Ok(()) => {
                    if *r != new_ret && new_ret.is_some() {
                        *r = new_ret;
                        changed = true;
                    }
                }
                Err(e) if e.is_deferred() => {
                    // unresolved dependency; keep partial info and retry
                    had_deferred = true;
                    if *r != new_ret && new_ret.is_some() {
                        *r = new_ret;
                        changed = true;
                    }
                }
                Err(e) => return Err(e),
            }
        }
        if !changed {
            converged = !had_deferred;
            break;
        }
    }
    if !converged {
        // One last strict pass to surface the most relevant unresolved error.
        let sigs_snapshot = make_sigs(&param_types, &ret_types);
        for (name, (params, body)) in &decls {
            let mut inf = Infer::new(
                name,
                params,
                param_types.get(name).unwrap().clone(),
                *ret_types.get(name).unwrap(),
                &names,
                &sigs_snapshot,
                &ret_types,
            );
            let falls = inf.func_body(body)?;
            if let Some(t) = falls {
                inf.note_ret(t)?;
            }
        }
        return Err(LowerError::new(
            "type inference did not converge; recursive or cyclic type dependencies are not supported in M1",
        ));
    }

    let mut sigs = BTreeMap::new();
    for (name, (params, _)) in &decls {
        let ptypes = param_types.get(name).unwrap();
        let mut out = Vec::with_capacity(params.len());
        for (i, _p) in params.iter().enumerate() {
            let ty = ptypes[i].unwrap_or(Type::I64);
            out.push(ty);
        }
        let ret = ret_types.get(name).unwrap().unwrap_or(Type::Unit);
        sigs.insert((*name).clone(), FuncSig { params: out, ret });
    }
    let main = sigs.get("main").unwrap();
    if !main.params.is_empty() {
        return Err(LowerError::new(
            "entry function `main` must have no parameters",
        ));
    }
    if main.ret != Type::I64 {
        return Err(LowerError::new("entry function `main` must return i64"));
    }
    Ok(sigs)
}

fn make_sigs(
    param_types: &BTreeMap<String, Vec<Option<Type>>>,
    ret_types: &BTreeMap<String, Option<Type>>,
) -> BTreeMap<String, FuncSig> {
    let mut out = BTreeMap::new();
    for (name, params) in param_types {
        let params = params.iter().map(|t| t.unwrap_or(Type::I64)).collect();
        let ret = ret_types.get(name).copied().flatten().unwrap_or(Type::Unit);
        out.insert(name.clone(), FuncSig { params, ret });
    }
    out
}

struct Infer<'a> {
    func_name: &'a str,
    params: &'a [String],
    param_types: Vec<Option<Type>>,
    scopes: Vec<BTreeMap<String, Option<Type>>>,
    ret: Option<Type>,
    all_funcs: &'a BTreeSet<String>,
    known_sigs: &'a BTreeMap<String, FuncSig>,
    known_ret_types: &'a BTreeMap<String, Option<Type>>,
}
impl<'a> Infer<'a> {
    fn new(
        func_name: &'a str,
        params: &'a [String],
        param_types: Vec<Option<Type>>,
        ret: Option<Type>,
        all_funcs: &'a BTreeSet<String>,
        known_sigs: &'a BTreeMap<String, FuncSig>,
        known_ret_types: &'a BTreeMap<String, Option<Type>>,
    ) -> Self {
        let mut scopes = vec![BTreeMap::new()];
        for (i, p) in params.iter().enumerate() {
            scopes[0].insert(p.clone(), param_types.get(i).copied().flatten());
        }
        Self {
            func_name,
            params,
            param_types,
            scopes,
            ret,
            all_funcs,
            known_sigs,
            known_ret_types,
        }
    }
    fn push(&mut self) {
        self.scopes.push(BTreeMap::new());
    }
    fn pop(&mut self) {
        self.scopes.pop();
    }
    fn declare(&mut self, name: &str, ty: Option<Type>) -> Result<(), LowerError> {
        if self.all_funcs.contains(name) {
            return Err(LowerError::new(format!(
                "cannot declare `{name}`: function name"
            )));
        }
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            return Err(LowerError::new(format!(
                "E_M1_REDECLARE: redeclaration of `{name}` in the same scope"
            )));
        }
        scope.insert(name.to_string(), ty);
        Ok(())
    }
    fn lookup(&self, name: &str) -> Option<Option<Type>> {
        for scope in self.scopes.iter().rev() {
            if let Some(t) = scope.get(name) {
                return Some(*t);
            }
        }
        None
    }
    fn set_type(&mut self, name: &str, ty: Type) -> Result<(), LowerError> {
        if self.all_funcs.contains(name) && self.lookup(name).is_none() {
            return Err(LowerError::new(format!(
                "cannot assign to function `{name}`"
            )));
        }
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                if let Some(existing) = *slot {
                    if existing != ty {
                        return Err(LowerError::new(format!(
                            "type mismatch for `{name}`: expected {}, got {}",
                            existing.as_str(),
                            ty.as_str()
                        )));
                    }
                } else {
                    *slot = Some(ty);
                }
                if let Some(pos) = self.params.iter().position(|p| p == name) {
                    if let Some(existing) = self.param_types[pos] {
                        if existing != ty {
                            return Err(LowerError::new(format!(
                                "type mismatch for parameter `{name}`"
                            )));
                        }
                    } else {
                        self.param_types[pos] = Some(ty);
                    }
                }
                return Ok(());
            }
        }
        Err(LowerError::new(format!("E_UNDEFINED: `{name}`")))
    }
    fn note_ret(&mut self, ty: Type) -> Result<(), LowerError> {
        if let Some(existing) = self.ret {
            if existing != ty {
                return Err(LowerError::new(format!(
                    "return type mismatch in `{}`: expected {}, got {}",
                    self.func_name,
                    existing.as_str(),
                    ty.as_str()
                )));
            }
        } else {
            self.ret = Some(ty);
        }
        Ok(())
    }
    fn func_body(&mut self, body: &FuncBody) -> Result<Option<Type>, LowerError> {
        match body {
            FuncBody::Expr(_) => Err(LowerError::new("M1 requires function body to be a block")),
            FuncBody::Block(block) => self.block(block),
        }
    }
    fn block(&mut self, block: &AstBlock) -> Result<Option<Type>, LowerError> {
        self.push();
        let mut fallthrough: Option<Type> = Some(Type::Unit);
        let mut dead = false;
        if block.stmts.is_empty() {
            self.pop();
            return Ok(Some(Type::Unit));
        }
        for (i, stmt) in block.stmts.iter().enumerate() {
            let last = i + 1 == block.stmts.len();
            if dead {
                self.dead_stmt(stmt)?;
                continue;
            }
            match &stmt.kind {
                StmtKind::Local { name, value } | StmtKind::Const { name, value } => {
                    let ty = self.expr(value, None)?;
                    if ty == Type::Unit {
                        return Err(LowerError::new(format!(
                            "cannot bind `{name}` to unit value"
                        )));
                    }
                    self.declare(name, Some(ty))?;
                    fallthrough = Some(Type::Unit);
                }
                StmtKind::Assign { target, value } => {
                    match target {
                        AssignTarget::Name(name) => {
                            let expected = self
                                .lookup(name)
                                .ok_or_else(|| LowerError::new(format!("E_UNDEFINED: `{name}`")))?;
                            let ty = self.expr(value, expected)?;
                            self.set_type(name, ty)?;
                        }
                        AssignTarget::Index { .. } => {
                            return Err(LowerError::new("index assignment is not supported in M1"))
                        }
                    }
                    fallthrough = Some(Type::Unit);
                }
                StmtKind::If {
                    cond,
                    then_block,
                    else_branch,
                } => {
                    self.expr(cond, Some(Type::I1))?;
                    let then_fall = self.block(then_block)?;
                    let else_fall = match else_branch {
                        Some(ElseBranch::Block(b)) => self.block(b)?,
                        Some(ElseBranch::If(stmt)) => self.if_stmt_as_branch(stmt)?,
                        None => Some(Type::Unit),
                    };
                    if then_fall.is_none() && else_fall.is_none() {
                        dead = true;
                        fallthrough = None;
                    } else {
                        fallthrough = Some(Type::Unit);
                    }
                    let _ = last;
                }
                StmtKind::Return(value) => {
                    let ty = match value {
                        Some(e) => self.expr(e, self.ret)?,
                        None => Type::Unit,
                    };
                    self.note_ret(ty)?;
                    dead = true;
                    fallthrough = None;
                }
                StmtKind::Expr(expr) => {
                    if let ExprKind::Call { callee, .. } = &expr.kind {
                        if let ExprKind::Ident(name) = &callee.kind {
                            if self.known_ret_types.get(name).copied().flatten() == Some(Type::Unit)
                            {
                                // unit call as statement: typecheck args
                                self.expr_call_stmt(expr)?;
                                fallthrough = Some(Type::Unit);
                                continue;
                            }
                        }
                    }
                    let ty = self.expr(expr, None)?;
                    fallthrough = Some(if last { ty } else { Type::Unit });
                }
                StmtKind::While { .. } => {
                    return Err(LowerError::new(
                        "`while` is not supported in L2 acyclic lowering (OD-5 not ratified)",
                    ))
                }
                StmtKind::Break => {
                    return Err(LowerError::new(
                        "`break` is not supported in L2 acyclic lowering",
                    ))
                }
                StmtKind::Continue => {
                    return Err(LowerError::new(
                        "`continue` is not supported in L2 acyclic lowering",
                    ))
                }
                StmtKind::Iter { .. } => {
                    return Err(LowerError::new("`for`/iter is not supported in M1"))
                }
                StmtKind::Emit(_) => {
                    return Err(LowerError::new("`emit`/`>` is not supported in M1"))
                }
                StmtKind::FuncDecl { .. } => {
                    return Err(LowerError::new(
                        "nested function declarations are not supported in M1",
                    ))
                }
            }
        }
        self.pop();
        Ok(fallthrough)
    }
    fn if_stmt_as_branch(&mut self, stmt: &Stmt) -> Result<Option<Type>, LowerError> {
        match &stmt.kind {
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.expr(cond, Some(Type::I1))?;
                let then_fall = self.block(then_block)?;
                let else_fall = match else_branch {
                    Some(ElseBranch::Block(b)) => self.block(b)?,
                    Some(ElseBranch::If(stmt)) => self.if_stmt_as_branch(stmt)?,
                    None => Some(Type::Unit),
                };
                if then_fall.is_none() && else_fall.is_none() {
                    Ok(None)
                } else {
                    Ok(Some(Type::Unit))
                }
            }
            _ => Err(LowerError::new("invalid else-if branch")),
        }
    }
    fn dead_stmt(&mut self, stmt: &Stmt) -> Result<(), LowerError> {
        match &stmt.kind {
            StmtKind::Local { name, value } | StmtKind::Const { name, value } => {
                let ty = self.expr(value, None)?;
                if ty == Type::Unit {
                    return Err(LowerError::new(format!(
                        "cannot bind `{name}` to unit value"
                    )));
                }
                self.declare(name, Some(ty))?;
            }
            StmtKind::Assign { target, value } => match target {
                AssignTarget::Name(name) => {
                    let expected = self
                        .lookup(name)
                        .ok_or_else(|| LowerError::new(format!("E_UNDEFINED: `{name}`")))?;
                    let ty = self.expr(value, expected)?;
                    self.set_type(name, ty)?;
                }
                AssignTarget::Index { .. } => {
                    return Err(LowerError::new("index assignment is not supported in M1"))
                }
            },
            StmtKind::Return(value) => {
                let ty = match value {
                    Some(e) => self.expr(e, self.ret)?,
                    None => Type::Unit,
                };
                self.note_ret(ty)?;
            }
            StmtKind::Break => {
                return Err(LowerError::new(
                    "`break` is not supported in L2 acyclic lowering",
                ))
            }
            StmtKind::Continue => {
                return Err(LowerError::new(
                    "`continue` is not supported in L2 acyclic lowering",
                ))
            }
            StmtKind::Expr(expr) => {
                if let ExprKind::Call { callee, .. } = &expr.kind {
                    if let ExprKind::Ident(name) = &callee.kind {
                        if self.known_ret_types.get(name).copied().flatten() == Some(Type::Unit) {
                            self.expr_call_stmt(expr)?;
                        } else {
                            self.expr(expr, None)?;
                        }
                    } else {
                        self.expr(expr, None)?;
                    }
                } else {
                    self.expr(expr, None)?;
                }
            }
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.expr(cond, Some(Type::I1))?;
                self.block(then_block)?;
                match else_branch {
                    Some(ElseBranch::Block(b)) => {
                        self.block(b)?;
                    }
                    Some(ElseBranch::If(stmt)) => {
                        self.dead_stmt(stmt)?;
                    }
                    None => {}
                }
            }
            StmtKind::While { .. } => {
                return Err(LowerError::new(
                    "`while` is not supported in L2 acyclic lowering (OD-5 not ratified)",
                ))
            }
            StmtKind::Iter { .. } => {
                return Err(LowerError::new("`for`/iter is not supported in M1"))
            }
            StmtKind::Emit(_) => return Err(LowerError::new("`emit`/`>` is not supported in M1")),
            StmtKind::FuncDecl { .. } => {
                return Err(LowerError::new(
                    "nested function declarations are not supported in M1",
                ))
            }
        }
        Ok(())
    }
    fn expr_call_stmt(&mut self, expr: &Expr) -> Result<(), LowerError> {
        let (callee, args) = match &expr.kind {
            ExprKind::Call { callee, args } => (callee, args),
            _ => unreachable!(),
        };
        let name = match &callee.kind {
            ExprKind::Ident(n) => n.clone(),
            _ => {
                return Err(LowerError::new(
                    "only direct named calls are supported in M1",
                ))
            }
        };
        let sig = self
            .known_sigs
            .get(&name)
            .ok_or_else(|| LowerError::new(format!("unknown function `{name}`")))?;
        if args.len() != sig.params.len() {
            return Err(LowerError::new(format!(
                "call to `{name}` expects {} args, got {}",
                sig.params.len(),
                args.len()
            )));
        }
        for (arg, pty) in args.iter().zip(sig.params.iter()) {
            let got = self.expr(arg, Some(*pty))?;
            if got != *pty {
                return Err(LowerError::new(format!(
                    "call argument type mismatch for `{name}`: expected {}, got {}",
                    pty.as_str(),
                    got.as_str()
                )));
            }
        }
        Ok(())
    }

    fn expr(&mut self, expr: &Expr, expected: Option<Type>) -> Result<Type, LowerError> {
        match &expr.kind {
            ExprKind::IntLit(_) => Ok(Type::I64),
            ExprKind::BoolLit(_) => Ok(Type::I1),
            ExprKind::NoneLit => Err(LowerError::new("`none` is not a supported M1 value")),
            ExprKind::FloatLit(_) => Err(LowerError::new("float literals are not supported in M1")),
            ExprKind::StrLit(_) => Err(LowerError::new("string literals are not supported in M1")),
            ExprKind::Ident(name) => {
                if let Some(ty) = self.lookup(name) {
                    let ty = ty.or(expected).ok_or_else(|| {
                        LowerError::deferred(format!(
                            "cannot infer type of `{name}`; type is not constrained by M1 context"
                        ))
                    })?;
                    self.set_type(name, ty)?;
                    Ok(ty)
                } else if self.all_funcs.contains(name) {
                    Err(LowerError::new(format!(
                        "function `{name}` is not a value in M1"
                    )))
                } else {
                    Err(LowerError::new(format!("E_UNDEFINED: `{name}`")))
                }
            }
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Neg => {
                    self.expr(operand, Some(Type::I64))?;
                    Ok(Type::I64)
                }
                UnaryOp::Not => {
                    self.expr(operand, Some(Type::I1))?;
                    Ok(Type::I1)
                }
            },
            ExprKind::Binary { op, lhs, rhs, .. } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::FloorDiv | BinOp::Mod => {
                    self.expr(lhs, Some(Type::I64))?;
                    self.expr(rhs, Some(Type::I64))?;
                    Ok(Type::I64)
                }
                BinOp::Div | BinOp::Pow => Err(LowerError::new(format!(
                    "operator `{}` is not supported in M1",
                    op.symbol()
                ))),
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    self.expr(lhs, Some(Type::I64))?;
                    self.expr(rhs, Some(Type::I64))?;
                    Ok(Type::I1)
                }
                BinOp::Eq | BinOp::Ne => {
                    let lt = match self.expr(lhs, None) {
                        Ok(t) => t,
                        Err(e) if e.is_deferred() => {
                            // Symmetric inference: if LHS type is not resolved yet, try RHS first.
                            let rt = self.expr(rhs, None)?;
                            let lt = self.expr(lhs, Some(rt))?;
                            if lt != rt {
                                return Err(LowerError::new(
                                    "equality operands must have same type",
                                ));
                            }
                            if lt == Type::Unit {
                                return Err(LowerError::new("unit cannot be compared"));
                            }
                            return Ok(Type::I1);
                        }
                        Err(e) => return Err(e),
                    };
                    let rt = self.expr(rhs, Some(lt))?;
                    if lt != rt {
                        return Err(LowerError::new("equality operands must have same type"));
                    }
                    if lt == Type::Unit {
                        return Err(LowerError::new("unit cannot be compared"));
                    }
                    Ok(Type::I1)
                }
                BinOp::And | BinOp::Or => {
                    self.expr(lhs, Some(Type::I1))?;
                    self.expr(rhs, Some(Type::I1))?;
                    Ok(Type::I1)
                }
                BinOp::In => Err(LowerError::new("`in` is not supported in M1")),
                BinOp::Coalesce => Err(LowerError::new("`??` is not supported in M1")),
            },
            ExprKind::Call { callee, args } => {
                let name = match &callee.kind {
                    ExprKind::Ident(n) => n.clone(),
                    _ => {
                        return Err(LowerError::new(
                            "only direct named calls are supported in M1",
                        ))
                    }
                };
                let sig = self
                    .known_sigs
                    .get(&name)
                    .ok_or_else(|| LowerError::new(format!("unknown function `{name}`")))?;
                if args.len() != sig.params.len() {
                    return Err(LowerError::new(format!(
                        "call to `{name}` expects {} args, got {}",
                        sig.params.len(),
                        args.len()
                    )));
                }
                for (arg, pty) in args.iter().zip(sig.params.iter()) {
                    let got = self.expr(arg, Some(*pty))?;
                    if got != *pty {
                        return Err(LowerError::new(format!(
                            "call argument type mismatch for `{name}`: expected {}, got {}",
                            pty.as_str(),
                            got.as_str()
                        )));
                    }
                }
                let ret = self.known_ret_types.get(&name).copied().flatten();
                match ret {
                    Some(Type::Unit) => Err(LowerError::new(format!(
                        "call to unit-returning `{name}` is not a value expression in M1"
                    ))),
                    Some(t) => Ok(t),
                    None => {
                        if let Some(expected) = expected {
                            // Use the contextual expected type as a provisional constraint.
                            // The fixed-point iteration will validate once the callee return type is known.
                            Ok(expected)
                        } else {
                            Err(LowerError::deferred(format!(
                                "cannot infer return type of `{name}`; add type context or reorder definitions"
                            )))
                        }
                    }
                }
            }
            ExprKind::If { .. } => Err(LowerError::new(
                "`if` expression is not supported in M1 (use statement form)",
            )),
            ExprKind::Block(_) => Err(LowerError::new("block expressions are not supported in M1")),
            ExprKind::List(_)
            | ExprKind::Dict(_)
            | ExprKind::Range { .. }
            | ExprKind::Pipe { .. }
            | ExprKind::Index { .. }
            | ExprKind::Lambda { .. }
            | ExprKind::Reduction { .. } => {
                Err(LowerError::new("expression form is not supported in M1"))
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Binding {
    ty: Type,
    op: Operand,
    mutable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Operand {
    Param(usize),
    Value(usize),
}
impl Operand {
    fn as_str(&self) -> String {
        match self {
            Operand::Param(i) => format!("%p{i}"),
            Operand::Value(i) => format!("%v{i}"),
        }
    }
}

#[derive(Clone, Debug)]
struct Env {
    scopes: Vec<BTreeMap<String, Binding>>, // name -> binding (innermost scope wins)
}
impl Env {
    fn new() -> Self {
        Self {
            scopes: vec![BTreeMap::new()],
        }
    }
    fn push(&mut self) {
        self.scopes.push(BTreeMap::new());
    }
    fn pop(&mut self) -> BTreeMap<String, Binding> {
        self.scopes.pop().unwrap()
    }
    fn declare(&mut self, name: &str, b: Binding) -> Result<(), LowerError> {
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            return Err(LowerError::new(format!(
                "E_M1_REDECLARE: redeclaration of `{name}` in the same scope"
            )));
        }
        scope.insert(name.to_string(), b);
        Ok(())
    }
    fn lookup(&self, name: &str) -> Option<&Binding> {
        for scope in self.scopes.iter().rev() {
            if let Some(b) = scope.get(name) {
                return Some(b);
            }
        }
        None
    }
    fn lookup_mut(&mut self, name: &str) -> Option<&mut Binding> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(b) = scope.get_mut(name) {
                return Some(b);
            }
        }
        None
    }
    fn snapshot(&self) -> BTreeMap<String, Binding> {
        let mut out = BTreeMap::new();
        for scope in &self.scopes {
            for (k, v) in scope {
                out.insert(k.clone(), v.clone());
            }
        }
        out
    }
    fn restore_visible(&mut self, snap: &BTreeMap<String, Binding>) {
        // update existing visible bindings to snapshot values (for merge)
        for scope in self.scopes.iter_mut() {
            for (name, binding) in scope.iter_mut() {
                if let Some(s) = snap.get(name) {
                    *binding = s.clone();
                }
            }
        }
    }
}

struct FnBuilder<'a> {
    _name: &'a str,
    sig: &'a FuncSig,
    sigs: &'a BTreeMap<String, FuncSig>,
    _params: &'a [String],
    blocks: Vec<Block>,
    cur: usize,
    next_value: usize,
    terminated: bool,
}

impl<'a> FnBuilder<'a> {
    fn new(
        name: &'a str,
        params: &'a [String],
        sig: &'a FuncSig,
        sigs: &'a BTreeMap<String, FuncSig>,
    ) -> Self {
        Self {
            _name: name,
            sig,
            sigs,
            _params: params,
            blocks: vec![Block {
                id: "b0".to_string(),
                phis: vec![],
                instrs: vec![],
                term: Term::Unreachable,
            }],
            cur: 0,
            next_value: 0,
            terminated: false,
        }
    }
    fn new_block(&mut self) -> usize {
        let id = self.blocks.len();
        self.blocks.push(Block {
            id: format!("b{id}"),
            phis: vec![],
            instrs: vec![],
            term: Term::Unreachable,
        });
        id
    }
    fn set_term(&mut self, term: Term) {
        self.blocks[self.cur].term = term;
        self.terminated = true;
    }
    fn emit(&mut self, instr: Instr) -> Option<Operand> {
        let dst = instr.dst().map(|s| {
            let n: usize = s[2..].parse().unwrap();
            Operand::Value(n)
        });
        self.blocks[self.cur].instrs.push(instr);
        dst
    }
    fn fresh_value(&mut self) -> (usize, String) {
        let n = self.next_value;
        self.next_value += 1;
        (n, format!("%v{n}"))
    }
    fn const_i64(&mut self, v: i64) -> Operand {
        let (_, dst) = self.fresh_value();
        self.emit(Instr::Const {
            dst: dst.clone(),
            ty: Type::I64,
            value: ConstValue::I64(v),
        });
        Operand::Value(dst[2..].parse().unwrap())
    }
    fn const_i1(&mut self, v: bool) -> Operand {
        let (_, dst) = self.fresh_value();
        self.emit(Instr::Const {
            dst: dst.clone(),
            ty: Type::I1,
            value: ConstValue::I1(v),
        });
        Operand::Value(dst[2..].parse().unwrap())
    }
}

#[derive(Clone, Debug)]
enum Fall {
    None,
    Unit,
    Value(Operand, Type),
}

impl<'a> FnBuilder<'a> {
    fn lower_if(
        &mut self,
        env: &mut Env,
        cond: Operand,
        then_block: &AstBlock,
        else_branch: Option<&ElseBranch>,
    ) -> Result<bool, LowerError> {
        let then_id = self.new_block();
        let else_id = self.new_block();
        // condbr from current
        let cond_s = cond.as_str();
        self.set_term(Term::CondBr {
            cond: cond_s,
            then_label: format!("b{then_id}"),
            else_label: format!("b{else_id}"),
        });

        // then
        let pre = env.snapshot();
        self.cur = then_id;
        self.terminated = false;
        let _then_fall = self.lower_block_value(then_block, env, false)?;
        let then_end = self.cur;
        let then_terminated = self.terminated;
        let then_env = env.snapshot();

        // else
        env.restore_visible(&pre);
        // restore only names visible; but new names declared in then scope were popped. snapshot/restore is fine since scopes popped.
        self.cur = else_id;
        self.terminated = false;
        let _else_fall = match else_branch {
            Some(ElseBranch::Block(b)) => self.lower_block_value(b, env, false)?,
            Some(ElseBranch::If(stmt)) => self.lower_if_stmt_value(stmt, env)?,
            None => Fall::Unit,
        };
        let else_end = self.cur;
        let else_terminated = self.terminated;
        let else_env = env.snapshot();

        match (then_terminated, else_terminated) {
            (true, true) => {
                // no fallthrough, no merge block
                // env should be irrelevant to caller since dead
                Ok(false)
            }
            (false, true) => {
                // only then falls through
                env.restore_visible(&then_env);
                self.cur = then_end;
                self.terminated = false;
                Ok(true)
            }
            (true, false) => {
                env.restore_visible(&else_env);
                self.cur = else_end;
                self.terminated = false;
                Ok(true)
            }
            (false, false) => {
                // merge
                let merge_id = self.new_block();
                // branch then_end -> merge
                self.cur = then_end;
                self.terminated = false;
                self.set_term(Term::Br {
                    label: format!("b{merge_id}"),
                });
                // branch else_end -> merge
                self.cur = else_end;
                self.terminated = false;
                self.set_term(Term::Br {
                    label: format!("b{merge_id}"),
                });
                // build phis in merge for visible names that differ
                self.cur = merge_id;
                self.terminated = false;
                // collect visible names from pre-snapshot (names in outer scopes)
                let mut names: Vec<String> = pre.keys().cloned().collect();
                // stable order by name for determinism
                names.sort();
                for name in names {
                    let tval = then_env.get(&name);
                    let eval = else_env.get(&name);
                    if let (Some(tb), Some(eb)) = (tval, eval) {
                        if tb.op.as_str() != eb.op.as_str() || tb.ty != eb.ty {
                            if tb.ty != eb.ty {
                                return Err(LowerError::new(format!(
                                    "type mismatch for `{name}` across if branches"
                                )));
                            }
                            let (_, dst) = self.fresh_value();
                            let phi = Phi {
                                dst: dst.clone(),
                                ty: tb.ty,
                                inputs: vec![
                                    PhiInput {
                                        label: format!("b{then_end}"),
                                        value: tb.op.as_str(),
                                    },
                                    PhiInput {
                                        label: format!("b{else_end}"),
                                        value: eb.op.as_str(),
                                    },
                                ],
                            };
                            // inputs must be in ascending numeric label order
                            let mut inputs = phi.inputs.clone();
                            inputs.sort_by(|a, b| {
                                let ai: usize = a.label[1..].parse().unwrap();
                                let bi: usize = b.label[1..].parse().unwrap();
                                ai.cmp(&bi)
                            });
                            self.blocks[merge_id].phis.push(Phi { inputs, ..phi });
                            env.lookup_mut(&name).unwrap().op =
                                Operand::Value(dst[2..].parse().unwrap());
                        } else {
                            // same operand, keep
                            env.lookup_mut(&name).unwrap().op = tb.op.clone();
                        }
                    }
                }
                Ok(true)
            }
        }
    }

    fn lower_if_stmt_value(&mut self, stmt: &Stmt, env: &mut Env) -> Result<Fall, LowerError> {
        match &stmt.kind {
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let (cond_op, cond_ty) = self.lower_expr(cond, env, Some(Type::I1))?;
                if cond_ty != Type::I1 {
                    return Err(LowerError::new("if condition must be i1"));
                }
                let falls = self.lower_if(env, cond_op, then_block, else_branch.as_ref())?;
                if falls {
                    Ok(Fall::Unit)
                } else {
                    Ok(Fall::None)
                }
            }
            _ => Err(LowerError::new("invalid else-if branch")),
        }
    }

    fn lower_block_value(
        &mut self,
        block: &AstBlock,
        env: &mut Env,
        is_func_body: bool,
    ) -> Result<Fall, LowerError> {
        env.push();
        let mut fall = Fall::Unit;
        let mut dead = false;
        if block.stmts.is_empty() {
            fall = Fall::Unit;
        } else {
            for (i, stmt) in block.stmts.iter().enumerate() {
                let last = i + 1 == block.stmts.len();
                if dead {
                    self.check_dead_stmt(stmt, env)?;
                    continue;
                }
                match &stmt.kind {
                    StmtKind::Local { name, value } => {
                        let (op, ty) = self.lower_expr(value, env, None)?;
                        if ty == Type::Unit {
                            return Err(LowerError::new(format!("cannot bind `{name}` to unit")));
                        }
                        env.declare(
                            name,
                            Binding {
                                ty,
                                op,
                                mutable: true,
                            },
                        )?;
                        fall = Fall::Unit;
                    }
                    StmtKind::Const { name, value } => {
                        let (op, ty) = self.lower_expr(value, env, None)?;
                        if ty == Type::Unit {
                            return Err(LowerError::new(format!("cannot bind `{name}` to unit")));
                        }
                        env.declare(
                            name,
                            Binding {
                                ty,
                                op,
                                mutable: false,
                            },
                        )?;
                        fall = Fall::Unit;
                    }
                    StmtKind::Assign { target, value } => {
                        match target {
                            AssignTarget::Name(name) => {
                                let (existing_ty, mutable) = {
                                    let b = env.lookup(name).ok_or_else(|| {
                                        LowerError::new(format!("E_UNDEFINED: `{name}`"))
                                    })?;
                                    (b.ty, b.mutable)
                                };
                                if !mutable {
                                    return Err(LowerError::new(format!(
                                        "cannot assign to const `{name}`"
                                    )));
                                }
                                let (op, ty) = self.lower_expr(value, env, Some(existing_ty))?;
                                if ty != existing_ty {
                                    return Err(LowerError::new(format!(
                                        "type mismatch assigning `{name}`"
                                    )));
                                }
                                env.lookup_mut(name).unwrap().op = op;
                            }
                            AssignTarget::Index { .. } => {
                                return Err(LowerError::new(
                                    "index assignment is not supported in M1",
                                ))
                            }
                        }
                        fall = Fall::Unit;
                    }
                    StmtKind::Return(value) => {
                        let ret_op = match value {
                            Some(e) => {
                                let (op, ty) = self.lower_expr(e, env, Some(self.sig.ret))?;
                                if ty != self.sig.ret {
                                    return Err(LowerError::new("return type mismatch"));
                                }
                                Some(op.as_str())
                            }
                            None => {
                                if self.sig.ret != Type::Unit {
                                    return Err(LowerError::new("missing return value"));
                                }
                                None
                            }
                        };
                        self.set_term(Term::Ret { value: ret_op });
                        dead = true;
                        fall = Fall::None;
                    }
                    StmtKind::If {
                        cond,
                        then_block,
                        else_branch,
                    } => {
                        let (cond_op, cond_ty) = self.lower_expr(cond, env, Some(Type::I1))?;
                        if cond_ty != Type::I1 {
                            return Err(LowerError::new("if condition must be i1"));
                        }
                        let falls =
                            self.lower_if(env, cond_op, then_block, else_branch.as_ref())?;
                        if !falls {
                            dead = true;
                            fall = Fall::None;
                        } else {
                            fall = Fall::Unit;
                        }
                    }
                    StmtKind::Expr(expr) => {
                        // Special case: unit-returning call as statement expression.
                        if let Some(name) = call_name(expr) {
                            if let Some(csig) = self.sigs.get(&name) {
                                if csig.ret == Type::Unit {
                                    let (op_opt, ty) = self.lower_expr_call(expr, env)?;
                                    debug_assert!(op_opt.is_none() && ty == Type::Unit);
                                    fall = Fall::Unit;
                                    continue;
                                }
                            }
                        }
                        let (op, ty) = self.lower_expr(expr, env, None)?;
                        fall = if last {
                            Fall::Value(op, ty)
                        } else {
                            Fall::Unit
                        };
                    }
                    StmtKind::While { .. } => {
                        return Err(LowerError::new(
                            "`while` is not supported in L2 acyclic lowering (OD-5 not ratified)",
                        ))
                    }
                    StmtKind::Break => {
                        return Err(LowerError::new(
                            "`break` is not supported in L2 acyclic lowering",
                        ))
                    }
                    StmtKind::Continue => {
                        return Err(LowerError::new(
                            "`continue` is not supported in L2 acyclic lowering",
                        ))
                    }
                    StmtKind::Iter { .. } => {
                        return Err(LowerError::new("`for`/iter is not supported in M1"))
                    }
                    StmtKind::Emit(_) => {
                        return Err(LowerError::new("`emit`/`>` is not supported in M1"))
                    }
                    StmtKind::FuncDecl { .. } => {
                        return Err(LowerError::new(
                            "nested function declarations are not supported in M1",
                        ))
                    }
                }
            }
        }
        env.pop();
        if is_func_body {
            match fall {
                Fall::None => Ok(Fall::None),
                Fall::Unit => {
                    if self.sig.ret != Type::Unit {
                        return Err(LowerError::new(
                            "function falls through with unit but return type is not unit",
                        ));
                    }
                    self.set_term(Term::Ret { value: None });
                    Ok(Fall::None)
                }
                Fall::Value(op, ty) => {
                    if self.sig.ret == Type::Unit {
                        // A final expression producing a value in a unit function is a type mismatch.
                        return Err(LowerError::new(
                            "function falls through with a value but return type is unit",
                        ));
                    }
                    if ty != self.sig.ret {
                        return Err(LowerError::new("fallthrough type mismatch"));
                    }
                    self.set_term(Term::Ret {
                        value: Some(op.as_str()),
                    });
                    Ok(Fall::None)
                }
            }
        } else {
            Ok(fall)
        }
    }
}

fn call_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Ident(name) => Some(name.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn lower_function(
    name: &str,
    params: &[String],
    body: &FuncBody,
    sig: &FuncSig,
    sigs: &BTreeMap<String, FuncSig>,
) -> Result<Function, LowerError> {
    let mut builder = FnBuilder::new(name, params, sig, sigs);
    let mut env = Env::new();
    for (i, p) in params.iter().enumerate() {
        env.declare(
            p,
            Binding {
                ty: sig.params[i],
                op: Operand::Param(i),
                mutable: true,
            },
        )?;
    }
    let _ = builder.lower_block_value(
        match body {
            FuncBody::Block(b) => b,
            FuncBody::Expr(_) => {
                return Err(LowerError::new("M1 requires function body to be a block"))
            }
        },
        &mut env,
        true,
    )?;
    let mut func = Function {
        name: name.to_string(),
        params: params
            .iter()
            .enumerate()
            .map(|(i, _)| Param {
                name: format!("%p{i}"),
                ty: sig.params[i],
            })
            .collect(),
        ret: sig.ret,
        blocks: builder.blocks,
    };
    renumber_values(&mut func);
    Ok(func)
}

fn renumber_values(func: &mut Function) {
    use std::collections::HashMap;
    let mut map: HashMap<String, String> = HashMap::new();
    let mut next = 0usize;
    for block in &func.blocks {
        for phi in &block.phis {
            map.insert(phi.dst.clone(), format!("%v{next}"));
            next += 1;
        }
        for instr in &block.instrs {
            if let Some(dst) = instr.dst() {
                map.insert(dst.to_string(), format!("%v{next}"));
                next += 1;
            }
        }
    }
    let remap = |s: &str, map: &HashMap<String, String>| -> String {
        map.get(s).cloned().unwrap_or_else(|| s.to_string())
    };
    for block in &mut func.blocks {
        for phi in &mut block.phis {
            phi.dst = remap(&phi.dst, &map);
            for input in &mut phi.inputs {
                input.value = remap(&input.value, &map);
            }
        }
        for instr in &mut block.instrs {
            match instr {
                Instr::Const { dst, .. } => *dst = remap(dst, &map),
                Instr::Neg { dst, arg } => {
                    *dst = remap(dst, &map);
                    *arg = remap(arg, &map);
                }
                Instr::Binop { dst, lhs, rhs, .. } => {
                    *dst = remap(dst, &map);
                    *lhs = remap(lhs, &map);
                    *rhs = remap(rhs, &map);
                }
                Instr::Cmp { dst, lhs, rhs, .. } => {
                    *dst = remap(dst, &map);
                    *lhs = remap(lhs, &map);
                    *rhs = remap(rhs, &map);
                }
                Instr::Call { dst, args, .. } => {
                    if let Some(dst) = dst {
                        *dst = remap(dst, &map);
                    }
                    for a in args {
                        *a = remap(a, &map);
                    }
                }
            }
        }
        match &mut block.term {
            Term::Ret { value: Some(v) } => *v = remap(v, &map),
            Term::CondBr { cond, .. } => *cond = remap(cond, &map),
            Term::Ret { value: None } | Term::Br { .. } | Term::Unreachable => {}
        }
    }
}

impl<'a> FnBuilder<'a> {
    fn lower_expr(
        &mut self,
        expr: &Expr,
        env: &mut Env,
        _expected: Option<Type>,
    ) -> Result<(Operand, Type), LowerError> {
        match &expr.kind {
            ExprKind::IntLit(v) => Ok((self.const_i64(*v), Type::I64)),
            ExprKind::BoolLit(v) => Ok((self.const_i1(*v), Type::I1)),
            ExprKind::NoneLit => Err(LowerError::new("`none` is not a supported M1 value")),
            ExprKind::FloatLit(_) => Err(LowerError::new("float literals are not supported in M1")),
            ExprKind::StrLit(_) => Err(LowerError::new("string literals are not supported in M1")),
            ExprKind::Ident(name) => {
                let b = env.lookup(name).ok_or_else(|| {
                    if self.sigs.contains_key(name) {
                        LowerError::new(format!("function `{name}` is not a value in M1"))
                    } else {
                        LowerError::new(format!("E_UNDEFINED: `{name}`"))
                    }
                })?;
                Ok((b.op.clone(), b.ty))
            }
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Neg => {
                    let (arg, ty) = self.lower_expr(operand, env, Some(Type::I64))?;
                    if ty != Type::I64 {
                        return Err(LowerError::new("neg expects i64"));
                    }
                    let (_, dst) = self.fresh_value();
                    self.emit(Instr::Neg {
                        dst: dst.clone(),
                        arg: arg.as_str(),
                    });
                    Ok((Operand::Value(dst[2..].parse().unwrap()), Type::I64))
                }
                UnaryOp::Not => {
                    let (arg, ty) = self.lower_expr(operand, env, Some(Type::I1))?;
                    if ty != Type::I1 {
                        return Err(LowerError::new("not expects i1"));
                    }
                    // lower not x as x == false
                    let f = self.const_i1(false);
                    let (_, dst) = self.fresh_value();
                    self.emit(Instr::Cmp {
                        dst: dst.clone(),
                        op: CmpOp::Eq,
                        lhs: arg.as_str(),
                        rhs: f.as_str(),
                    });
                    Ok((Operand::Value(dst[2..].parse().unwrap()), Type::I1))
                }
            },
            ExprKind::Binary { op, lhs, rhs, .. } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::FloorDiv | BinOp::Mod => {
                    let (l, lt) = self.lower_expr(lhs, env, Some(Type::I64))?;
                    let (r, rt) = self.lower_expr(rhs, env, Some(Type::I64))?;
                    if lt != Type::I64 || rt != Type::I64 {
                        return Err(LowerError::new("arithmetic expects i64"));
                    }
                    let sop = match op {
                        BinOp::Add => SBinOp::Add,
                        BinOp::Sub => SBinOp::Sub,
                        BinOp::Mul => SBinOp::Mul,
                        BinOp::FloorDiv => SBinOp::FloorDiv,
                        BinOp::Mod => SBinOp::Mod,
                        _ => unreachable!(),
                    };
                    let (_, dst) = self.fresh_value();
                    self.emit(Instr::Binop {
                        dst: dst.clone(),
                        op: sop,
                        lhs: l.as_str(),
                        rhs: r.as_str(),
                    });
                    Ok((Operand::Value(dst[2..].parse().unwrap()), Type::I64))
                }
                BinOp::Div | BinOp::Pow => Err(LowerError::new(format!(
                    "operator `{}` is not supported in M1",
                    op.symbol()
                ))),
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    let (l, lt) = self.lower_expr(lhs, env, Some(Type::I64))?;
                    let (r, rt) = self.lower_expr(rhs, env, Some(Type::I64))?;
                    if lt != Type::I64 || rt != Type::I64 {
                        return Err(LowerError::new("comparison expects i64"));
                    }
                    let cop = match op {
                        BinOp::Lt => CmpOp::Lt,
                        BinOp::Le => CmpOp::Le,
                        BinOp::Gt => CmpOp::Gt,
                        BinOp::Ge => CmpOp::Ge,
                        _ => unreachable!(),
                    };
                    let (_, dst) = self.fresh_value();
                    self.emit(Instr::Cmp {
                        dst: dst.clone(),
                        op: cop,
                        lhs: l.as_str(),
                        rhs: r.as_str(),
                    });
                    Ok((Operand::Value(dst[2..].parse().unwrap()), Type::I1))
                }
                BinOp::Eq | BinOp::Ne => {
                    let (l, lt) = self.lower_expr(lhs, env, None)?;
                    let (r, rt) = self.lower_expr(rhs, env, Some(lt))?;
                    if lt != rt {
                        return Err(LowerError::new("equality operands must have same type"));
                    }
                    if lt == Type::Unit {
                        return Err(LowerError::new("unit cannot be compared"));
                    }
                    let cop = match op {
                        BinOp::Eq => CmpOp::Eq,
                        BinOp::Ne => CmpOp::Ne,
                        _ => unreachable!(),
                    };
                    let (_, dst) = self.fresh_value();
                    self.emit(Instr::Cmp {
                        dst: dst.clone(),
                        op: cop,
                        lhs: l.as_str(),
                        rhs: r.as_str(),
                    });
                    Ok((Operand::Value(dst[2..].parse().unwrap()), Type::I1))
                }
                BinOp::And => self.lower_short_circuit(lhs, rhs, env, true),
                BinOp::Or => self.lower_short_circuit(lhs, rhs, env, false),
                BinOp::In => Err(LowerError::new("`in` is not supported in M1")),
                BinOp::Coalesce => Err(LowerError::new("`??` is not supported in M1")),
            },
            ExprKind::Call { .. } => {
                let (op, ty) = self.lower_expr_call(expr, env)?;
                let op = op.ok_or_else(|| {
                    LowerError::new("unit-returning call cannot be used as a value")
                })?;
                Ok((op, ty))
            }
            ExprKind::If { .. } => Err(LowerError::new("`if` expression is not supported in M1")),
            ExprKind::Block(_) => Err(LowerError::new("block expression is not supported in M1")),
            ExprKind::List(_)
            | ExprKind::Dict(_)
            | ExprKind::Range { .. }
            | ExprKind::Pipe { .. }
            | ExprKind::Index { .. }
            | ExprKind::Lambda { .. }
            | ExprKind::Reduction { .. } => {
                Err(LowerError::new("expression form is not supported in M1"))
            }
        }
    }

    fn lower_expr_call(
        &mut self,
        expr: &Expr,
        env: &mut Env,
    ) -> Result<(Option<Operand>, Type), LowerError> {
        let (callee, args) = match &expr.kind {
            ExprKind::Call { callee, args } => (callee, args),
            _ => unreachable!(),
        };
        let name = match &callee.kind {
            ExprKind::Ident(n) => n.clone(),
            _ => {
                return Err(LowerError::new(
                    "only direct named calls are supported in M1",
                ))
            }
        };
        let sig = self
            .sigs
            .get(&name)
            .ok_or_else(|| LowerError::new(format!("unknown function `{name}`")))?
            .clone();
        if args.len() != sig.params.len() {
            return Err(LowerError::new(format!(
                "call to `{name}` expects {} args, got {}",
                sig.params.len(),
                args.len()
            )));
        }
        let mut arg_ops = Vec::new();
        for (arg, pty) in args.iter().zip(sig.params.iter()) {
            let (op, ty) = self.lower_expr(arg, env, Some(*pty))?;
            if ty != *pty {
                return Err(LowerError::new("call argument type mismatch"));
            }
            arg_ops.push(op.as_str());
        }
        if sig.ret == Type::Unit {
            self.emit(Instr::Call {
                dst: None,
                func: name,
                args: arg_ops,
            });
            Ok((None, Type::Unit))
        } else {
            let (_, dst) = self.fresh_value();
            self.emit(Instr::Call {
                dst: Some(dst.clone()),
                func: name,
                args: arg_ops,
            });
            Ok((Some(Operand::Value(dst[2..].parse().unwrap())), sig.ret))
        }
    }

    fn lower_short_circuit(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        env: &mut Env,
        is_and: bool,
    ) -> Result<(Operand, Type), LowerError> {
        let (lhs_op, lhs_ty) = self.lower_expr(lhs, env, Some(Type::I1))?;
        if lhs_ty != Type::I1 {
            return Err(LowerError::new("logical operator expects i1"));
        }
        let rhs_block = self.new_block();
        let short_block = self.new_block();
        let merge_block = self.new_block();
        // is_and: if lhs then eval rhs else short(false)
        // is_or:  if lhs then short(true) else eval rhs
        let (then_label, else_label) = if is_and {
            (format!("b{rhs_block}"), format!("b{short_block}"))
        } else {
            (format!("b{short_block}"), format!("b{rhs_block}"))
        };
        self.set_term(Term::CondBr {
            cond: lhs_op.as_str(),
            then_label,
            else_label,
        });
        // short block
        self.cur = short_block;
        self.terminated = false;
        let short_val = self.const_i1(!is_and); // and=>false, or=>true
        let short_end = self.cur;
        self.set_term(Term::Br {
            label: format!("b{merge_block}"),
        });
        // rhs block
        self.cur = rhs_block;
        self.terminated = false;
        let (rhs_op, rhs_ty) = self.lower_expr(rhs, env, Some(Type::I1))?;
        if rhs_ty != Type::I1 {
            return Err(LowerError::new("logical operator expects i1"));
        }
        let rhs_end = self.cur;
        self.set_term(Term::Br {
            label: format!("b{merge_block}"),
        });
        // merge
        self.cur = merge_block;
        self.terminated = false;
        let (_, dst) = self.fresh_value();
        let mut inputs = vec![
            PhiInput {
                label: format!("b{short_end}"),
                value: short_val.as_str(),
            },
            PhiInput {
                label: format!("b{rhs_end}"),
                value: rhs_op.as_str(),
            },
        ];
        inputs.sort_by(|a, b| {
            a.label[1..]
                .parse::<usize>()
                .unwrap()
                .cmp(&b.label[1..].parse::<usize>().unwrap())
        });
        self.blocks[merge_block].phis.push(Phi {
            dst: dst.clone(),
            ty: Type::I1,
            inputs,
        });
        Ok((Operand::Value(dst[2..].parse().unwrap()), Type::I1))
    }

    fn check_dead_stmt(&mut self, stmt: &Stmt, env: &mut Env) -> Result<(), LowerError> {
        // Dead segment: no SSA emitted, but local scope/type/const/name diagnostics apply.
        match &stmt.kind {
            StmtKind::Local { name, value } | StmtKind::Const { name, value } => {
                let ty = self.infer_type_expr_dead(value, env)?;
                if ty == Type::Unit {
                    return Err(LowerError::new(format!("cannot bind `{name}` to unit")));
                }
                env.declare(
                    name,
                    Binding {
                        ty,
                        op: Operand::Value(usize::MAX),
                        mutable: matches!(stmt.kind, StmtKind::Local { .. }),
                    },
                )?;
            }
            StmtKind::Assign { target, value } => match target {
                AssignTarget::Name(name) => {
                    let (existing_ty, mutable) = {
                        let b = env
                            .lookup(name)
                            .ok_or_else(|| LowerError::new(format!("E_UNDEFINED: `{name}`")))?;
                        (b.ty, b.mutable)
                    };
                    if !mutable {
                        return Err(LowerError::new(format!("cannot assign to const `{name}`")));
                    }
                    let ty = self.infer_type_expr_dead(value, env)?;
                    if ty != existing_ty {
                        return Err(LowerError::new("type mismatch in assignment"));
                    }
                }
                AssignTarget::Index { .. } => {
                    return Err(LowerError::new("index assignment is not supported in M1"))
                }
            },
            StmtKind::Return(value) => {
                if let Some(e) = value {
                    let ty = self.infer_type_expr_dead(e, env)?;
                    if ty != self.sig.ret {
                        return Err(LowerError::new("return type mismatch"));
                    }
                } else if self.sig.ret != Type::Unit {
                    return Err(LowerError::new("missing return value"));
                }
            }
            StmtKind::Expr(expr) => {
                if let ExprKind::Call { callee, .. } = &expr.kind {
                    if let ExprKind::Ident(name) = &callee.kind {
                        if let Some(sig) = self.sigs.get(name) {
                            if sig.ret == Type::Unit {
                                self.infer_dead_call_stmt(expr, env)?;
                                return Ok(());
                            }
                        }
                    }
                }
                self.infer_type_expr_dead(expr, env)?;
            }
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let ty = self.infer_type_expr_dead(cond, env)?;
                if ty != Type::I1 {
                    return Err(LowerError::new("if condition must be i1"));
                }
                self.check_dead_block(then_block, env)?;
                match else_branch {
                    Some(ElseBranch::Block(b)) => {
                        self.check_dead_block(b, env)?;
                    }
                    Some(ElseBranch::If(s)) => {
                        self.check_dead_stmt(s, env)?;
                    }
                    None => {}
                }
            }
            StmtKind::Break => {
                return Err(LowerError::new(
                    "`break` is not supported in L2 acyclic lowering",
                ))
            }
            StmtKind::Continue => {
                return Err(LowerError::new(
                    "`continue` is not supported in L2 acyclic lowering",
                ))
            }
            StmtKind::While { .. } => {
                return Err(LowerError::new(
                    "`while` is not supported in L2 acyclic lowering (OD-5 not ratified)",
                ))
            }
            StmtKind::Iter { .. } => {
                return Err(LowerError::new("`for`/iter is not supported in M1"))
            }
            StmtKind::Emit(_) => return Err(LowerError::new("`emit`/`>` is not supported in M1")),
            StmtKind::FuncDecl { .. } => {
                return Err(LowerError::new(
                    "nested function declarations are not supported in M1",
                ))
            }
        }
        Ok(())
    }
    fn check_dead_block(&mut self, block: &AstBlock, env: &mut Env) -> Result<(), LowerError> {
        env.push();
        for stmt in &block.stmts {
            self.check_dead_stmt(stmt, env)?;
        }
        env.pop();
        Ok(())
    }
    fn infer_dead_call_stmt(&self, expr: &Expr, env: &Env) -> Result<(), LowerError> {
        let (callee, args) = match &expr.kind {
            ExprKind::Call { callee, args } => (callee, args),
            _ => unreachable!(),
        };
        let name = match &callee.kind {
            ExprKind::Ident(n) => n.clone(),
            _ => {
                return Err(LowerError::new(
                    "only direct named calls are supported in M1",
                ))
            }
        };
        let sig = self
            .sigs
            .get(&name)
            .ok_or_else(|| LowerError::new(format!("unknown function `{name}`")))?;
        if args.len() != sig.params.len() {
            return Err(LowerError::new("call arity mismatch"));
        }
        for (arg, pty) in args.iter().zip(sig.params.iter()) {
            let t = self.infer_type_expr_dead(arg, env)?;
            if t != *pty {
                return Err(LowerError::new("call argument type mismatch"));
            }
        }
        Ok(())
    }

    fn infer_type_expr_dead(&self, expr: &Expr, env: &Env) -> Result<Type, LowerError> {
        match &expr.kind {
            ExprKind::IntLit(_) => Ok(Type::I64),
            ExprKind::BoolLit(_) => Ok(Type::I1),
            ExprKind::Ident(name) => {
                if let Some(b) = env.lookup(name) {
                    Ok(b.ty)
                } else if self.sigs.contains_key(name) {
                    Err(LowerError::new(format!(
                        "function `{name}` is not a value in M1"
                    )))
                } else {
                    Err(LowerError::new(format!("E_UNDEFINED: `{name}`")))
                }
            }
            ExprKind::Unary { op, operand } => {
                let t = self.infer_type_expr_dead(operand, env)?;
                match op {
                    UnaryOp::Neg => {
                        if t != Type::I64 {
                            return Err(LowerError::new("neg expects i64"));
                        }
                        Ok(Type::I64)
                    }
                    UnaryOp::Not => {
                        if t != Type::I1 {
                            return Err(LowerError::new("not expects i1"));
                        }
                        Ok(Type::I1)
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs, .. } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::FloorDiv | BinOp::Mod => {
                    if self.infer_type_expr_dead(lhs, env)? != Type::I64
                        || self.infer_type_expr_dead(rhs, env)? != Type::I64
                    {
                        return Err(LowerError::new("arithmetic expects i64"));
                    }
                    Ok(Type::I64)
                }
                BinOp::Div | BinOp::Pow => Err(LowerError::new(format!(
                    "operator `{}` is not supported in M1",
                    op.symbol()
                ))),
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    if self.infer_type_expr_dead(lhs, env)? != Type::I64
                        || self.infer_type_expr_dead(rhs, env)? != Type::I64
                    {
                        return Err(LowerError::new("comparison expects i64"));
                    }
                    Ok(Type::I1)
                }
                BinOp::Eq | BinOp::Ne => {
                    let lt = self.infer_type_expr_dead(lhs, env)?;
                    let rt = self.infer_type_expr_dead(rhs, env)?;
                    if lt != rt {
                        return Err(LowerError::new("equality operands must have same type"));
                    }
                    if lt == Type::Unit {
                        return Err(LowerError::new("unit cannot be compared"));
                    }
                    Ok(Type::I1)
                }
                BinOp::And | BinOp::Or => {
                    if self.infer_type_expr_dead(lhs, env)? != Type::I1
                        || self.infer_type_expr_dead(rhs, env)? != Type::I1
                    {
                        return Err(LowerError::new("logical operator expects i1"));
                    }
                    Ok(Type::I1)
                }
                BinOp::In => Err(LowerError::new("`in` is not supported in M1")),
                BinOp::Coalesce => Err(LowerError::new("`??` is not supported in M1")),
            },
            ExprKind::Call { callee, args } => {
                let name = match &callee.kind {
                    ExprKind::Ident(n) => n.clone(),
                    _ => {
                        return Err(LowerError::new(
                            "only direct named calls are supported in M1",
                        ))
                    }
                };
                let sig = self
                    .sigs
                    .get(&name)
                    .ok_or_else(|| LowerError::new(format!("unknown function `{name}`")))?;
                if args.len() != sig.params.len() {
                    return Err(LowerError::new("call arity mismatch"));
                }
                for (arg, pty) in args.iter().zip(sig.params.iter()) {
                    let t = self.infer_type_expr_dead(arg, env)?;
                    if t != *pty {
                        return Err(LowerError::new("call argument type mismatch"));
                    }
                }
                if sig.ret == Type::Unit {
                    return Err(LowerError::new(
                        "unit-returning call cannot be used as a value",
                    ));
                }
                Ok(sig.ret)
            }
            ExprKind::NoneLit => Err(LowerError::new("`none` is not a supported M1 value")),
            ExprKind::FloatLit(_) => Err(LowerError::new("float literals are not supported in M1")),
            ExprKind::StrLit(_) => Err(LowerError::new("string literals are not supported in M1")),
            ExprKind::If { .. } => Err(LowerError::new("`if` expression is not supported in M1")),
            ExprKind::Block(_) => Err(LowerError::new("block expression is not supported in M1")),
            ExprKind::List(_)
            | ExprKind::Dict(_)
            | ExprKind::Range { .. }
            | ExprKind::Pipe { .. }
            | ExprKind::Index { .. }
            | ExprKind::Lambda { .. }
            | ExprKind::Reduction { .. } => {
                Err(LowerError::new("expression form is not supported in M1"))
            }
        }
    }
}
