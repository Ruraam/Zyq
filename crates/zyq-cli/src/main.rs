//! The `zyq` command-line interpreter.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::ExitCode;

use zyq_core::host::{Capability, Host, LineSource};
use zyq_core::interp::Output;
use zyq_core::{codes, Diagnostic, Engine, Span, Value};
use zyq_std::install;

const INTERPRETER_STACK: usize = 32 * 1024 * 1024;
const INTERPRETER_DEPTH: usize = 256;

struct StdoutOutput;

impl Output for StdoutOutput {
    fn line(&mut self, text: &str) -> Result<(), Diagnostic> {
        write_stdout(&format!("{text}\n"))
    }
}

fn write_stdout(text: &str) -> Result<(), Diagnostic> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    match lock.write_all(text.as_bytes()).and_then(|()| lock.flush()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Err(Diagnostic::runtime(
            "E_BROKEN_PIPE",
            "stdout is closed",
            Span::default(),
        )),
        Err(error) => Err(Diagnostic::runtime(
            codes::IO,
            format!("cannot write to stdout: {error}"),
            Span::default(),
        )
        .recoverable()),
    }
}

fn usage() -> &'static str {
    "usage: zyq [--json] [--manifest <file>] -e <program> [args...]\n       zyq [--json] [--manifest <file>] <file.zyq> [args...]\n       zyq [--json] [--manifest <file>] - [args...]   (program on stdin)"
}

fn main() -> ExitCode {
    let code = run();
    ExitCode::from(code as u8)
}

struct Cli {
    json: bool,
    manifest: Option<String>,
    source: String,
    args: Vec<String>,
    implicit_print: bool,
    program_from_stdin: bool,
    script_path: Option<String>,
}

fn run() -> i32 {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_cli(&argv) {
        Ok(cli) => cli,
        Err(code) => return code,
    };

    let capabilities = match granted_capabilities(&cli) {
        Ok(capabilities) => capabilities,
        Err(diagnostic) => return diagnose(diagnostic, "", cli.json),
    };

    let stdin_available = if cli.program_from_stdin {
        false
    } else {
        capabilities.contains(&Capability::Stdin)
    };
    let stdin_reason = if cli.program_from_stdin {
        Some("stdin is unavailable when the program is read from stdin".to_string())
    } else if !stdin_available {
        Some("capability `stdin` is not granted".to_string())
    } else {
        None
    };

    let options = RunOptions {
        source: cli.source.clone(),
        args: cli.args,
        implicit_print: cli.implicit_print,
        capabilities: capabilities.clone(),
        required: capabilities,
        stdin_available,
        stdin_reason,
    };
    let thread_options = RunOptions {
        source: options.source.clone(),
        args: options.args.clone(),
        implicit_print: options.implicit_print,
        capabilities: options.capabilities.clone(),
        required: options.required.clone(),
        stdin_available: options.stdin_available,
        stdin_reason: options.stdin_reason.clone(),
    };
    let spawned = std::thread::Builder::new()
        .name("zyq-interpreter".to_string())
        .stack_size(INTERPRETER_STACK)
        .spawn(move || run_program(thread_options, INTERPRETER_DEPTH));
    match spawned {
        Ok(handle) => match handle.join() {
            Ok(result) => finish(result, &cli.source, cli.json),
            Err(_) => {
                eprintln!("E_INTERNAL: interpreter thread panicked");
                1
            }
        },
        Err(_) => finish(
            run_program(options, DEFAULT_INLINE_DEPTH),
            &cli.source,
            cli.json,
        ),
    }
}

const DEFAULT_INLINE_DEPTH: usize = 64;

