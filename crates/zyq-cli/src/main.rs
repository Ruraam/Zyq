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

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_output(Box::new(StdoutOutput));
    engine.set_args(program_args);

    let result = engine.run(&source);
    match result {
        Ok(outcome) => {
            if implicit_print {
                if let Some(value) = outcome.last_value {
                    if !matches!(value, Value::None) {
                        match engine.format_value(&value) {
                            Ok(rendered) => {
                                if let Err(diagnostic) = write_stdout(&format!("{rendered}\n")) {
                                    if diagnostic.code == "E_BROKEN_PIPE" {
                                        return 0;
                                    }
                                    eprintln!("{}", diagnostic.render(&source));
                                    return diagnostic.exit_code();
                                }
                            }
                            Err(diagnostic) => {
                                eprintln!("{}", diagnostic.render(&source));
                                return diagnostic.exit_code();
                            }
                        }
                    }
                }
            }
            0
        }
        Err(diagnostic) => {
            if diagnostic.code == "E_BROKEN_PIPE" {
                return 0;
            }
            eprintln!("{}", diagnostic.render(&source));
            diagnostic.exit_code()
        }
    }
}
