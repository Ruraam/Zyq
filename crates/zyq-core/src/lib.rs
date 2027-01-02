//! ZYQ core engine: independent of I/O, embeddable.
//!
//! The dependency direction is `zyq-core` ← `zyq-std` ← `zyq-cli`.

pub mod arena;
pub mod ast;
pub mod check;
pub mod diagnostic;
pub mod expand;
pub mod host;
pub mod interp;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod value;

pub use check::{check_program, CheckOptions};
pub use diagnostic::{codes, Diagnostic, Phase};
pub use expand::expand_program;
pub use host::{AtomicReplaceResult, Capability, Host, LineSource, ProcessOutput, TerminalInfo};
pub use interp::{
    BufferOutput, Engine, EvalOutcome, ExitSignal, HostValue, Iter, Output, RunOutcome,
    TemporaryGuard,
};
pub use span::{SourceMap, Span};
pub use value::{EnvRef, NativeFn, RangeVal, SeqKind, Value};
