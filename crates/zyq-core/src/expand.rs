//! `zyq expand`: desugared form and explicit execution plan.
//!
//! The analysis is purely syntactic: it never evaluates the program, never
//! calls a user function, and prints `unknown` instead of guessing when a
//! property depends on runtime values.

use std::collections::HashSet;

use crate::ast::{
    format_float, AssignTarget, BinOp, Block, ElseBranch, Expr, ExprKind, FuncBody, IterBody,
    Program, ReduceOp, Stmt, StmtKind, StringPiece, UnaryOp,
};

#[derive(Clone, Copy)]
enum Certainty {
    Static,
    ValueDependent,
}

struct Fact {
    certainty: Certainty,
    text: String,
}

fn static_fact(text: impl Into<String>) -> Fact {
    Fact {
        certainty: Certainty::Static,
        text: text.into(),
    }
}

fn value_fact(text: impl Into<String>) -> Fact {
    Fact {
        certainty: Certainty::ValueDependent,
        text: text.into(),
    }
}

/// Renders the desugared form and the plan of a whole program.
pub fn expand_program(program: &Program) -> String {
    let mut declared = HashSet::new();
    for stmt in &program.stmts {
        collect_declared_stmt(stmt, &mut declared);
    }
    let mut out = String::new();
    for (index, stmt) in program.stmts.iter().enumerate() {
        out.push_str(&format!("# {}\n", index + 1));
        out.push_str(&format!("form: {}\n", stmt_sexpr(stmt)));
        let mut facts = Vec::new();
        plan_stmt(stmt, &mut facts, &declared);
        out.push_str("plan:\n");
        if facts.is_empty() {
            out.push_str("  - [static] O(1) statement\n");
        }
        for fact in facts {
            let tag = match fact.certainty {
                Certainty::Static => "static",
                Certainty::ValueDependent => "value-dependent",
            };
            out.push_str(&format!("  - [{tag}] {}\n", fact.text));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Desugared form (S-expressions)
// ---------------------------------------------------------------------------

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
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

fn stmt_sexpr(stmt: &Stmt) -> String {
    match &stmt.kind {
        StmtKind::Emit(exprs) => format!(
            "(emit {})",
            exprs.iter().map(expr_sexpr).collect::<Vec<_>>().join(" ")
        ),
        StmtKind::Const { name, value } => format!("(const {name} {})", expr_sexpr(value)),
        StmtKind::Local { name, value } => format!("(local {name} {})", expr_sexpr(value)),
        StmtKind::FuncDecl { name, params, body } => {
            format!("(func {name} ({}) {})", params.join(" "), body_sexpr(body))
        }
        StmtKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            let mut text = format!("(if {} {}", expr_sexpr(cond), block_sexpr(then_block));
            match else_branch {
                Some(ElseBranch::Block(block)) => {
                    text.push(' ');
                    text.push_str(&block_sexpr(block));
                }
                Some(ElseBranch::If(stmt)) => {
                    text.push(' ');
                    text.push_str(&stmt_sexpr(stmt));
                }
                None => {}
            }
            text.push(')');
            text
        }
        StmtKind::While { cond, body } => {
            format!("(while {} {})", expr_sexpr(cond), block_sexpr(body))
        }
        StmtKind::Iter { var, source, body } => format!(
            "(iter {var} {} {})",
            expr_sexpr(source),
            match body {
                IterBody::Block(block) => block_sexpr(block),
                IterBody::Stmt(stmt) => stmt_sexpr(stmt),
            }
        ),
        StmtKind::Return(value) => match value {
            Some(value) => format!("(return {})", expr_sexpr(value)),
            None => "(return)".to_string(),
        },
        StmtKind::Break => "(break)".to_string(),
        StmtKind::Continue => "(continue)".to_string(),
        StmtKind::Assign { target, value } => match target {
            AssignTarget::Name(name) => format!("(assign {name} {})", expr_sexpr(value)),
            AssignTarget::Index { base, index } => format!(
                "(assign-index {} {} {})",
                expr_sexpr(base),
                expr_sexpr(index),
                expr_sexpr(value)
            ),
        },
        StmtKind::Expr(expr) => format!("(expr {})", expr_sexpr(expr)),
    }
}

fn block_sexpr(block: &Block) -> String {
    let mut text = String::from("(block");
    for stmt in &block.stmts {
        text.push(' ');
        text.push_str(&stmt_sexpr(stmt));
    }
    text.push(')');
    text
}

fn body_sexpr(body: &FuncBody) -> String {
    match body {
        FuncBody::Expr(expr) => expr_sexpr(expr),
        FuncBody::Block(block) => block_sexpr(block),
    }
}

fn expr_sexpr(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::NoneLit => "none".to_string(),
        ExprKind::BoolLit(value) => value.to_string(),
        ExprKind::IntLit(value) => value.to_string(),
        ExprKind::FloatLit(value) => format_float(*value),
        ExprKind::StrLit(pieces) => {
            let mut text = String::from("(str");
            for piece in pieces {
                text.push(' ');
                match piece {
                    StringPiece::Text(part) => text.push_str(&quote(part)),
                    StringPiece::Expr(expr) => text.push_str(&expr_sexpr(expr)),
                }
            }
            text.push(')');
            text
        }
        ExprKind::Ident(name) => name.clone(),
        ExprKind::List(items) => format!(
            "(list {})",
            items.iter().map(expr_sexpr).collect::<Vec<_>>().join(" ")
        ),
        ExprKind::Dict(entries) => {
            let mut text = String::from("(dict");
            for (key, value) in entries {
                text.push_str(&format!(
                    " (pair {} {})",
                    expr_sexpr(key),
                    expr_sexpr(value)
                ));
            }
            text.push(')');
            text
        }
        ExprKind::Lambda { params, body } => {
            format!("(lambda ({}) {})", params.join(" "), body_sexpr(body))
        }
        ExprKind::Unary { op, operand } => {
            let name = match op {
                UnaryOp::Neg => "neg",
                UnaryOp::Not => "not",
            };
            format!("({name} {})", expr_sexpr(operand))
        }
        ExprKind::Binary { op, lhs, rhs, .. } => format!(
            "({} {} {})",
            binary_name(*op),
            expr_sexpr(lhs),
            expr_sexpr(rhs)
        ),
        ExprKind::Range { start, end, step } => match step {
            Some(step) => format!(
                "(range {} {} {})",
                expr_sexpr(start),
                expr_sexpr(end),
                expr_sexpr(step)
            ),
            None => format!("(range {} {})", expr_sexpr(start), expr_sexpr(end)),
        },
        ExprKind::Pipe {
            source,
            stage,
            filter,
        } => format!(
            "({} {} {})",
            if *filter { "pipe-filter" } else { "pipe-map" },
            expr_sexpr(source),
            expr_sexpr(stage)
        ),
        ExprKind::Call { callee, args } => {
            let mut text = format!("(call {}", expr_sexpr(callee));
            for arg in args {
                text.push(' ');
                text.push_str(&expr_sexpr(arg));
            }
            text.push(')');
            text
        }
        ExprKind::Index { base, index } => {
            format!("(index {} {})", expr_sexpr(base), expr_sexpr(index))
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => format!(
            "(if {} {} {})",
            expr_sexpr(cond),
            block_sexpr(then_block),
            block_sexpr(else_block)
        ),
        ExprKind::Block(block) => block_sexpr(block),
        ExprKind::Reduction { op, operand } => format!(
            "(reduce {} {})",
            match op {
                ReduceOp::Sum => "+",
                ReduceOp::Product => "*",
            },
            expr_sexpr(operand)
        ),
    }
}

fn binary_name(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "add",
        BinOp::Sub => "sub",
        BinOp::Mul => "mul",
        BinOp::Div => "div",
        BinOp::FloorDiv => "floor-div",
        BinOp::Mod => "mod",
        BinOp::Pow => "pow",
        BinOp::Eq => "eq",
        BinOp::Ne => "ne",
        BinOp::Lt => "lt",
        BinOp::Le => "le",
        BinOp::Gt => "gt",
        BinOp::Ge => "ge",
        BinOp::In => "in",
        BinOp::And => "and",
        BinOp::Or => "or",
        BinOp::Coalesce => "coalesce",
    }
}

// ---------------------------------------------------------------------------
// Execution plan
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum IndexKind {
    Int,
    Mask,
    Slice,
    Unknown,
}

fn index_kind(expr: &Expr) -> IndexKind {
    match &expr.kind {
        ExprKind::IntLit(_) => IndexKind::Int,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } if matches!(operand.kind, ExprKind::IntLit(_)) => IndexKind::Int,
        ExprKind::Range { .. } => IndexKind::Slice,
        ExprKind::List(_) => IndexKind::Mask,
        _ => IndexKind::Unknown,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Range,
    List,
    Dict,
    Str,
    Seq,
    Stream,
    Unknown,
}

fn shape(expr: &Expr, declared: &HashSet<String>) -> Shape {
    match &expr.kind {
        ExprKind::Range { .. } => Shape::Range,
        ExprKind::List(_) => Shape::List,
        ExprKind::Dict(_) => Shape::Dict,
        ExprKind::StrLit(_) => Shape::Str,
        ExprKind::Pipe { source, .. } => match shape(source, declared) {
            Shape::List => Shape::List,
            Shape::Stream => Shape::Stream,
            Shape::Range | Shape::Seq => Shape::Seq,
            _ => Shape::Unknown,
        },
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Ident(name) if !declared.contains(name) => match name.as_str() {
                "lines" => Shape::Stream,
                "to_json" | "to_json_pretty" => Shape::Str,
                "list" | "sort" | "unique" | "keys" | "values" | "items" | "split" => Shape::List,
                _ => Shape::Unknown,
            },
            _ => Shape::Unknown,
        },
        ExprKind::Index { base, .. } => match shape(base, declared) {
            Shape::Str => Shape::Str,
            _ => Shape::Unknown,
        },
        _ => Shape::Unknown,
    }
}

