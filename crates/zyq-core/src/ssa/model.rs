//! In-memory representation of the `zyqssa/0` format.

/// A value or return type. `Unit` is valid only as a function or extern return.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    I64,
    I1,
    Unit,
}

impl Type {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::I64 => "i64",
            Self::I1 => "i1",
            Self::Unit => "unit",
        }
    }

    pub fn is_value(self) -> bool {
        matches!(self, Self::I64 | Self::I1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    FloorDiv,
    Mod,
}

impl BinOp {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::FloorDiv => "floordiv",
            Self::Mod => "mod",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CmpOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

impl CmpOp {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lt => "lt",
            Self::Le => "le",
            Self::Gt => "gt",
            Self::Ge => "ge",
            Self::Eq => "eq",
            Self::Ne => "ne",
        }
    }

    pub fn is_ordering(self) -> bool {
        matches!(self, Self::Lt | Self::Le | Self::Gt | Self::Ge)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConstValue {
    I64(i64),
    I1(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub entry: String,
    pub functions: Vec<Function>,
    pub externs: Vec<Extern>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Type,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extern {
    pub name: String,
    pub params: Vec<Type>,
    pub ret: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: String,
    pub phis: Vec<Phi>,
    pub instrs: Vec<Instr>,
    pub term: Term,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phi {
    pub dst: String,
    pub ty: Type,
    pub inputs: Vec<PhiInput>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhiInput {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instr {
    Const {
        dst: String,
        ty: Type,
        value: ConstValue,
    },
    Neg {
        dst: String,
        arg: String,
    },
    Binop {
        dst: String,
        op: BinOp,
        lhs: String,
        rhs: String,
    },
    Cmp {
        dst: String,
        op: CmpOp,
        lhs: String,
        rhs: String,
    },
    Call {
        dst: Option<String>,
        func: String,
        args: Vec<String>,
    },
}

impl Instr {
    pub fn dst(&self) -> Option<&str> {
        match self {
            Self::Const { dst, .. }
            | Self::Neg { dst, .. }
            | Self::Binop { dst, .. }
            | Self::Cmp { dst, .. } => Some(dst),
            Self::Call { dst, .. } => dst.as_deref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Ret {
        value: Option<String>,
    },
    Br {
        label: String,
    },
    CondBr {
        cond: String,
        then_label: String,
        else_label: String,
    },
    Unreachable,
}
