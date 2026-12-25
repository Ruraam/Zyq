//! Capability, host and stream integration tests for the standard library.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use zyq_core::host::{Host, LineSource, ProcessOutput};
use zyq_core::{codes, Capability, Diagnostic, Engine, Span, Value};
use zyq_std::install;

#[derive(Default, Clone)]
struct MemoryState {
    stdin: Vec<String>,
    files: HashMap<String, String>,
    dirs: HashMap<String, Vec<String>>,
    env: HashMap<String, String>,
}

#[derive(Clone)]
struct MemoryHost {
    state: Rc<RefCell<MemoryState>>,
}

struct MemoryLines {
    lines: Vec<String>,
    index: usize,
    missing: Option<String>,
}

impl LineSource for MemoryLines {
    fn next_line(&mut self) -> Result<Option<String>, Diagnostic> {
        if let Some(path) = &self.missing {
            return Err(Diagnostic::runtime(
                codes::IO,
                format!("cannot open `{path}`"),
                Span::default(),
            )
            .recoverable());
        }
        if self.index < self.lines.len() {
            let line = self.lines[self.index].clone();
            self.index += 1;
            Ok(Some(line))
        } else {
            Ok(None)
        }
    }
}

impl Host for MemoryHost {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic> {
        Ok(Box::new(MemoryLines {
            lines: self.state.borrow().stdin.clone(),
            index: 0,
            missing: None,
        }))
    }

    fn open_lines(&mut self, path: &str) -> Result<Box<dyn LineSource>, Diagnostic> {
        // Deliberately lazy: a missing file only fails on the first pull.
        let state = self.state.borrow();
        match state.files.get(path) {
            Some(content) => Ok(Box::new(MemoryLines {
                lines: content.lines().map(str::to_string).collect(),
                index: 0,
                missing: None,
            })),
            None => Ok(Box::new(MemoryLines {
                lines: Vec::new(),
                index: 0,
                missing: Some(path.to_string()),
            })),
        }
    }

    fn read_file(&mut self, path: &str) -> Result<String, Diagnostic> {
        let state = self.state.borrow();
        let value = state.files.get(path).cloned();
        drop(state);
        value.ok_or_else(|| {
            Diagnostic::runtime(codes::IO, format!("cannot read `{path}`"), Span::default())
                .recoverable()
        })
    }

    fn write_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic> {
        self.state
            .borrow_mut()
            .files
            .insert(path.to_string(), data.to_string());
        Ok(())
    }

    fn list_dir(&mut self, path: &str) -> Result<Vec<String>, Diagnostic> {
        let state = self.state.borrow();
        let entries = state.dirs.get(path).cloned();
        drop(state);
        entries.ok_or_else(|| {
            Diagnostic::runtime(codes::IO, format!("cannot list `{path}`"), Span::default())
                .recoverable()
        })
    }

    fn env_var(&mut self, name: &str) -> Result<Option<String>, Diagnostic> {
        Ok(self.state.borrow().env.get(name).cloned())
    }

    fn append_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic> {
        let mut state = self.state.borrow_mut();
        if state.dirs.contains_key(path) {
            return Err(Diagnostic::runtime(
                codes::IO,
                format!("cannot append to `{path}`: is a directory"),
                Span::default(),
            )
            .recoverable());
        }
        state
            .files
            .entry(path.to_string())
            .or_default()
            .push_str(data);
        Ok(())
    }

    fn path_exists(&mut self, path: &str) -> Result<bool, Diagnostic> {
        let state = self.state.borrow();
        Ok(state.files.contains_key(path) || state.dirs.contains_key(path))
    }

    fn path_is_file(&mut self, path: &str) -> Result<bool, Diagnostic> {
        Ok(self.state.borrow().files.contains_key(path))
    }

    fn path_is_dir(&mut self, path: &str) -> Result<bool, Diagnostic> {
        Ok(self.state.borrow().dirs.contains_key(path))
    }

