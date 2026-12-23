//! Host interface and capabilities.
//!
//! `zyq-core` performs no implicit I/O: files, environment and stdin are
//! reached only through a [`Host`] installed by the embedder, and only when
//! the corresponding [`Capability`] is granted.

use crate::diagnostic::Diagnostic;

/// A lazy source of text lines. The stream engine pulls one line at a time.
pub trait LineSource {
    /// Returns the next line without its terminator, or `None` at the end.
    fn next_line(&mut self) -> Result<Option<String>, Diagnostic>;
}

/// Everything the outside world offers to an instance.
///
/// Implementations decide their own path policy; the engine only relays
/// calls after a capability check. Opening `lines` may be lazy: a source is
/// allowed to open its underlying resource on the first `next_line`.
pub trait Host {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic>;
    fn open_lines(&mut self, path: &str) -> Result<Box<dyn LineSource>, Diagnostic>;
    fn read_file(&mut self, path: &str) -> Result<String, Diagnostic>;
    fn write_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic>;
    fn list_dir(&mut self, path: &str) -> Result<Vec<String>, Diagnostic>;
    fn env_var(&mut self, name: &str) -> Result<Option<String>, Diagnostic>;
}

/// Capabilities an instance may hold. Names are the manifest vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    FsRead,
    FsWrite,
    Env,
    Args,
    Stdin,
}

impl Capability {
    pub const ALL: [Capability; 5] = [
        Capability::FsRead,
        Capability::FsWrite,
        Capability::Env,
        Capability::Args,
        Capability::Stdin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Capability::FsRead => "fs.read",
            Capability::FsWrite => "fs.write",
            Capability::Env => "env",
            Capability::Args => "args",
            Capability::Stdin => "stdin",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim() {
            "fs.read" => Some(Capability::FsRead),
            "fs.write" => Some(Capability::FsWrite),
            "env" => Some(Capability::Env),
            "args" => Some(Capability::Args),
            "stdin" => Some(Capability::Stdin),
            _ => None,
        }
    }
}
