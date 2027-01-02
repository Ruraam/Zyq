use zyq_core::{Diagnostic, Host, LineSource, ProcessOutput, Span};

/// Implements only the pre-terminal Host contract to prove source compatibility.
struct LegacyHost;
impl Host for LegacyHost {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic> {
        Err(unavailable())
    }
    fn open_lines(&mut self, _path: &str) -> Result<Box<dyn LineSource>, Diagnostic> {
        Err(unavailable())
    }
    fn read_file(&mut self, _path: &str) -> Result<String, Diagnostic> {
        Err(unavailable())
    }
    fn write_file(&mut self, _path: &str, _data: &str) -> Result<(), Diagnostic> {
        Err(unavailable())
    }
    fn list_dir(&mut self, _path: &str) -> Result<Vec<String>, Diagnostic> {
        Err(unavailable())
    }
    fn env_var(&mut self, _name: &str) -> Result<Option<String>, Diagnostic> {
        Ok(None)
    }
    fn run_process(&mut self, _argv: &[String]) -> Result<ProcessOutput, Diagnostic> {
        Ok(ProcessOutput::default())
    }
    fn append_file(&mut self, _path: &str, _data: &str) -> Result<(), Diagnostic> {
        Err(unavailable())
    }
    fn path_exists(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        Ok(false)
    }
    fn path_is_file(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        Ok(false)
    }
    fn path_is_dir(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        Ok(false)
    }
}
fn unavailable() -> Diagnostic {
    Diagnostic::runtime("E_IO", "unused fixture operation", Span::default())
}
#[test]
fn legacy_host_compiles_and_terminal_defaults_are_unsupported() {
    let mut host = LegacyHost;
    assert_eq!(host.terminal_info().err().unwrap().code, "E_UNSUPPORTED");
    assert_eq!(
        host.terminal_write("x").err().unwrap().code,
        "E_UNSUPPORTED"
    );
    assert_eq!(
        host.terminal_session_begin().err().unwrap().code,
        "E_UNSUPPORTED"
    );
    assert_eq!(
        host.terminal_session_end().err().unwrap().code,
        "E_UNSUPPORTED"
    );
    assert_eq!(host.terminal_read(0).err().unwrap().code, "E_UNSUPPORTED");
}