fn parse_cli(argv: &[String]) -> Result<Cli, i32> {
    let mut json = false;
    let mut manifest = None;
    let mut index = 0;
    while index < argv.len() {
        match argv[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--manifest" => {
                let Some(path) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --manifest requires a file"));
                };
                manifest = Some(path.clone());
                index += 2;
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return Err(0);
            }
            _ => break,
        }
    }
    let rest = &argv[index..];
    let Some(first) = rest.first() else {
        return Err(usage_error(json, "zyq: missing program"));
    };

    let (source, args, implicit_print, program_from_stdin, script_path) = if first == "-e" {
        let Some(program) = rest.get(1) else {
            return Err(usage_error(json, "zyq: -e requires a program"));
        };
        (program.clone(), rest[2..].to_vec(), true, false, None)
    } else if first == "-" {
        let mut source = String::new();
        if let Err(error) = std::io::stdin().read_to_string(&mut source) {
            let diagnostic = Diagnostic::runtime(
                codes::IO,
                format!("cannot read program from stdin: {error}"),
                Span::default(),
            )
            .recoverable();
            return Err(diagnose(diagnostic, "", json));
        }
        (source, rest[1..].to_vec(), false, true, None)
    } else if first.starts_with('-') {
        return Err(usage_error(json, &format!("zyq: unknown option `{first}`")));
    } else {
        let path = first.clone();
        match std::fs::read_to_string(&path) {
            Ok(source) => (source, rest[1..].to_vec(), false, false, Some(path)),
            Err(error) => {
                let diagnostic = Diagnostic::runtime(
                    codes::IO,
                    format!("cannot read `{path}`: {error}"),
                    Span::default(),
                )
                .recoverable();
                return Err(diagnose(diagnostic, "", json));
            }
        }
    };
    Ok(Cli {
        json,
        manifest,
        source,
        args,
        implicit_print,
        program_from_stdin,
        script_path,
    })
}

fn usage_error(json: bool, message: &str) -> i32 {
    if json {
        eprintln!(
            "{}",
            Diagnostic::syntax(codes::USAGE, message, Span::default()).render_json("")
        );
    } else {
        eprintln!("{message}");
        eprintln!("{}", usage());
    }
    2
}

fn granted_capabilities(cli: &Cli) -> Result<HashSet<Capability>, Diagnostic> {
    let manifest_path = match &cli.manifest {
        Some(path) => Some(path.clone()),
        None => cli
            .script_path
            .as_ref()
            .map(|script| format!("{script}.manifest"))
            .filter(|path| std::path::Path::new(path).exists()),
    };
    match manifest_path {
        None => Ok(Capability::ALL.into_iter().collect()),
        Some(path) => {
            let text = std::fs::read_to_string(&path).map_err(|error| {
                Diagnostic::runtime(
                    codes::IO,
                    format!("cannot read manifest `{path}`: {error}"),
                    Span::default(),
                )
                .recoverable()
            })?;
            parse_manifest(&text, &path)
        }
    }
}

fn parse_manifest(text: &str, path: &str) -> Result<HashSet<Capability>, Diagnostic> {
    let mut capabilities = HashSet::new();
    for (line_index, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        for name in line
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|name| !name.is_empty())
        {
            match Capability::parse(name) {
                Some(capability) => {
                    capabilities.insert(capability);
                }
                None => {
                    return Err(Diagnostic::syntax(
                        codes::SYNTAX,
                        format!(
                            "unknown capability `{name}` in manifest `{path}` (line {})",
                            line_index + 1
                        ),
                        Span::default(),
                    ));
                }
            }
        }
    }
    Ok(capabilities)
}

struct RunOptions {
    source: String,
    args: Vec<String>,
    implicit_print: bool,
    capabilities: HashSet<Capability>,
    required: HashSet<Capability>,
    stdin_available: bool,
    stdin_reason: Option<String>,
}

fn run_program(options: RunOptions, max_depth: usize) -> Result<Option<String>, Diagnostic> {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_output(Box::new(StdoutOutput));
    engine.set_args(options.args);
    engine.set_max_call_depth(max_depth);
    engine.set_host(Box::new(CliHost));
    engine.grant_capabilities(options.capabilities);
    engine.set_required_capabilities(options.required);
    if options.stdin_available {
        let source = engine.host_stdin_lines(Span::default())?;
        let stream = engine.make_line_stream(source, Span::default());
        engine.set_global("stdin", stream);
    } else {
        engine.set_stdin_unavailable(
            options
                .stdin_reason
                .unwrap_or_else(|| "stdin is not available".to_string()),
        );
    }
    let outcome = engine.run(&options.source)?;
    if options.implicit_print {
        if let Some(value) = outcome.last_value {
            if !matches!(value, Value::None) {
                return engine.format_value(&value).map(Some);
            }
        }
    }
    Ok(None)
}

fn finish(result: Result<Option<String>, Diagnostic>, source: &str, json: bool) -> i32 {
    match result {
        Ok(None) => 0,
        Ok(Some(line)) => match write_stdout(&format!("{line}\n")) {
            Ok(()) => 0,
            Err(diagnostic) => diagnose(diagnostic, source, json),
        },
        Err(diagnostic) => diagnose(diagnostic, source, json),
    }
}

