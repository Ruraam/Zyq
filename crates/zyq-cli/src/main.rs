//! The `zyq` command-line interpreter.

use std::io::{Read, Write};
use std::process::ExitCode;

use zyq_core::interp::Output;
use zyq_core::{codes, Diagnostic, Engine, Span, Value};
use zyq_std::install;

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
        )),
    }
}

fn usage() -> &'static str {
    "usage: zyq -e <program> [args...]\n       zyq <file.zyq> [args...]\n       zyq - [args...]   (program on stdin)"
}

fn main() -> ExitCode {
    let code = run();
    ExitCode::from(code as u8)
}

fn run() -> i32 {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(first) = argv.first() else {
        eprintln!("{}", usage());
        return 2;
    };
    if first == "-h" || first == "--help" {
        println!("{}", usage());
        return 0;
    }

    let (source, program_args, implicit_print) = if first == "-e" {
        let Some(program) = argv.get(1) else {
            eprintln!("zyq: -e requires a program");
            eprintln!("{}", usage());
            return 2;
        };
        (program.clone(), argv[2..].to_vec(), true)
    } else if first == "-" {
        let mut source = String::new();
        if let Err(error) = std::io::stdin().read_to_string(&mut source) {
            eprintln!("E_IO: cannot read program from stdin: {error}");
            return 1;
        }
        (source, argv[1..].to_vec(), false)
    } else if first.starts_with('-') {
        eprintln!("zyq: unknown option `{first}`");
        eprintln!("{}", usage());
        return 2;
    } else {
        let path = &first;
        match std::fs::read_to_string(path) {
            Ok(source) => (source, argv[1..].to_vec(), false),
            Err(error) => {
                eprintln!("E_IO: cannot read `{path}`: {error}");
                return 1;
            }
        }
    };

    // The interpreter runs on a thread with a known, generous stack so the
    // depth guard is reliable regardless of the process stack limit.
    const INTERPRETER_STACK: usize = 32 * 1024 * 1024;
    const INTERPRETER_DEPTH: usize = 256;

    let thread_source = source.clone();
    let thread_args = program_args.clone();
    let spawned = std::thread::Builder::new()
        .name("zyq-interpreter".to_string())
        .stack_size(INTERPRETER_STACK)
        .spawn(move || {
            run_program(
                &thread_source,
                thread_args,
                implicit_print,
                INTERPRETER_DEPTH,
            )
        });
    match spawned {
        Ok(handle) => match handle.join() {
            Ok(result) => finish(result, &source),
            Err(_) => {
                eprintln!("E_INTERNAL: interpreter thread panicked");
                1
            }
        },
        Err(_) => finish(
            run_program(&source, program_args, implicit_print, 64),
            &source,
        ),
    }
}

fn run_program(
    source: &str,
    args: Vec<String>,
    implicit_print: bool,
    max_depth: usize,
) -> Result<Option<String>, Diagnostic> {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_output(Box::new(StdoutOutput));
    engine.set_args(args);
    engine.set_max_call_depth(max_depth);
    let outcome = engine.run(source)?;
    if implicit_print {
        if let Some(value) = outcome.last_value {
            if !matches!(value, Value::None) {
                return engine.format_value(&value).map(Some);
            }
        }
    }
    Ok(None)
}

fn finish(result: Result<Option<String>, Diagnostic>, source: &str) -> i32 {
    match result {
        Ok(None) => 0,
        Ok(Some(line)) => match write_stdout(&format!("{line}\n")) {
            Ok(()) => 0,
            Err(diagnostic) => diagnose(diagnostic, source),
        },
        Err(diagnostic) => diagnose(diagnostic, source),
    }
}

fn diagnose(diagnostic: Diagnostic, source: &str) -> i32 {
    if diagnostic.code == "E_BROKEN_PIPE" {
        return 0;
    }
    eprintln!("{}", diagnostic.render(source));
    diagnostic.exit_code()
}