fn plan_stmt(stmt: &Stmt, facts: &mut Vec<Fact>, declared: &HashSet<String>) {
    match &stmt.kind {
        StmtKind::Emit(exprs) => {
            for expr in exprs {
                plan_expr(expr, facts, declared);
            }
        }
        StmtKind::Const { value, .. } | StmtKind::Local { value, .. } => {
            facts.push(static_fact("declaration: O(1), the value is shared"));
            plan_expr(value, facts, declared);
        }
        StmtKind::FuncDecl { .. } => {
            facts.push(static_fact(
                "function declaration: O(1); expand never executes the body",
            ));
        }
        StmtKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            plan_expr(cond, facts, declared);
            facts.push(value_fact(
                "branch: exactly one block runs, depending on the condition",
            ));
            plan_block(then_block, facts, declared);
            match else_branch {
                Some(ElseBranch::Block(block)) => plan_block(block, facts, declared),
                Some(ElseBranch::If(stmt)) => plan_stmt(stmt, facts, declared),
                None => {}
            }
        }
        StmtKind::While { cond, body } => {
            plan_expr(cond, facts, declared);
            facts.push(value_fact("loop: the body may run zero or more times"));
            plan_block(body, facts, declared);
        }
        StmtKind::Iter { source, body, .. } => {
            plan_expr(source, facts, declared);
            facts.push(static_fact(
                "iteration: pulls elements one by one, O(1) extra memory",
            ));
            match body {
                IterBody::Block(block) => plan_block(block, facts, declared),
                IterBody::Stmt(stmt) => plan_stmt(stmt, facts, declared),
            }
        }
        StmtKind::Return(value) => {
            if let Some(value) = value {
                plan_expr(value, facts, declared);
            }
        }
        StmtKind::Break | StmtKind::Continue => {}
        StmtKind::Assign { target, value } => {
            facts.push(static_fact("assignment: O(1), the value is shared"));
            plan_expr(value, facts, declared);
            if let AssignTarget::Index { base, index } = target {
                plan_expr(base, facts, declared);
                plan_expr(index, facts, declared);
            }
        }
        StmtKind::Expr(expr) => plan_expr(expr, facts, declared),
    }
}