    fn run_process(&mut self, argv: &[String]) -> Result<ProcessOutput, Diagnostic> {
        if argv.first().map(String::as_str) == Some("missing") {
            return Err(
                Diagnostic::runtime(codes::IO, "cannot run `missing`", Span::default())
                    .recoverable(),
            );
        }
        Ok(ProcessOutput {
            code: Some(3),
            signal: None,
            out: argv.join("|"),
            err: "err".to_string(),
            truncated: true,
        })
    }
}

fn make_engine(state: &Rc<RefCell<MemoryState>>, capabilities: &[Capability]) -> Engine {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_host(Box::new(MemoryHost {
        state: state.clone(),
    }));
    engine.grant_capabilities(capabilities.iter().copied());
    engine
}

fn install_stdin(engine: &mut Engine) -> Result<(), Diagnostic> {
    let source = engine.host_stdin_lines(Span::default())?;
    let stream = engine.make_line_stream(source, Span::default());
    engine.set_global("stdin", stream);
    Ok(())
}

fn eval(mut engine: Engine, source: &str) -> Result<String, Diagnostic> {
    let outcome = engine.run(source)?;
    let mut lines = engine.emitted_lines();
    if let Some(value) = outcome.last_value {
        if !matches!(value, Value::None) {
            lines.push(engine.format_value(&value)?);
        }
    }
    Ok(lines.join("\n"))
}

fn state_with_stdin(lines: &[&str]) -> Rc<RefCell<MemoryState>> {
    let state = MemoryState {
        stdin: lines.iter().map(|line| line.to_string()).collect(),
        ..MemoryState::default()
    };
    Rc::new(RefCell::new(state))
}

#[test]
fn matrix_v14_stdin_pipeline() {
    let state = state_with_stdin(&["ERROR a", "ok", "ERROR b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, r#">count(stdin|?contains(_,"ERROR"))"#).unwrap(),
        "2"
    );
}

#[test]
fn matrix_v15_env_with_coalesce() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(engine, r#"port=num(env("PORT")) ?? 8080; >port"#).unwrap(),
        "8080"
    );
}

#[test]
fn matrix_i14_capability_denied_in_embedded_mode() {
    let mut engine = Engine::new();
    install(&mut engine);
    let error = engine.run(r#">read("absent.txt")"#).unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY);
}

#[test]
fn capability_denial_is_never_recovered_by_coalesce() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[]);
    assert_eq!(
        eval(engine, r#">read("/a") ?? "fallback""#)
            .unwrap_err()
            .code,
        codes::CAPABILITY
    );
    let engine = make_engine(&state, &[]);
    assert_eq!(
        eval(engine, r#">env("X") ?? "fallback""#).unwrap_err().code,
        codes::CAPABILITY
    );
    let engine = make_engine(&state, &[]);
    assert_eq!(
        eval(engine, r#">args() ?? []"#).unwrap_err().code,
        codes::CAPABILITY
    );
}

#[test]
fn lines_open_is_deferred_and_both_forms_differ() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(engine, r#"s=lines("absent.txt") ?? []; >type(s)"#).unwrap(),
        "stream"
    );

    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(
            engine,
            r#"n=count(lines("absent.txt")) ?? 0; >n, last_error()["code"]"#
        )
        .unwrap(),
        "0 E_IO"
    );

    // The stored stream still fails when it is consumed later.
    let engine = make_engine(&state, &Capability::ALL);
    let error = eval(engine, r#"s=lines("absent.txt") ?? []; >count(s)"#).unwrap_err();
    assert_eq!(error.code, codes::IO);
}

#[test]
fn files_environment_and_args() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    {
        let mut state = state.borrow_mut();
        state
            .dirs
            .insert("/d".to_string(), vec!["a".to_string(), "b".to_string()]);
        state.env.insert("PORT".to_string(), "9000".to_string());
    }
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(
            engine,
            r#"write("/f","héllo"); >read("/f"), list_dir("/d"), env("PORT")"#
        )
        .unwrap(),
        "héllo [\"a\", \"b\"] 9000"
    );

    let mut engine = make_engine(&state, &Capability::ALL);
    engine.set_args(vec!["one".to_string(), "two".to_string()]);
    assert_eq!(eval(engine, ">args()").unwrap(), "[\"one\", \"two\"]");
}

