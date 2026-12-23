//! Abstract syntax tree with a span on every node.

use crate::span::Span;

#[derive(Clone, Debug)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    Emit(Vec<Expr>),
    Const {
        name: String,
        value: Expr,
    },
    Local {
        name: String,
        value: Expr,
    },
    FuncDecl {
        name: String,
        params: Vec<String>,
        body: FuncBody,
    },
    If {
        cond: Expr,
        then_block: Block,
        else_branch: Option<ElseBranch>,
    },
    While {
        cond: Expr,
        body: Block,
    },
    Iter {
        var: String,
        source: Expr,
        body: IterBody,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Assign {
        target: AssignTarget,
        value: Expr,
    },
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub enum ElseBranch {
    Block(Block),
    If(Box<Stmt>),
}

#[derive(Clone, Debug)]
pub enum IterBody {
    Block(Block),
    Stmt(Box<Stmt>),
}

#[derive(Clone, Debug)]
pub enum AssignTarget {
    Name(String),
    Index { base: Expr, index: Expr },
}

#[derive(Clone, Debug)]
pub enum FuncBody {
    Expr(Box<Expr>),
    Block(Block),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    NoneLit,
    BoolLit(bool),
    IntLit(i64),
    FloatLit(f64),
    StrLit(Vec<StringPiece>),
    Ident(String),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Lambda {
        params: Vec<String>,
        body: FuncBody,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        op_span: Span,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        step: Option<Box<Expr>>,
    },
    Pipe {
        source: Box<Expr>,
        stage: Box<Expr>,
        filter: bool,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then_block: Block,
        else_block: Block,
    },
    Block(Block),
    Reduction {
        op: ReduceOp,
        operand: Box<Expr>,
    },
}

#[derive(Clone, Debug)]
pub enum StringPiece {
    Text(String),
    Expr(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    And,
    Or,
    Coalesce,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::FloorDiv => "//",
            BinOp::Mod => "%",
            BinOp::Pow => "^",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::In => "in",
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Coalesce => "??",
        }
    }

    pub fn is_arithmetic(self) -> bool {
        matches!(
            self,
            BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::FloorDiv
                | BinOp::Mod
                | BinOp::Pow
        )
    }

    pub fn is_ordering(self) -> bool {
        matches!(self, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReduceOp {
    Sum,
    Product,
}

impl ReduceOp {
    pub fn symbol(self) -> &'static str {
        match self {
            ReduceOp::Sum => "+/",
            ReduceOp::Product => "*/",
        }
    }
}

// ---------------------------------------------------------------------------
// Canonical parenthesisation (used by the precedence tests S01-S11).
// ---------------------------------------------------------------------------

impl Expr {
    /// Fully parenthesises every composite child expression.
    pub fn canonical(&self) -> String {
        self.canon(true)
    }

    fn canon(&self, top: bool) -> String {
        let rendered = match &self.kind {
            ExprKind::NoneLit => "none".to_string(),
            ExprKind::BoolLit(b) => b.to_string(),
            ExprKind::IntLit(i) => i.to_string(),
            ExprKind::FloatLit(f) => format_float(*f),
            ExprKind::StrLit(_) => "\"…\"".to_string(),
            ExprKind::Ident(name) => name.clone(),
            ExprKind::List(_) => "[…]".to_string(),
            ExprKind::Dict(_) => "{…}".to_string(),
            ExprKind::Lambda { params, .. } => format!("({})->…", params.join(",")),
            ExprKind::Unary { op, operand } => {
                let sym = match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "not ",
                };
                format!("{sym}{}", operand.canon(false))
            }
            ExprKind::Binary { op, lhs, rhs, .. } => {
                format!("{}{}{}", lhs.canon(false), op.symbol(), rhs.canon(false))
            }
            ExprKind::Range { start, end, step } => match step {
                Some(step) => format!(
                    "{}..{}..{}",
                    start.canon(false),
                    end.canon(false),
                    step.canon(false)
                ),
                None => format!("{}..{}", start.canon(false), end.canon(false)),
            },
            ExprKind::Pipe {
                source,
                stage,
                filter,
            } => format!(
                "{}|{}{}",
                source.canon(false),
                if *filter { "?" } else { "" },
                stage.canon(false)
            ),
            ExprKind::Call { callee, args } => format!(
                "{}({})",
                callee.canon(false),
                args.iter()
                    .map(|a| a.canon(true))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            ExprKind::Index { base, index } => {
                format!("{}[{}]", base.canon(false), index.canon(true))
            }
            ExprKind::If { cond, .. } => format!("if {} …", cond.canon(true)),
            ExprKind::Block(_) => "{…}".to_string(),
            ExprKind::Reduction { op, operand } => {
                format!("{}{}", op.symbol(), operand.canon(false))
            }
        };
        if top || !self.is_composite() {
            rendered
        } else {
            format!("({rendered})")
        }
    }

    fn is_composite(&self) -> bool {
        matches!(
            self.kind,
            ExprKind::Binary { .. }
                | ExprKind::Range { .. }
                | ExprKind::Pipe { .. }
                | ExprKind::Unary { .. }
                | ExprKind::Reduction { .. }
                | ExprKind::Call { .. }
                | ExprKind::Index { .. }
        )
    }
}

pub fn format_float(f: f64) -> String {
    if f.is_nan() {
        "nan".to_string()
    } else if f.is_infinite() {
        if f.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        }
    } else if f.fract() == 0.0 && f.abs() < 1e19 {
        // Fixed notation keeps integral floats exact (2^63 prints all its
        // digits), while the shortest round-trip form would round them.
        format!("{f:.1}")
    } else {
        let s = format!("{f}");
        if s.contains('.') || s.contains('e') || s.contains('E') {
            s
        } else {
            format!("{s}.0")
        }
    }
}