fn plan_block(block: &Block, facts: &mut Vec<Fact>, declared: &HashSet<String>) {
    for stmt in &block.stmts {
        plan_stmt(stmt, facts, declared);
    }
}

fn plan_expr(expr: &Expr, facts: &mut Vec<Fact>, declared: &HashSet<String>) {
    match &expr.kind {
        ExprKind::Range { start, end, step } => {
            facts.push(static_fact(
                "range: lazy, O(1) length/index, O(1) memory while iterating",
            ));
            plan_expr(start, facts, declared);
            plan_expr(end, facts, declared);
            if let Some(step) = step {
                plan_expr(step, facts, declared);
            }
        }
        ExprKind::List(items) => {
            facts.push(static_fact(format!(
                "list literal: eager, materializes {} element(s), O(k) memory",
                items.len()
            )));
            for item in items {
                plan_expr(item, facts, declared);
            }
        }
        ExprKind::Dict(entries) => {
            facts.push(static_fact(format!(
                "dict literal: eager, materializes {} entry/entries, O(k) memory",
                entries.len()
            )));
            for (key, value) in entries {
                plan_expr(key, facts, declared);
                plan_expr(value, facts, declared);
            }
        }
        ExprKind::Pipe {
            source,
            stage: _,
            filter,
        } => {
            let stage_name = if *filter { "filter" } else { "map" };
            match shape(source, declared) {
                Shape::Range => facts.push(static_fact(format!(
                    "pipe {stage_name} over range: lazy seq, O(1) extra memory, elements pulled on demand"
                ))),
                Shape::Seq => facts.push(static_fact(format!(
                    "pipe {stage_name} over seq: lazy seq, O(1) extra memory"
                ))),
                Shape::Stream => facts.push(static_fact(format!(
                    "pipe {stage_name} over stream: lazy one-shot stream, O(1) memory"
                ))),
                Shape::List => facts.push(static_fact(format!(
                    "pipe {stage_name} over list: eager, materializes a list, O(n)"
                ))),
                _ => facts.push(value_fact(format!(
                    "pipe {stage_name}: lazy seq/stream for range/seq/stream, eager list for list (source type unknown)"
                ))),
            }
            plan_expr(source, facts, declared);
            facts.push(static_fact(
                "lambda/function stage: O(1) creation, body runs per element",
            ));
        }
        ExprKind::Reduction { operand, .. } => {
            facts.push(static_fact(
                "reduction: consumes left-to-right, O(1) extra memory",
            ));
            plan_expr(operand, facts, declared);
        }
        ExprKind::Index { base, index } => {
            let base_shape = shape(base, declared);
            let index_kind = index_kind(index);
            match (base_shape, index_kind) {
                (Shape::List, IndexKind::Int) => {
                    facts.push(static_fact("index on list with an int: O(1)"))
                }
                (Shape::List, IndexKind::Mask) => facts.push(static_fact(
                    "index on list with a bool mask: O(n) scan, O(k) result allocation",
                )),
                (Shape::List, IndexKind::Slice) => facts.push(static_fact(
                    "index on list with a range: O(n+k) time and O(n+k) extra memory (whole-source snapshot plus result)",
                )),
                (Shape::Range, IndexKind::Int) => {
                    facts.push(static_fact("index on range: O(1)"))
                }
                (Shape::Range, IndexKind::Mask | IndexKind::Slice) => facts.push(static_fact(
                    "index on range with a mask/range: E_TYPE in the current implementation",
                )),
                (Shape::Str, IndexKind::Int) => {
                    facts.push(static_fact("index on string: O(n) code points"))
                }
                (Shape::Str, IndexKind::Slice) => facts.push(static_fact(
                    "slice of string: O(n) code points, O(k) result allocation",
                )),
                (Shape::Dict, _) => facts.push(static_fact(
                    "index on dict: O(n) linear key search in the current implementation",
                )),
                (_, IndexKind::Int) => facts.push(value_fact(
                    "index with an int: O(1) on list/range, O(n) on str/dict/seq (base type unknown)",
                )),
                _ => facts.push(value_fact(
                    "index: complexity depends on the base type and on whether the index is an int, a mask or a slice",
                )),
            }
            plan_expr(base, facts, declared);
            plan_expr(index, facts, declared);
        }
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(name) = &callee.kind {
                if let Some(fact) = call_fact(name, declared) {
                    facts.push(fact);
                } else {
                    facts.push(value_fact(format!(
                        "call {name}: evaluation and complexity unknown (function not analyzed)"
                    )));
                }
            } else {
                facts.push(value_fact(
                    "call: evaluation and complexity unknown (callee is value-dependent)",
                ));
            }
            for arg in args {
                plan_expr(arg, facts, declared);
            }
        }
        ExprKind::Binary { op, lhs, rhs, .. } => {
            let vectorizable = matches!(
                op,
                BinOp::Add
                    | BinOp::Sub
                    | BinOp::Mul
                    | BinOp::Div
                    | BinOp::FloorDiv
                    | BinOp::Mod
                    | BinOp::Pow
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::Eq
                    | BinOp::Ne
            );
            if vectorizable {
                if matches!(
                    shape(lhs, declared),
                    Shape::List | Shape::Range | Shape::Seq | Shape::Stream
                ) || matches!(
                    shape(rhs, declared),
                    Shape::List | Shape::Range | Shape::Seq | Shape::Stream
                ) {
                    facts.push(static_fact(
                        "vectorized arithmetic/comparison: O(n) over the collection",
                    ));
                } else {
                    facts.push(value_fact(
                        "arithmetic/comparison: O(1) scalar or O(n) vectorized depending on operand types",
                    ));
                }
            }
            plan_expr(lhs, facts, declared);
            plan_expr(rhs, facts, declared);
        }
        ExprKind::Lambda { .. } => {
            facts.push(static_fact(
                "lambda: O(1) creation; the body runs per call and is not analyzed",
            ));
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            plan_expr(cond, facts, declared);
            facts.push(value_fact(
                "if expression: one block runs, depending on the condition",
            ));
            plan_block(then_block, facts, declared);
            plan_block(else_block, facts, declared);
        }
        ExprKind::Block(block) => plan_block(block, facts, declared),
        ExprKind::StrLit(pieces) => {
            for piece in pieces {
                if let StringPiece::Expr(expr) = piece {
                    plan_expr(expr, facts, declared);
                }
            }
        }
        ExprKind::Unary { operand, .. } => plan_expr(operand, facts, declared),
        _ => {}
    }
}

