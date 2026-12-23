//! `zyq expand`: desugared form and explicit execution plan.
//!
//! The analysis is purely syntactic: it never evaluates the program, never
//! calls a user function, and prints `unknown` instead of guessing when a
//! property depends on runtime values.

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
    let mut out = String::new();
    for (index, stmt) in program.stmts.iter().enumerate() {
        out.push_str(&format!("# {}\n", index + 1));
        out.push_str(&format!("form: {}\n", stmt_sexpr(stmt)));
        let mut facts = Vec::new();
        plan_stmt(stmt, &mut facts);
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
enum Shape {
    Range,
    List,
    Dict,
    Str,
    Seq,
    Stream,
    Unknown,
}

fn shape(expr: &Expr) -> Shape {
    match &expr.kind {
        ExprKind::Range { .. } => Shape::Range,
        ExprKind::List(_) => Shape::List,
        ExprKind::Dict(_) => Shape::Dict,
        ExprKind::StrLit(_) => Shape::Str,
        ExprKind::Pipe { source, .. } => match shape(source) {
            Shape::List => Shape::List,
            Shape::Stream => Shape::Stream,
            Shape::Range | Shape::Seq => Shape::Seq,
            _ => Shape::Unknown,
        },
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Ident(name) => match name.as_str() {
                "lines" => Shape::Stream,
                "list" | "sort" | "unique" | "keys" | "values" | "items" | "split" => Shape::List,
                _ => Shape::Unknown,
            },
            _ => Shape::Unknown,
        },
        ExprKind::Index { base, .. } => match shape(base) {
            Shape::Str => Shape::Str,
            _ => Shape::Unknown,
        },
        _ => Shape::Unknown,
    }
}

fn plan_stmt(stmt: &Stmt, facts: &mut Vec<Fact>) {
    match &stmt.kind {
        StmtKind::Emit(exprs) => {
            for expr in exprs {
                plan_expr(expr, facts);
            }
        }
        StmtKind::Const { value, .. } | StmtKind::Local { value, .. } => {
            facts.push(static_fact("declaration: O(1), the value is shared"));
            plan_expr(value, facts);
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
            plan_expr(cond, facts);
            facts.push(value_fact(
                "branch: exactly one block runs, depending on the condition",
            ));
            plan_block(then_block, facts);
            match else_branch {
                Some(ElseBranch::Block(block)) => plan_block(block, facts),
                Some(ElseBranch::If(stmt)) => plan_stmt(stmt, facts),
                None => {}
            }
        }
        StmtKind::While { cond, body } => {
            plan_expr(cond, facts);
            facts.push(value_fact("loop: the body may run zero or more times"));
            plan_block(body, facts);
        }
        StmtKind::Iter { source, body, .. } => {
            plan_expr(source, facts);
            facts.push(static_fact(
                "iteration: pulls elements one by one, O(1) extra memory",
            ));
            match body {
                IterBody::Block(block) => plan_block(block, facts),
                IterBody::Stmt(stmt) => plan_stmt(stmt, facts),
            }
        }
        StmtKind::Return(value) => {
            if let Some(value) = value {
                plan_expr(value, facts);
            }
        }
        StmtKind::Break | StmtKind::Continue => {}
        StmtKind::Assign { target, value } => {
            facts.push(static_fact("assignment: O(1), the value is shared"));
            plan_expr(value, facts);
            if let AssignTarget::Index { base, index } = target {
                plan_expr(base, facts);
                plan_expr(index, facts);
            }
        }
        StmtKind::Expr(expr) => plan_expr(expr, facts),
    }
}

fn plan_block(block: &Block, facts: &mut Vec<Fact>) {
    for stmt in &block.stmts {
        plan_stmt(stmt, facts);
    }
}

fn plan_expr(expr: &Expr, facts: &mut Vec<Fact>) {
    match &expr.kind {
        ExprKind::Range { start, end, step } => {
            facts.push(static_fact(
                "range: lazy, O(1) length/index, O(1) memory while iterating",
            ));
            plan_expr(start, facts);
            plan_expr(end, facts);
            if let Some(step) = step {
                plan_expr(step, facts);
            }
        }
        ExprKind::List(items) => {
            facts.push(static_fact(format!(
                "list literal: eager, materializes {} element(s), O(k) memory",
                items.len()
            )));
            for item in items {
                plan_expr(item, facts);
            }
        }
        ExprKind::Dict(entries) => {
            facts.push(static_fact(format!(
                "dict literal: eager, materializes {} entry/entries, O(k) memory",
                entries.len()
            )));
            for (key, value) in entries {
                plan_expr(key, facts);
                plan_expr(value, facts);
            }
        }
        ExprKind::Pipe {
            source,
            stage: _,
            filter,
        } => {
            let stage_name = if *filter { "filter" } else { "map" };
            match shape(source) {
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
            plan_expr(source, facts);
            facts.push(static_fact(
                "lambda/function stage: O(1) creation, body runs per element",
            ));
        }
        ExprKind::Reduction { operand, .. } => {
            facts.push(static_fact(
                "reduction: consumes left-to-right, O(1) extra memory",
            ));
            plan_expr(operand, facts);
        }
        ExprKind::Index { base, index } => {
            match shape(base) {
                Shape::List => facts.push(static_fact("index on list: O(1)")),
                Shape::Range => facts.push(static_fact("index on range: O(1)")),
                Shape::Str => facts.push(static_fact("index on string: O(n) code points")),
                _ => facts.push(value_fact(
                    "index: O(1) for list/range, O(n) for str/seq (base type unknown)",
                )),
            }
            plan_expr(base, facts);
            plan_expr(index, facts);
        }
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(name) = &callee.kind {
                if let Some(fact) = call_fact(name) {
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
                plan_expr(arg, facts);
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
                    shape(lhs),
                    Shape::List | Shape::Range | Shape::Seq | Shape::Stream
                ) || matches!(
                    shape(rhs),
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
            plan_expr(lhs, facts);
            plan_expr(rhs, facts);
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
            plan_expr(cond, facts);
            facts.push(value_fact(
                "if expression: one block runs, depending on the condition",
            ));
            plan_block(then_block, facts);
            plan_block(else_block, facts);
        }
        ExprKind::Block(block) => plan_block(block, facts),
        ExprKind::StrLit(pieces) => {
            for piece in pieces {
                if let StringPiece::Expr(expr) = piece {
                    plan_expr(expr, facts);
                }
            }
        }
        ExprKind::Unary { operand, .. } => plan_expr(operand, facts),
        _ => {}
    }
}

fn call_fact(name: &str) -> Option<Fact> {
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
        "get" => "call get: eager, O(1) average",
        "append" => "call append: mutates the list, O(1) amortized",
        "read" => "call read: eager, O(file size)",
        "write" => "call write: eager, O(data size), not atomic",
        "lines" => "call lines: lazy one-shot stream, opens on first pull",
        "env" => "call env: eager, O(1)",
        "run" => "call run: spawns a process, captures bounded output",
        "exit" => "call exit: terminates the CLI process",
        "type" | "str" | "int" | "float" | "num" => "call conversion: eager, O(len) for strings",
        _ => return None,
    };
    Some(static_fact(text))
}