fn diagnose(diagnostic: Diagnostic, source: &str, json: bool) -> i32 {
    if diagnostic.code == "E_BROKEN_PIPE" {
        return 0;
    }
    if json {
        eprintln!("{}", diagnostic.render_json(source));
    } else {
        eprintln!("{}", diagnostic.render(source));
    }
    diagnostic.exit_code()
}

// ---------------------------------------------------------------------------
// Host implementation: the CLI is the trusted native host.
// ---------------------------------------------------------------------------

struct CliHost;

impl Host for CliHost {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic> {
        Ok(Box::new(StdinLines {
            stdin: std::io::stdin(),
            line: 0,
        }))
    }

    fn open_lines(&mut self, path: &str) -> Result<Box<dyn LineSource>, Diagnostic> {
        Ok(Box::new(FileLines {
            path: path.to_string(),
            reader: None,
            line: 0,
        }))
    }

    fn read_file(&mut self, path: &str) -> Result<String, Diagnostic> {
        std::fs::read_to_string(path).map_err(|error| io_error("cannot read", path, &error))
    }

    fn write_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic> {
        // Deliberately non-atomic: create/truncate then write.
        let mut file =
            File::create(path).map_err(|error| io_error("cannot create", path, &error))?;
        file.write_all(data.as_bytes())
            .map_err(|error| io_error("cannot write", path, &error))
    }

    fn list_dir(&mut self, path: &str) -> Result<Vec<String>, Diagnostic> {
        let entries =
            std::fs::read_dir(path).map_err(|error| io_error("cannot list", path, &error))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| io_error("cannot list", path, &error))?;
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    fn env_var(&mut self, name: &str) -> Result<Option<String>, Diagnostic> {
        match std::env::var(name) {
            Ok(value) => Ok(Some(value)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(Diagnostic::runtime(
                codes::ENV,
                format!("environment variable `{name}` is not valid Unicode"),
                Span::default(),
            )
            .recoverable()),
        }
    }
}

fn io_error(action: &str, path: &str, error: &std::io::Error) -> Diagnostic {
    Diagnostic::runtime(
        codes::IO,
        format!("{action} `{path}`: {error}"),
        Span::default(),
    )
    .recoverable()
}

struct StdinLines {
    stdin: std::io::Stdin,
    line: usize,
}

impl LineSource for StdinLines {
    fn next_line(&mut self) -> Result<Option<String>, Diagnostic> {
        let mut buffer = Vec::new();
        let read = {
            let mut lock = self.stdin.lock();
            lock.read_until(b'\n', &mut buffer)
        };
        match read {
            Ok(0) => Ok(None),
            Ok(_) => {
                self.line += 1;
                decode_line(buffer, "<stdin>", self.line).map(Some)
            }
            Err(error) => Err(io_error("cannot read", "<stdin>", &error)),
        }
    }
}

struct FileLines {
    path: String,
    reader: Option<BufReader<File>>,
    line: usize,
}

impl LineSource for FileLines {
    fn next_line(&mut self) -> Result<Option<String>, Diagnostic> {
        // Lazy open: `lines(path)` never touches the filesystem before the
        // first pull, so `lines("absent") ?? []` keeps a deferred error.
        if self.reader.is_none() {
            let file = File::open(&self.path)
                .map_err(|error| io_error("cannot open", &self.path, &error))?;
            self.reader = Some(BufReader::new(file));
        }
        let mut buffer = Vec::new();
        let read = match self.reader.as_mut() {
            Some(reader) => reader.read_until(b'\n', &mut buffer),
            None => Ok(0),
        };
        match read {
            Ok(0) => {
                self.reader = None;
                Ok(None)
            }
            Ok(_) => {
                self.line += 1;
                match decode_line(buffer, &self.path, self.line) {
                    Ok(text) => Ok(Some(text)),
                    Err(diagnostic) => {
                        self.reader = None;
                        Err(diagnostic)
                    }
                }
            }
            Err(error) => {
                self.reader = None;
                Err(io_error("cannot read", &self.path, &error))
            }
        }
    }
}

/// Removes `\n` or `\r\n`; invalid UTF-8 is an operational error.
fn decode_line(bytes: Vec<u8>, origin: &str, line: usize) -> Result<String, Diagnostic> {
    let mut text = String::from_utf8(bytes).map_err(|_| {
        Diagnostic::runtime(
            codes::IO,
            format!("invalid UTF-8 in `{origin}` at line {line}"),
            Span::default(),
        )
        .recoverable()
    })?;
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    Ok(text)
}