fn call_fact(name: &str, declared: &HashSet<String>) -> Option<Fact> {
    if declared.contains(name) {
        return None;
    }
    let text = match name {
        "list" => "call list: materializes its iterable, O(n) memory",
        "sort" => "call sort: materializes and sorts, O(n log n)",
        "unique" => "call unique: materializes, O(n)",
        "group_by" => "call group_by: materializes a dict, O(n)",
        "keys" | "values" | "items" => "call on a dict: eager, O(n)",
        "count" | "count_true" | "sum" | "product" => {
            "call: consumes its iterable, O(1) extra memory"
        }
        "fold" => "call fold: consumes, O(1) extra memory",
        "first" => "call first: pulls one element, O(1) memory",
        "last" => "call last: consumes, O(1) memory",
        "any" | "all" => "call: early exit, O(1) memory",
        "map" | "filter" => {
            "call map/filter: lazy for seq/stream, eager for list (value-dependent)"
        }
        "take" | "drop" => "call take/drop: lazy for seq/stream, eager for list (value-dependent)",
        "len" => "call len: O(1) for list/dict/str/range",
        "get" => "call get: eager, O(n) linear key search in the current implementation",
        "append" => "call append: mutates the list, O(1) amortized",
        "read" => "call read: eager, O(file size)",
        "write" => "call write: eager, O(data size), not atomic",
        "lines" => "call lines: lazy one-shot stream, opens on first pull",
        "env" => "call env: eager, O(1)",
        "run" => "call run: spawns a process, captures bounded output",
        "exit" => "call exit: terminates the CLI process",
        "type" | "str" | "int" | "float" | "num" => "call conversion: eager, O(len) for strings",
        "from_json" => {
            "call from_json: eager, O(n) average with a temporary duplicate-key index, O(n) memory"
        }
        "to_json" | "to_json_pretty" => "call to_json: eager, O(n) output, depth-bounded",
        "trim_start" | "trim_end" => "call trim: eager, O(n) scan and O(k) result allocation",
        "find" => "call find: eager, O(n·m) worst case (documented), no materialization",
        "repeat" => {
            "call repeat: eager, O(produced size) time and memory; size checked before allocation"
        }
        "sort_by" => "call sort_by: materializes, stable, O(n log n) comparisons, O(n) memory",
        "flatten" => "call flatten: one level; list eager, range/seq lazy seq, stream lazy stream",
        "zip" => "call zip: lazy on seq/stream, eager list on lists; E_LENGTH on length mismatch",
        "enumerate" => "call enumerate: lazy on seq/stream, eager list on list",
        "find_first" => "call find_first: early exit, O(k) predicate calls, O(1) memory",
        "append_file" => "call append_file: host I/O, eager, O(text), not atomic",
        "exists" | "is_file" | "is_dir" => "call: one metadata lookup, O(1) host operation",
        "basename" | "dirname" => "call: lexical O(length) scan and bounded result copy",
        "join_path" => "call join_path: lexical O(components + total length) time and memory",
        "clamp" => "call clamp: eager, O(1), exact int/float comparisons, returns the selected value unchanged",
        "sign" => "call sign: eager, O(1)",
        "mean" => "call mean: consumes once, O(n), O(1) auxiliary memory, sequential IEEE accumulation",
        "gcd" | "lcm" => "call gcd/lcm: O(log min(|a|,|b|)) Euclidean steps",
        "sha256" => "call sha256: eager, O(n) time, O(1) auxiliary memory, fixed-size output",
        "sha256_file" => {
            "call sha256_file: reads raw file bytes in fixed 8192-byte chunks, O(n) time, O(1) auxiliary memory, requires fs.read"
        }
        "atomic_replace_if_hash" => {
            "call atomic_replace_if_hash: validates expected SHA-256 under an exclusive host lock, writes a same-directory temporary file, syncs it, atomically renames it, then syncs the parent directory; O(n) time, O(1) auxiliary memory for digest comparison, requires fs.atomic_write"
        }
        _ => return None,
    };
    Some(static_fact(text))
}

