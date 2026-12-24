//! `zyqssa/0` model, canonical JSON codec, and structural verifier.
//!
//! L1 covers only the closed acyclic subset. There is no loop construction,
//! no M1 source lowering, and no CLI integration in this module.

mod decode;
mod error;
mod json;
mod lower;
mod model;
mod verify;

#[cfg(test)]
mod lower_tests;
#[cfg(test)]
mod tests;

pub use decode::decode;
pub use error::{ErrorStage, SsaError};
pub use json::encode;
pub use lower::{lower_program, LowerError};
pub use model::{
    BinOp, Block, CmpOp, ConstValue, Extern, Function, Instr, Module, Param, Phi, PhiInput, Term,
    Type,
};
pub use verify::verify;

/// Version tag required in the top-level JSON object.
pub const FORMAT: &str = "zyqssa/0";

/// Target tag required in the top-level JSON object.
pub const TARGET: &str = "x86_64-linux-musl";
