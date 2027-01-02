use std::cell::Cell;
use std::rc::Rc;

use zyq_core::{
    codes, Capability, Diagnostic, Engine, Host, LineSource, ProcessOutput, Span, TerminalInfo,
};
use zyq_std::{capability_for, install};

struct CountingHost {
    calls: Rc<Cell<usize>>,
}

impl CountingHost {
    fn hit(&self) -> Diagnostic {
        self.calls.set(self.calls.get() + 1);
        Diagnostic::runtime(
            codes::UNSUPPORTED,
            "terminal backend intentionally absent",
            Span::default(),
        )
        .recoverable()
    }
}

impl Host for CountingHost {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic> {
        Err(self.hit())
    }
    fn open_lines(&mut self, _path: &str) -> Result<Box<dyn LineSource>, Diagnostic> {
        Err(self.hit())
    }
    fn read_file(&mut self, _path: &str) -> Result<String, Diagnostic> {
        Err(self.hit())
    }
    fn write_file(&mut self, _path: &str, _data: &str) -> Result<(), Diagnostic> {
        Err(self.hit())
    }
    fn list_dir(&mut self, _path: &str) -> Result<Vec<String>, Diagnostic> {
        Err(self.hit())
    }
    fn env_var(&mut self, _name: &str) -> Result<Option<String>, Diagnostic> {
        Err(self.hit())
    }
    fn run_process(&mut self, _argv: &[String]) -> Result<ProcessOutput, Diagnostic> {
        Err(self.hit())
    }
    fn append_file(&mut self, _path: &str, _data: &str) -> Result<(), Diagnostic> {
        Err(self.hit())
    }
    fn path_exists(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        Err(self.hit())
    }
    fn path_is_file(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        Err(self.hit())
    }
    fn path_is_dir(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        Err(self.hit())
    }
    fn terminal_info(&mut self) -> Result<TerminalInfo, Diagnostic> {
        Err(self.hit())
    }
    fn terminal_write(&mut self, _text: &str) -> Result<(), Diagnostic> {
        Err(self.hit())
    }
    fn terminal_session_begin(&mut self) -> Result<(), Diagnostic> {
        Err(self.hit())
    }
    fn terminal_session_end(&mut self) -> Result<(), Diagnostic> {
        Err(self.hit())
    }
    fn terminal_read(&mut self, _timeout_ms: u32) -> Result<Option<String>, Diagnostic> {
        Err(self.hit())
    }
}

#[test]
fn all_terminal_natives_map_to_terminal_capability() {
    for name in [
        "terminal_info",
        "terminal_write",
        "terminal_session_begin",
        "terminal_session_end",
        "terminal_read",
    ] {
        assert_eq!(capability_for(name), Some(Capability::Terminal), "{name}");
    }
    assert_eq!(Capability::parse("terminal"), Some(Capability::Terminal));
    assert!(Capability::ALL.contains(&Capability::Terminal));
}

#[test]
fn capability_gate_precedes_every_terminal_host_call_and_reports_usage() {
    let calls = Rc::new(Cell::new(0));
    let mut denied = Engine::new();
    install(&mut denied);
    denied.set_host(Box::new(CountingHost {
        calls: calls.clone(),
    }));
    for source in [
        "terminal_info()",
        "terminal_write(\"x\")",
        "terminal_session_begin()",
        "terminal_session_end()",
        "terminal_read(0)",
    ] {
        let error = denied.run(source).unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY, "{source}");
    }
    assert_eq!(calls.get(), 0, "denied operations must not reach Host");
    assert!(denied.used_capabilities().is_empty());

    let mut granted = Engine::new();
    install(&mut granted);
    granted.set_host(Box::new(CountingHost {
        calls: calls.clone(),
    }));
    granted.grant_capabilities([Capability::Terminal]);
    for source in [
        "terminal_info()",
        "terminal_write(\"x\")",
        "terminal_session_begin()",
        "terminal_session_end()",
        "terminal_read(0)",
    ] {
        let error = granted.run(source).unwrap_err();
        assert_eq!(error.code, codes::UNSUPPORTED, "{source}");
    }
    assert_eq!(
        calls.get(),
        5,
        "each granted operation must reach Host once"
    );
    assert_eq!(granted.granted_capabilities(), vec![Capability::Terminal]);
    assert_eq!(granted.used_capabilities(), vec![Capability::Terminal]);
}