// ---------------------------------------------------------------------------
// Conservative name collection (a redeclared primitive is never trusted)
// ---------------------------------------------------------------------------

fn collect_declared_stmt(stmt: &Stmt, names: &mut HashSet<String>) {
    match &stmt.kind {
        StmtKind::Const { name, value } | StmtKind::Local { name, value } => {
            names.insert(name.clone());
            collect_declared_expr(value, names);
        }
        StmtKind::FuncDecl { name, params, body } => {
            names.insert(name.clone());
            for param in params {
                names.insert(param.clone());
            }
            match body {
                FuncBody::Expr(expr) => collect_declared_expr(expr, names),
                FuncBody::Block(block) => collect_declared_block(block, names),
            }
        }
        StmtKind::Emit(exprs) => {
            for expr in exprs {
                collect_declared_expr(expr, names);
            }
        }
        StmtKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            collect_declared_expr(cond, names);
            collect_declared_block(then_block, names);
            match else_branch {
                Some(ElseBranch::Block(block)) => collect_declared_block(block, names),
                Some(ElseBranch::If(stmt)) => collect_declared_stmt(stmt, names),
                None => {}
            }
        }
        StmtKind::While { cond, body } => {
            collect_declared_expr(cond, names);
            collect_declared_block(body, names);
        }
        StmtKind::Iter { var, source, body } => {
            names.insert(var.clone());
            collect_declared_expr(source, names);
            match body {
                IterBody::Block(block) => collect_declared_block(block, names),
                IterBody::Stmt(stmt) => collect_declared_stmt(stmt, names),
            }
        }
        StmtKind::Return(value) => {
            if let Some(value) = value {
                collect_declared_expr(value, names);
            }
        }
        StmtKind::Assign { target, value } => {
            if let AssignTarget::Name(name) = target {
                names.insert(name.clone());
            }
            if let AssignTarget::Index { base, index } = target {
                collect_declared_expr(base, names);
                collect_declared_expr(index, names);
            }
            collect_declared_expr(value, names);
        }
        StmtKind::Expr(expr) => collect_declared_expr(expr, names),
        StmtKind::Break | StmtKind::Continue => {}
    }
}