#[test]
fn stream_handle_is_shared_and_one_shot() {
    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(eval(engine, ">first(stdin), first(stdin)").unwrap(), "a b");

    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "s=stdin; >list(s), list(s)").unwrap(),
        "[\"a\", \"b\"] []"
    );
}

#[test]
fn take_zero_does_not_consume_the_stream() {
    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, ">count(take(0,stdin)), first(stdin)").unwrap(),
        "0 a"
    );
}

#[test]
fn required_granted_used_are_distinct() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    state
        .borrow_mut()
        .files
        .insert("/f".to_string(), "x".to_string());
    let mut engine = make_engine(&state, &[Capability::FsRead]);
    engine.set_required_capabilities([Capability::FsRead, Capability::Env]);
    assert_eq!(engine.granted_capabilities(), vec![Capability::FsRead]);
    assert_eq!(
        engine.required_capabilities(),
        vec![Capability::Env, Capability::FsRead]
    );
    engine.run(r#">read("/f")"#).unwrap();
    assert_eq!(engine.used_capabilities(), vec![Capability::FsRead]);
}

#[test]
fn env_error_is_recoverable() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(eval(engine, r#">env("NOPE") ?? "d""#).unwrap(), "d");
}

#[test]
fn run_uses_the_host_and_capability() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(engine, r#">run(["a","b"])"#).unwrap(),
        "{\"code\": 3, \"out\": \"a|b\", \"err\": \"err\", \"truncated\": true}"
    );

    let engine = make_engine(&state, &[]);
    assert_eq!(
        eval(engine, r#">run(["a"]) ?? "x""#).unwrap_err().code,
        codes::CAPABILITY
    );

    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(eval(engine, r#">run(["missing"]) ?? "no""#).unwrap(), "no");
}

#[test]
fn exit_in_embedded_mode_does_not_kill_the_host() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let mut engine = make_engine(&state, &Capability::ALL);
    let outcome = engine.run("exit(0)").unwrap();
    assert_eq!(outcome.exit.map(|signal| signal.0), Some(0));
    // The host survives and the same instance keeps working.
    engine.run(">1+1").unwrap();
    assert_eq!(engine.emitted_lines(), vec!["2"]);
    // `??` never recovers an exit.
    let outcome = engine.run("exit(0) ?? 1").unwrap();
    assert_eq!(outcome.exit.map(|signal| signal.0), Some(0));
}

#[test]
fn deferred_exit_is_returned_to_the_host() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let mut engine = make_engine(&state, &Capability::ALL);
    let outcome = engine.run("1..3|(_+exit(7))").unwrap();
    let value = outcome.last_value.unwrap();
    let error = engine.format_value(&value).unwrap_err();
    assert_eq!(error.exit_signal(), Some(7));
    // The host is still alive after the deferred signal.
    engine.run(">1").unwrap();
    assert_eq!(engine.emitted_lines(), vec!["1"]);

    let outcome = engine.run("list(1..3|(_+exit(7)))").unwrap();
    assert_eq!(outcome.exit.map(|signal| signal.0), Some(7));
}

#[test]
fn fuel_covers_stream_filter_traversal() {
    let state = state_with_stdin(
        &(0..100)
            .map(|i| format!("line{i}"))
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    engine.set_fuel(4);
    let error = engine.run(r#">count(stdin|?(_=="never"))"#).unwrap_err();
    assert_eq!(error.code, codes::FUEL);
}

#[test]
fn c03_flatten_keeps_stream_handles_intact() {
    let state = state_with_stdin(&["x", "y"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "s=stdin; r=flatten([s]); >first(s)").unwrap(),
        "x"
    );

    let state = state_with_stdin(&["x", "y"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(
            engine,
            "s=stdin; t=s; r=flatten([s,t]); >first(r[0]), first(r[1]), r[0]==s"
        )
        .unwrap(),
        "x y true"
    );

    let state = state_with_stdin(&["x"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "s=stdin; list(s); r=flatten([s]); >list(r[0])").unwrap(),
        "[]"
    );

    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(
            engine,
            r#"s=lines("/absent.txt"); r=flatten([s]); >count(r[0])"#
        )
        .unwrap_err()
        .code,
        codes::IO
    );
}

#[test]
fn c04_flatten_stream_is_lazy() {
    let state = state_with_stdin(&["a b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, r#">list(flatten(stdin|split(_," ")))"#).unwrap(),
        r#"["a", "b", "c"]"#
    );

    let state = state_with_stdin(&["a"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(eval(engine, ">type(flatten(stdin))").unwrap(), "stream");
}

#[test]
fn c05_zip_streams_deferred_length_and_early_stop() {
    let state = state_with_stdin(&["a", "b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    let error = eval(engine, "t=take(1,stdin); z=zip(t,stdin); list(z)").unwrap_err();
    assert_eq!(error.code, codes::LENGTH);

    let state = state_with_stdin(&["a", "b", "c", "d"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, ">list(take(2, zip(stdin,stdin)))").unwrap(),
        r#"[["a", "b"], ["c", "d"]]"#
    );

    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(engine, r#"s=lines("/absent.txt"); >list(zip(s,s))"#)
            .unwrap_err()
            .code,
        codes::IO
    );
}

#[test]
fn c06_enumerate_stream_is_lazy() {
    let state = state_with_stdin(&["a", "b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, ">list(take(2, enumerate(stdin)))").unwrap(),
        r#"[[0, "a"], [1, "b"]]"#
    );
}

#[test]
fn b3_bis_generalized_zip_with_streams() {
    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "z=zip([1,2],stdin); >list(z), type(z)").unwrap(),
        r#"[[1, "a"], [2, "b"]] stream"#
    );

    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "z=zip(stdin,[1,2]); >list(z)").unwrap(),
        r#"[["a", 1], ["b", 2]]"#
    );

    let state = state_with_stdin(&["a", "b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "z=zip(1..3,stdin); >list(z)").unwrap(),
        r#"[[1, "a"], [2, "b"], [3, "c"]]"#
    );

    let state = state_with_stdin(&["a", "b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "z=zip(1..3|(_*10),stdin); >list(z)").unwrap(),
        r#"[[10, "a"], [20, "b"], [30, "c"]]"#
    );
}

#[test]
fn b3_bis_zip_mismatch_messages_and_edges() {
    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    let error = eval(engine, "z=zip([1],stdin); list(z)").unwrap_err();
    assert_eq!(error.code, codes::LENGTH);
    assert!(!error.message.contains("0 and 0"), "{}", error.message);
    assert!(error.message.contains("zip"), "{}", error.message);

    let state = state_with_stdin(&["a"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "z=zip([1,2],stdin); list(z)")
            .unwrap_err()
            .code,
        codes::LENGTH
    );

    let state = state_with_stdin(&[]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(eval(engine, "z=zip([],stdin); >list(z)").unwrap(), "[]");

    let state = state_with_stdin(&["a", "b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(
            engine,
            "z=zip(stdin,1..1000000000); >list(take(2,z)), first(stdin)"
        )
        .unwrap(),
        "[[\"a\", 1], [\"b\", 2]] c"
    );

    let state = state_with_stdin(&["a", "b", "c"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, "s=stdin; z=zip(s,1..3); >list(z), list(s)").unwrap(),
        "[[\"a\", 1], [\"b\", 2], [\"c\", 3]] []"
    );

    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(engine, r#"s=lines("/absent.txt"); z=zip([1],s); >list(z)"#)
            .unwrap_err()
            .code,
        codes::IO
    );
}

#[test]
fn b3_bis_zip_pulls_are_charged() {
    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    engine.set_fuel(4);
    assert_eq!(
        engine.run("count(zip(1..100000,stdin))").unwrap_err().code,
        codes::FUEL
    );
}

#[test]
fn b4_lexical_paths_need_no_host_or_capability() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(r#">basename("x/y"), dirname("x/y"), join_path(["a","b"])"#)
        .unwrap();
    assert_eq!(engine.emitted_lines(), vec!["y x a/b"]);
    let error = engine.run(r#"exists("/")"#).unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY);
}

#[test]
fn b4_host_file_primitives() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    state.borrow_mut().dirs.insert("/d".to_string(), Vec::new());
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(
            engine,
            r#"append_file("/f","a"); append_file("/f","b"); >read("/f"), exists("/f"), is_file("/f"), is_dir("/f"), exists("/d"), is_dir("/d"), exists("/x")"#
        )
        .unwrap(),
        "ab true true false true true false"
    );

    let engine = make_engine(&state, &[]);
    assert_eq!(
        eval(engine, r#">exists("/f") ?? false"#).unwrap_err().code,
        codes::CAPABILITY
    );
}

#[test]
fn b4_join_path_requires_a_real_list_of_strings() {
    let state = state_with_stdin(&["a", "b"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        engine.run("join_path(stdin)").unwrap_err().code,
        codes::TYPE
    );
    // The stream was not consumed by the rejected call.
    engine.run(">first(stdin)").unwrap();
    assert_eq!(engine.emitted_lines(), vec!["a"]);

    let mut engine = Engine::new();
    install(&mut engine);
    assert_eq!(engine.run("join_path(1..3)").unwrap_err().code, codes::TYPE);
    assert_eq!(
        engine.run(r#"join_path("abc")"#).unwrap_err().code,
        codes::TYPE
    );
    assert_eq!(
        engine.run(r#"join_path([1,"a"])"#).unwrap_err().code,
        codes::TYPE
    );
}

#[test]
fn m03_mean_consumes_the_stream_once() {
    let state = state_with_stdin(&["1", "2", "3"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    assert_eq!(
        eval(engine, ">mean(stdin|num), count(stdin)").unwrap(),
        "2.0 0"
    );

    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &Capability::ALL);
    assert_eq!(
        eval(engine, r#"mean(lines("/absent.txt")) ?? 0"#).unwrap(),
        "0"
    );
}

#[test]
fn first_on_an_exhausted_stream_is_empty_error() {
    let state = state_with_stdin(&["1"]);
    let mut engine = make_engine(&state, &Capability::ALL);
    install_stdin(&mut engine).unwrap();
    let error = eval(engine, "list(stdin); first(stdin)").unwrap_err();
    assert_eq!(error.code, codes::EMPTY);
}

#[test]
fn d3_materializations_are_accounted() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    state
        .borrow_mut()
        .files
        .insert("/f".to_string(), "a".repeat(10_000));

    let mut engine = make_engine(&state, &Capability::ALL);
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        eval(engine, r#"read("/f")"#).unwrap_err().code,
        codes::MEMORY
    );

    let mut engine = make_engine(&state, &Capability::ALL);
    engine.run(r#"x=repeat("a",10000)"#).unwrap();
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        engine.run(r#"join([x,x],",")"#).unwrap_err().code,
        codes::MEMORY
    );

    let mut engine = make_engine(&state, &Capability::ALL);
    engine.run(r#"x=repeat("a",10000)"#).unwrap();
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        engine.run(r#"replace(x,"a","bb")"#).unwrap_err().code,
        codes::MEMORY
    );
}

// ---------------------------------------------------------------------------
// Bash compatibility mode
// ---------------------------------------------------------------------------

#[test]
fn bash_requires_process_capability() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[]);
    let error = eval(engine, r#"bash("echo hi")"#).unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY);
}

#[test]
fn bash_file_requires_process_capability() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[]);
    let error = eval(engine, r#"bash_file("script.sh", [])"#).unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY);
}

#[test]
fn bash_available_requires_process_capability() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[]);
    let error = eval(engine, r#"bash_available()"#).unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY);
}

#[test]
fn bash_returns_run_shaped_output() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[Capability::Process]);
    assert_eq!(
        eval(
            engine,
            r#"r=bash("echo hi"); >r["out"], r["err"], r["code"], r["truncated"]"#
        )
        .unwrap(),
        "bash|-c|echo hi err 3 true"
    );
}

#[test]
fn bash_file_passes_args_without_shell_interpolation() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[Capability::Process]);
    assert_eq!(
        eval(
            engine,
            r#"r=bash_file("legacy script.sh", ["a b", "$HOME", "semi;colon", "--flag"]); >r["out"]"#
        )
        .unwrap(),
        "bash|--|legacy script.sh|a b|$HOME|semi;colon|--flag"
    );
}

#[test]
fn bash_file_defaults_to_no_args() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[Capability::Process]);
    assert_eq!(
        eval(engine, r#"r=bash_file("script.sh"); >r["out"]"#).unwrap(),
        "bash|--|script.sh"
    );
}

struct NoBashHost;
impl Host for NoBashHost {
    fn stdin_lines(&mut self) -> Result<Box<dyn LineSource>, Diagnostic> {
        unimplemented!()
    }
    fn open_lines(&mut self, _path: &str) -> Result<Box<dyn LineSource>, Diagnostic> {
        unimplemented!()
    }
    fn read_file(&mut self, _path: &str) -> Result<String, Diagnostic> {
        unimplemented!()
    }
    fn write_file(&mut self, _path: &str, _data: &str) -> Result<(), Diagnostic> {
        unimplemented!()
    }
    fn append_file(&mut self, _path: &str, _data: &str) -> Result<(), Diagnostic> {
        unimplemented!()
    }
    fn list_dir(&mut self, _path: &str) -> Result<Vec<String>, Diagnostic> {
        unimplemented!()
    }
    fn env_var(&mut self, _name: &str) -> Result<Option<String>, Diagnostic> {
        unimplemented!()
    }
    fn path_exists(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        unimplemented!()
    }
    fn path_is_file(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        unimplemented!()
    }
    fn path_is_dir(&mut self, _path: &str) -> Result<bool, Diagnostic> {
        unimplemented!()
    }
    fn run_process(&mut self, argv: &[String]) -> Result<ProcessOutput, Diagnostic> {
        if argv.first().map(String::as_str) == Some("bash") {
            return Err(Diagnostic::runtime(
                codes::IO,
                "cannot run `bash`: No such file or directory",
                Span::default(),
            )
            .recoverable());
        }
        Ok(ProcessOutput {
            code: Some(0),
            signal: None,
            out: String::new(),
            err: String::new(),
            truncated: false,
        })
    }
}

#[test]
fn bash_available_false_when_bash_missing() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.grant_capabilities([Capability::Process]);
    engine.set_host(Box::new(NoBashHost));
    let outcome = engine.run(r#">bash_available()"#).unwrap();
    let mut lines = engine.emitted_lines();
    if let Some(value) = outcome.last_value {
        if !matches!(value, Value::None) {
            lines.push(engine.format_value(&value).unwrap());
        }
    }
    assert_eq!(lines.join("\n"), "false");
}

#[test]
fn bash_available_true_when_bash_runs() {
    let state = Rc::new(RefCell::new(MemoryState::default()));
    let engine = make_engine(&state, &[Capability::Process]);
    assert_eq!(eval(engine, r#">bash_available()"#).unwrap(), "true");
}
