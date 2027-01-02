//! Host interface and capabilities.
//!
//! `zyq-core` performs no implicit I/O: files, environment and stdin are
//! reached only through a [`Host`] installed by the embedder, and only when
//! the corresponding [`Capability`] is granted.

use crate::diagnostic::Diagnostic;
use std::io::Read;

/// A lazy source of text lines. The stream engine pulls one line at a time.
pub trait LineSource {
    /// Returns the next line without its terminator, or `None` at the end.
    fn next_line(&mut self) -> Result<Option<String>, Diagnostic>;
}

/// Captured result of one child process.
#[derive(Clone, Debug, Default)]
pub struct ProcessOutput {
    /// Exit code, or `None` when the child was terminated by a signal.
    pub code: Option<i64>,
    pub signal: Option<i64>,
    pub out: String,
    pub err: String,
    /// True when at least one channel exceeded the capture limit.
    pub truncated: bool,
}

/// Terminal state observed by a host. T2a defines the contract only; real
/// terminal detection is implemented in a later tranche.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalInfo {
    pub stdin_tty: bool,
    pub stdout_tty: bool,
    pub columns: Option<u32>,
    pub rows: Option<u32>,
}

fn unsupported_terminal(operation: &str) -> Diagnostic {
    Diagnostic::runtime(
        crate::diagnostic::codes::UNSUPPORTED,
        format!("terminal operation `{operation}` is not supported by this host"),
        crate::span::Span::default(),
    )
    .recoverable()
}

/// Everything the outside world offers to an instance.
///
/// Implementations decide their own path policy; the engine only relays
/// calls after a capability check. Opening `lines` may be lazy: a source is
/// allowed to open its underlying resource on the first `next_line`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomicReplaceResult {
    Written,
    Conflict,
    PublishedNotDurable,
}

pub trait Host {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic>;
    fn open_lines(&mut self, path: &str) -> Result<Box<dyn LineSource>, Diagnostic>;
    fn read_file(&mut self, path: &str) -> Result<String, Diagnostic>;
    fn open_file(&mut self, path: &str) -> Result<Box<dyn Read>, Diagnostic> {
        Err(Diagnostic::runtime(
            "E_IO",
            format!("host does not support streaming byte reads for `{path}`"),
            crate::span::Span::default(),
        )
        .recoverable())
    }
    fn write_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic>;
    fn atomic_replace_if_hash(
        &mut self,
        path: &str,
        expected_hash: &str,
        data: &str,
    ) -> Result<AtomicReplaceResult, Diagnostic> {
        let _ = (path, expected_hash, data);
        Err(Diagnostic::runtime(
            crate::diagnostic::codes::IO,
            "host does not support atomic compare-and-replace",
            crate::span::Span::default(),
        )
        .recoverable())
    }
    fn list_dir(&mut self, path: &str) -> Result<Vec<String>, Diagnostic>;
    fn env_var(&mut self, name: &str) -> Result<Option<String>, Diagnostic>;
    /// Runs `argv` without a shell. stdin is the host's choice and must be
    /// documented by the implementation.
    fn run_process(&mut self, argv: &[String]) -> Result<ProcessOutput, Diagnostic>;

    /// Runs `argv` with a cooperative cancellation probe. The default preserves
    /// source compatibility by delegating to `run_process()` and does NOT provide
    /// cancellation guarantees for blocking hosts.
    fn run_process_cancellable(
        &mut self,
        argv: &[String],
        cancel: &mut dyn FnMut() -> Option<Diagnostic>,
    ) -> Result<ProcessOutput, Diagnostic> {
        let _ = cancel;
        self.run_process(argv)
    }
    /// Returns terminal TTY status and dimensions. Default performs no I/O.
    fn terminal_info(&mut self) -> Result<TerminalInfo, Diagnostic> {
        Err(unsupported_terminal("terminal_info"))
    }

    /// Writes terminal text without adding a newline.
    fn terminal_write(&mut self, _text: &str) -> Result<(), Diagnostic> {
        Err(unsupported_terminal("terminal_write"))
    }

    /// Begins a terminal input session. The default does not change terminal state.
    fn terminal_session_begin(&mut self) -> Result<(), Diagnostic> {
        Err(unsupported_terminal("terminal_session_begin"))
    }

    /// Ends a terminal input session.
    fn terminal_session_end(&mut self) -> Result<(), Diagnostic> {
        Err(unsupported_terminal("terminal_session_end"))
    }

    /// Waits for one normalized key token for at most timeout_ms milliseconds.
    fn terminal_read(&mut self, _timeout_ms: u32) -> Result<Option<String>, Diagnostic> {
        Err(unsupported_terminal("terminal_read"))
    }

    /// Engine safe-point probe for pending host interruptions
    /// (e.g. terminal signals). Default: none.
    fn poll_interrupt(&mut self) -> Option<Diagnostic> {
        None
    }

    /// Appends without truncating (creation allowed). Not atomic.
    fn append_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic>;
    fn path_exists(&mut self, path: &str) -> Result<bool, Diagnostic>;
    fn path_is_file(&mut self, path: &str) -> Result<bool, Diagnostic>;
    fn path_is_dir(&mut self, path: &str) -> Result<bool, Diagnostic>;
}

/// Capabilities an instance may hold. Names are the manifest vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    FsRead,
    FsWrite,
    FsAtomicWrite,
    Env,
    Args,
    Stdin,
    Process,
    Terminal,
}

impl Capability {
    pub const ALL: [Capability; 8] = [
        Capability::FsRead,
        Capability::FsWrite,
        Capability::FsAtomicWrite,
        Capability::Env,
        Capability::Args,
        Capability::Stdin,
        Capability::Process,
        Capability::Terminal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Capability::FsRead => "fs.read",
            Capability::FsWrite => "fs.write",
            Capability::FsAtomicWrite => "fs.atomic_write",
            Capability::Env => "env",
            Capability::Args => "args",
            Capability::Stdin => "stdin",
            Capability::Process => "process.run",
            Capability::Terminal => "terminal",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim() {
            "fs.read" => Some(Capability::FsRead),
            "fs.write" => Some(Capability::FsWrite),
            "fs.atomic_write" => Some(Capability::FsAtomicWrite),
            "env" => Some(Capability::Env),
            "args" => Some(Capability::Args),
            "stdin" => Some(Capability::Stdin),
            "process.run" => Some(Capability::Process),
            "terminal" => Some(Capability::Terminal),
            _ => None,
        }
    }
}