fn collect_declared_block(block: &Block, names: &mut HashSet<String>) {
    for stmt in &block.stmts {
        collect_declared_stmt(stmt, names);
    }
}

fn collect_declared_expr(expr: &Expr, names: &mut HashSet<String>) {
    match &expr.kind {
        ExprKind::StrLit(pieces) => {
            for piece in pieces {
                if let StringPiece::Expr(expr) = piece {
                    collect_declared_expr(expr, names);
                }
            }
        }
        ExprKind::List(items) => {
            for item in items {
                collect_declared_expr(item, names);
            }
        }
        ExprKind::Dict(entries) => {
            for (key, value) in entries {
                collect_declared_expr(key, names);
                collect_declared_expr(value, names);
            }
        }
        ExprKind::Lambda { params, body } => {
            for param in params {
                names.insert(param.clone());
            }
            match body {
                FuncBody::Expr(expr) => collect_declared_expr(expr, names),
                FuncBody::Block(block) => collect_declared_block(block, names),
            }
        }
        ExprKind::Unary { operand, .. } => collect_declared_expr(operand, names),
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_declared_expr(lhs, names);
            collect_declared_expr(rhs, names);
        }
        ExprKind::Range { start, end, step } => {
            collect_declared_expr(start, names);
            collect_declared_expr(end, names);
            if let Some(step) = step {
                collect_declared_expr(step, names);
            }
        }
        ExprKind::Pipe { source, stage, .. } => {
            collect_declared_expr(source, names);
            collect_declared_expr(stage, names);
        }
        ExprKind::Call { callee, args } => {
            collect_declared_expr(callee, names);
            for arg in args {
                collect_declared_expr(arg, names);
            }
        }
        ExprKind::Index { base, index } => {
            collect_declared_expr(base, names);
            collect_declared_expr(index, names);
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            collect_declared_expr(cond, names);
            collect_declared_block(then_block, names);
            collect_declared_block(else_block, names);
        }
        ExprKind::Block(block) => collect_declared_block(block, names),
        ExprKind::Reduction { operand, .. } => collect_declared_expr(operand, names),
        ExprKind::NoneLit
        | ExprKind::BoolLit(_)
        | ExprKind::IntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::Ident(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;

    fn expanded(source: &str) -> String {
        expand_program(&Parser::parse_program(source).unwrap())
    }

    #[test]
    fn redefined_primitives_are_never_trusted() {
        let out = expanded("sort(x)=x\n>sort(42)");
        assert!(out.contains("unknown"), "{out}");
        assert!(!out.contains("materializes and sorts"), "{out}");

        let out = expanded("lines(x)=[1,2]\n>lines(\"u\")|(_*2)");
        assert!(out.contains("[value-dependent] pipe"), "{out}");
        assert!(!out.contains("lazy one-shot stream"), "{out}");
    }

    #[test]
    fn get_complexity_is_the_real_linear_one() {
        let out = expanded(">get({\"a\":1},\"a\",0)");
        assert!(out.contains("O(n) linear"), "{out}");
        assert!(!out.contains("O(1) average"), "{out}");
    }

    #[test]
    fn index_complexity_distinguishes_int_mask_and_slice() {
        let int = expanded(">[1,2,3][1]");
        assert!(int.contains("index on list with an int: O(1)"), "{int}");

        let mask = expanded(">[1,2,3][[true,false,true]]");
        assert!(mask.contains("O(n) scan"), "{mask}");
        assert!(!mask.contains("index on list: O(1)"), "{mask}");

        let slice = expanded(">[1,2,3][1..2]");
        assert!(slice.contains("O(n+k) time"), "{slice}");
        assert!(slice.contains("O(n+k) extra memory"), "{slice}");
        assert!(!slice.contains("O(k) slice"), "{slice}");
        assert!(!slice.contains("index on list: O(1)"), "{slice}");
    }

    #[test]
    fn string_primitive_complexities() {
        let out = expanded(r#">find("abc","b")"#);
        assert!(out.contains("O(n·m) worst case"), "{out}");
        assert!(!out.contains("average"), "{out}");
        let out = expanded(r#">repeat("a",3)"#);
        assert!(out.contains("O(produced size)"), "{out}");
    }

    #[test]
    fn collection_primitive_complexities() {
        let out = expanded(">sort_by([3,1],len)");
        assert!(out.contains("stable, O(n log n)"), "{out}");
        let out = expanded(">flatten([1,[2]])");
        assert!(out.contains("one level"), "{out}");
        let out = expanded(">zip([1],[2])");
        assert!(out.contains("E_LENGTH"), "{out}");
        let out = expanded(">find_first([1],(_>0))");
        assert!(out.contains("early exit"), "{out}");
    }

    #[test]
    fn file_primitive_complexities() {
        let out = expanded(r#">append_file("/tmp/x","y")"#);
        assert!(out.contains("not atomic"), "{out}");
        let out = expanded(r#">exists("/tmp")"#);
        assert!(out.contains("metadata lookup"), "{out}");
        let out = expanded(r#">basename("/a/b")"#);
        assert!(out.contains("lexical"), "{out}");
        let out = expanded(r#">join_path(["a","b"])"#);
        assert!(out.contains("total length"), "{out}");
    }

    #[test]
    fn math_primitive_complexities() {
        let out = expanded(">mean(1..10)");
        assert!(out.contains("O(1) auxiliary"), "{out}");
        let out = expanded(">gcd(1,2)");
        assert!(out.contains("Euclidean"), "{out}");
        let out = expanded(">clamp(1,0,2)");
        assert!(
            out.contains("returns the selected value unchanged"),
            "{out}"
        );
    }

    #[test]
    fn laziness_is_stated_in_the_plan() {
        let out = expanded(">1..1000000000|(_*2)");
        assert!(out.contains("lazy seq"), "{out}");
        assert!(out.contains("[static]"), "{out}");
    }
}
