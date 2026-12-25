//! The `zyq` command-line interpreter.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::process::{Command, ExitCode, Stdio};

use zyq_core::host::{Capability, Host, LineSource, ProcessOutput};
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
    "usage: zyq [--json] [--manifest <file>] -e <program> [args...]\n       zyq [--json] [--manifest <file>] <file.zyq> [args...]\n       zyq [--json] [--manifest <file>] - [args...]   (program on stdin)\n       zyq [--json] [--manifest <file>] expand|check (<file.zyq> | -e <program> | -)\n       zyq [--json] [--repl] [args...]\n       zyq install <script.zyq> [name] [--allow ...] [--manifest <file>]"
}

fn main() -> ExitCode {
    let code = run();
    ExitCode::from(code as u8)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Run,
    Expand,
    Check,
    Repl,
    Install,
}

#[derive(Clone, Default)]
struct Limits {
    fuel: Option<u64>,
    memory: Option<usize>,
    deadline: Option<std::time::Duration>,
    run_timeout: Option<std::time::Duration>,
}

struct Cli {
    json: bool,
    manifest: Option<String>,
    allow: HashSet<Capability>,
    deny: HashSet<Capability>,
    allow_all: bool,
    limits: Limits,
    source: String,
    args: Vec<String>,
    implicit_print: bool,
    program_from_stdin: bool,
    script_path: Option<String>,
    mode: Mode,
    install_name: Option<String>,
}

fn run() -> i32 {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_cli(&argv) {
        Ok(cli) => cli,
        Err(code) => return code,
    };

    if cli.mode == Mode::Install {
        return run_install(&cli);
    }

    let policy = match capability_policy(&cli) {
        Ok(policy) => policy,
        Err(diagnostic) => return diagnose(diagnostic, "", cli.json),
    };

    if cli.mode == Mode::Repl {
        return spawn_repl(cli.json, cli.args, policy.granted, cli.limits);
    }
    if cli.mode == Mode::Expand || cli.mode == Mode::Check {
        return run_tool(&cli, &policy.granted, policy.restricted);
    }

    let stdin_available = if cli.program_from_stdin {
        false
    } else {
        policy.granted.contains(&Capability::Stdin)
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
        capabilities: policy.granted,
        limits: cli.limits,
        stdin_available,
        stdin_reason,
    };
    let thread_options = RunOptions {
        source: options.source.clone(),
        args: options.args.clone(),
        implicit_print: options.implicit_print,
        capabilities: options.capabilities.clone(),
        limits: options.limits.clone(),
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
    let mut allow = HashSet::new();
    let mut deny = HashSet::new();
    let mut allow_all = false;
    let mut limits = Limits::default();
    let mut repl = false;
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
            "--allow" => {
                let Some(list) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --allow requires a list"));
                };
                allow.extend(parse_capability_list(list, json, "--allow")?);
                index += 2;
            }
            "--deny" => {
                let Some(list) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --deny requires a list"));
                };
                deny.extend(parse_capability_list(list, json, "--deny")?);
                index += 2;
            }
            "--allow-all" => {
                allow_all = true;
                index += 1;
            }
            "--fuel" => {
                let Some(value) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --fuel requires a value"));
                };
                limits.fuel = Some(parse_u64(value, "--fuel", json)?);
                index += 2;
            }
            "--deadline" => {
                let Some(value) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --deadline requires a value"));
                };
                limits.deadline = Some(std::time::Duration::from_millis(parse_u64(
                    value,
                    "--deadline",
                    json,
                )?));
                index += 2;
            }
            "--memory" => {
                let Some(value) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --memory requires a value"));
                };
                let bytes = parse_u64(value, "--memory", json)?;
                limits.memory = Some(usize::try_from(bytes).map_err(|_| {
                    usage_error(json, "zyq: --memory value is too large for this target")
                })?);
                index += 2;
            }
            "--run-timeout" => {
                let Some(value) = argv.get(index + 1) else {
                    return Err(usage_error(json, "zyq: --run-timeout requires a value"));
                };
                let millis = parse_u64(value, "--run-timeout", json)?;
                // 0 is accepted: the deadline expires at spawn time, so
                // every run() call times out (see wait_with_timeout).
                limits.run_timeout = Some(std::time::Duration::from_millis(millis));
                index += 2;
            }
            "--" => {
                index += 1;
                break;
            }
            "--repl" => {
                repl = true;
                index += 1;
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return Err(0);
            }
            _ => break,
        }
    }
    let rest = &argv[index..];

    if repl {
        return Ok(Cli {
            json,
            manifest,
            allow,
            deny,
            allow_all,
            limits,
            source: String::new(),
            args: rest.to_vec(),
            implicit_print: false,
            program_from_stdin: false,
            script_path: None,
            mode: Mode::Repl,
            install_name: None,
        });
    }

    if rest.first().map(String::as_str) == Some("install") {
        let mut iargs = rest[1..].to_vec();
        let mut script: Option<String> = None;
        let mut name: Option<String> = None;
        let mut j = 0;
        while j < iargs.len() {
            match iargs[j].as_str() {
                "--allow" => {
                    j += 1;
                    if j >= iargs.len() {
                        return Err(usage_error(json, "zyq: --allow requires a capability list"));
                    }
                    allow.extend(parse_capability_list(&iargs[j], json, "--allow")?);
                }
                "--deny" => {
                    j += 1;
                    if j >= iargs.len() {
                        return Err(usage_error(json, "zyq: --deny requires a capability list"));
                    }
                    deny.extend(parse_capability_list(&iargs[j], json, "--deny")?);
                }
                "--allow-all" => {
                    allow_all = true;
                }
                "--manifest" => {
                    j += 1;
                    if j >= iargs.len() {
                        return Err(usage_error(json, "zyq: --manifest requires a file"));
                    }
                    manifest = Some(iargs[j].clone());
                }
                a if a.starts_with('-') => {
                    return Err(usage_error(json, &format!("zyq: unknown option `{a}`")))
                }
                _ => {
                    if script.is_none() {
                        script = Some(iargs[j].clone());
                    } else if name.is_none() {
                        name = Some(iargs[j].clone());
                    }
                }
            }
            j += 1;
        }
        let script =
            script.ok_or_else(|| usage_error(json, "zyq: install requires a script path"))?;
        return Ok(Cli {
            json,
            manifest,
            allow,
            deny,
            allow_all,
            limits,
            source: String::new(),
            args: vec![],
            implicit_print: false,
            program_from_stdin: false,
            script_path: Some(script),
            mode: Mode::Install,
            install_name: name,
        });
    }

    let (mode, rest) = match rest.first().map(String::as_str) {
        Some("expand") => (Mode::Expand, &rest[1..]),
        Some("check") => (Mode::Check, &rest[1..]),
        _ => (Mode::Run, rest),
    };
    if rest.is_empty() {
        if mode == Mode::Run && std::io::stdin().is_terminal() {
            return Ok(Cli {
                json,
                manifest,
                allow,
                deny,
                allow_all,
                limits,
                source: String::new(),
                args: Vec::new(),
                implicit_print: false,
                program_from_stdin: false,
                script_path: None,
                mode: Mode::Repl,
                install_name: None,
            });
        }
        return Err(usage_error(json, "zyq: missing program"));
    }

    let first = &rest[0];
    let (source, args, implicit_print, program_from_stdin, script_path) = if first == "-e" {
        let Some(program) = rest.get(1) else {
            return Err(usage_error(json, "zyq: -e requires a program"));
        };
        (program.clone(), program_args(&rest[2..]), true, false, None)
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
        (
            strip_shebang(source),
            program_args(&rest[1..]),
            false,
            true,
            None,
        )
    } else if first.starts_with('-') {
        return Err(usage_error(json, &format!("zyq: unknown option `{first}`")));
    } else {
        let path = first.clone();
        match std::fs::read_to_string(&path) {
            Ok(source) => (
                strip_shebang(source),
                program_args(&rest[1..]),
                false,
                false,
                Some(path),
            ),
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
    let mut cli = Cli {
        json,
        manifest,
        allow,
        deny,
        allow_all,
        limits,
        source,
        args,
        implicit_print,
        program_from_stdin,
        script_path,
        mode,
        install_name: None,
    };
    if cli.script_path.is_some() {
        let meta = parse_script_meta(&cli.source);
        apply_script_meta(&mut cli, meta, json)?;
    }
    Ok(cli)
}

fn strip_shebang(source: String) -> String {
    if source.starts_with("#!") {
        match source.find('\n') {
            Some(i) => format!("\n{}", &source[i + 1..]),
            None => String::new(),
        }
    } else {
        source
    }
}

#[derive(Clone, Default)]
struct ScriptMeta {
    allow: Vec<String>,
    deny: Vec<String>,
    allow_all: bool,
    manifest: Option<String>,
}

fn parse_script_meta(source: &str) -> ScriptMeta {
    let mut meta = ScriptMeta::default();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("#!") {
            continue;
        }
        if !trimmed.starts_with('#') {
            break;
        }
        let text = trimmed.trim_start_matches('#').trim();
        let text = if let Some(t) = text.strip_prefix("zyq:") {
            t.trim()
        } else {
            continue;
        };
        let parts: Vec<String> = text.split_whitespace().map(|s| s.to_string()).collect();
        let mut i = 0;
        while i < parts.len() {
            match parts[i].as_str() {
                "--allow" | "allow" => {
                    i += 1;
                    if i < parts.len() {
                        meta.allow.extend(
                            parts[i]
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty()),
                        );
                    }
                }
                "--deny" | "deny" => {
                    i += 1;
                    if i < parts.len() {
                        meta.deny.extend(
                            parts[i]
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty()),
                        );
                    }
                }
                "--allow-all" | "allow-all" => {
                    meta.allow_all = true;
                }
                "--manifest" | "manifest" => {
                    i += 1;
                    if i < parts.len() {
                        meta.manifest = Some(parts[i].clone());
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    meta
}

fn apply_script_meta(cli: &mut Cli, meta: ScriptMeta, json: bool) -> Result<(), i32> {
    if meta.allow_all {
        cli.allow_all = true;
    }
    if !meta.allow.is_empty() {
        cli.allow.extend(parse_capability_list(
            &meta.allow.join(","),
            json,
            "script header --allow",
        )?);
    }
    if !meta.deny.is_empty() {
        cli.deny.extend(parse_capability_list(
            &meta.deny.join(","),
            json,
            "script header --deny",
        )?);
    }
    if cli.manifest.is_none() {
        cli.manifest = meta.manifest;
    }
    Ok(())
}

fn parse_u64(value: &str, option: &str, json: bool) -> Result<u64, i32> {
    let strict = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    if !strict {
        return Err(usage_error(
            json,
            &format!("zyq: {option} expects a non-negative integer, got `{value}`"),
        ));
    }
    value.parse::<u64>().map_err(|_| {
        usage_error(
            json,
            &format!("zyq: {option} value is out of range: `{value}`"),
        )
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

fn run_install(cli: &Cli) -> i32 {
    let script_path = match &cli.script_path {
        Some(p) => p.clone(),
        None => {
            eprintln!("zyq: install requires a script path");
            return 2;
        }
    };
    let source = match std::fs::read_to_string(&script_path) {
        Ok(s) => s,
        Err(error) => {
            eprintln!("zyq: cannot read `{script_path}`: {error}");
            return 1;
        }
    };
    let meta = parse_script_meta(&source);

    // resolve command name
    let name = cli.install_name.clone().unwrap_or_else(|| {
        std::path::Path::new(&script_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("zyq-app")
            .to_string()
    });

    // collect capabilities: CLI --allow/--allow-all plus script header
    let allow_all = cli.allow_all || meta.allow_all;
    let mut allow: Vec<String> = cli.allow.iter().map(|c| c.name().to_string()).collect();
    // header allows
    if !meta.allow.is_empty() {
        // validate names
        for a in &meta.allow {
            if Capability::parse(a).is_none() {
                eprintln!("zyq: unknown capability `{a}` in script header");
                return 2;
            }
            if !allow.iter().any(|x| x == a) {
                allow.push(a.clone());
            }
        }
    }
    // header deny
    let mut deny: Vec<String> = cli.deny.iter().map(|c| c.name().to_string()).collect();
    for d in &meta.deny {
        if Capability::parse(d).is_none() {
            eprintln!("zyq: unknown capability `{d}` in script header");
            return 2;
        }
        if !deny.iter().any(|x| x == d) {
            deny.push(d.clone());
        }
    }
    let manifest = cli.manifest.clone().or(meta.manifest.clone());

    let apps_dir = "/usr/local/share/zyq/apps";
    let bin_dir = "/usr/local/bin";
    if let Err(e) = std::fs::create_dir_all(apps_dir) {
        eprintln!("zyq: cannot create {apps_dir}: {e}");
        return 1;
    }
    if let Err(e) = std::fs::create_dir_all(bin_dir) {
        eprintln!("zyq: cannot create {bin_dir}: {e}");
        return 1;
    }

    let installed_script = format!("{apps_dir}/{name}.zyq");
    if let Err(e) = std::fs::write(&installed_script, &source) {
        eprintln!("zyq: cannot write {installed_script}: {e}");
        return 1;
    }

    // build executable Zyq script in /usr/local/bin (written in Zyq)
    // Keep original source but ensure shebang + caps header are present.
    let mut wrapper = String::new();
    let body = if source.starts_with("#!") {
        // replace original shebang line with ours
        match source.find('\n') {
            Some(i) => source[i + 1..].to_string(),
            None => String::new(),
        }
    } else {
        source.clone()
    };
    wrapper.push_str("#!/usr/bin/env zyq\n");
    if allow_all {
        wrapper.push_str("# zyq: --allow-all\n");
    } else if !allow.is_empty() {
        wrapper.push_str(&format!("# zyq: --allow {}\n", allow.join(",")));
    }
    if !deny.is_empty() {
        wrapper.push_str(&format!("# zyq: --deny {}\n", deny.join(",")));
    }
    if let Some(m) = &manifest {
        wrapper.push_str(&format!("# zyq: --manifest {}\n", m));
    }
    // avoid duplicating an existing zyq header line from body
    let body = {
        let mut lines: Vec<&str> = body.lines().collect();
        while lines.first().map(|l| l.trim().is_empty()).unwrap_or(false) {
            lines.remove(0);
        }
        if lines
            .first()
            .map(|l| l.trim().starts_with("# zyq:"))
            .unwrap_or(false)
        {
            lines.remove(0);
        }
        let mut out = lines.join("\n");
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out
    };
    wrapper.push_str(&body);

    let wrapper_path = format!("{bin_dir}/{name}");
    if let Err(e) = std::fs::write(&wrapper_path, &wrapper) {
        eprintln!("zyq: cannot write {wrapper_path}: {e}");
        return 1;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&wrapper_path, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::set_permissions(&installed_script, std::fs::Permissions::from_mode(0o644));
    }

    println!("Installed {name}");
    println!("  script:  {installed_script}");
    println!("  command: {wrapper_path}");
    0
}

fn run_tool(cli: &Cli, capabilities: &HashSet<Capability>, restricted: bool) -> i32 {
    let program = match zyq_core::parser::Parser::parse_program(&cli.source) {
        Ok(program) => program,
        Err(diagnostic) => return diagnose(diagnostic, &cli.source, cli.json),
    };
    match cli.mode {
        Mode::Expand => match write_stdout(&zyq_core::expand_program(&program)) {
            Ok(()) => 0,
            Err(diagnostic) => diagnose(diagnostic, &cli.source, cli.json),
        },
        Mode::Check => {
            let mut probe = Engine::new();
            install(&mut probe);
            let mut globals: HashSet<String> = probe.global_names().into_iter().collect();
            globals.insert("stdin".to_string());
            let mut arities = std::collections::HashMap::new();
            for name in probe.global_names() {
                if let Some(arity) = probe.native_arity(&name) {
                    arities.insert(name, arity);
                }
            }
            let declared = if restricted {
                Some(capabilities.clone())
            } else {
                None
            };
            let options = zyq_core::CheckOptions {
                globals: &globals,
                capabilities: declared.as_ref(),
                capability_of: zyq_std::capability_for,
                arities: &arities,
            };
            let diagnostics = zyq_core::check_program(&program, &options);
            for diagnostic in &diagnostics {
                if cli.json {
                    eprintln!("{}", diagnostic.render_json(&cli.source));
                } else {
                    eprintln!("{}", diagnostic.render(&cli.source));
                }
            }
            if diagnostics.is_empty() {
                0
            } else {
                2
            }
        }
        _ => 0,
    }
}

fn spawn_repl(json: bool, args: Vec<String>, granted: HashSet<Capability>, limits: Limits) -> i32 {
    let thread_args = args.clone();
    let thread_granted = granted.clone();
    let thread_limits = limits.clone();
    let spawned = std::thread::Builder::new()
        .name("zyq-repl".to_string())
        .stack_size(INTERPRETER_STACK)
        .spawn(move || {
            run_repl(
                json,
                thread_args,
                INTERPRETER_DEPTH,
                thread_granted,
                thread_limits,
            )
        });
    match spawned {
        Ok(handle) => handle.join().unwrap_or(1),
        Err(_) => run_repl(json, args, DEFAULT_INLINE_DEPTH, granted, limits),
    }
}

/// (Re-)arms the REPL deadline as an explicit absolute deadline.
/// `set_deadline_after` never loosens an existing deadline, so the
/// per-entry REPL budget must replace it through `set_deadline`.
/// An unrepresentable duration leaves the current deadline untouched.
fn apply_repl_deadline(engine: &mut Engine, duration: std::time::Duration) {
    if let Some(at) = std::time::Instant::now().checked_add(duration) {
        engine.set_deadline(at);
    }
}

fn run_repl(
    json: bool,
    args: Vec<String>,
    max_depth: usize,
    capabilities: HashSet<Capability>,
    limits: Limits,
) -> i32 {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_output(Box::new(StdoutOutput));
    engine.set_args(args);
    engine.set_max_call_depth(max_depth);
    if let Some(fuel) = limits.fuel {
        engine.set_fuel(fuel);
    }
    if let Some(memory) = limits.memory {
        engine.set_memory_limit(Some(memory));
    }
    if let Some(deadline) = limits.deadline {
        apply_repl_deadline(&mut engine, deadline);
    }
    let run_timeout = limits.run_timeout;
    engine.set_host(Box::new(CliHost { run_timeout }));
    engine.grant_capabilities(capabilities);
    engine.set_stdin_unavailable("stdin is reserved for the REPL input");

    let interactive = std::io::stdin().is_terminal();
    let mut buffer = String::new();
    loop {
        if interactive {
            let prompt = if buffer.is_empty() { "zyq> " } else { "...> " };
            if let Err(diagnostic) = write_stdout(prompt) {
                return repl_output_failure(diagnostic);
            }
        }
        let mut line = String::new();
        let at_eof = match std::io::stdin().read_line(&mut line) {
            Ok(0) => true,
            Ok(_) => {
                buffer.push_str(&line);
                false
            }
            Err(error) => {
                eprintln!("E_IO: cannot read REPL input: {error}");
                return 1;
            }
        };
        if at_eof && buffer.trim().is_empty() {
            break;
        }
        match zyq_core::parser::Parser::parse_program(&buffer) {
            Ok(_) => {
                let source = std::mem::take(&mut buffer);
                // Budget per entry, not per session.
                if let Some(fuel) = limits.fuel {
                    engine.set_fuel(fuel);
                }
                if let Some(deadline) = limits.deadline {
                    apply_repl_deadline(&mut engine, deadline);
                }
                match engine.run(&source) {
                    Ok(outcome) => {
                        if let Some(exit) = outcome.exit {
                            return exit.0;
                        }
                        if let Some(value) = outcome.last_value {
                            if !matches!(value, Value::None) {
                                match engine.format_value(&value) {
                                    Ok(text) => {
                                        if let Err(diagnostic) = write_stdout(&format!("{text}\n"))
                                        {
                                            return repl_output_failure(diagnostic);
                                        }
                                        engine.set_global("ans", value);
                                    }
                                    Err(diagnostic) => {
                                        if let Some(code) =
                                            print_repl_diagnostic(&diagnostic, &source, json)
                                        {
                                            return code;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(diagnostic) => {
                        if diagnostic.code == "E_BROKEN_PIPE" {
                            return 0;
                        }
                        if let Some(code) = print_repl_diagnostic(&diagnostic, &source, json) {
                            return code;
                        }
                    }
                }
                if at_eof {
                    break;
                }
            }
            Err(diagnostic) if !at_eof && repl_incomplete(&buffer, &diagnostic) => continue,
            Err(diagnostic) => {
                let source = std::mem::take(&mut buffer);
                if let Some(code) = print_repl_diagnostic(&diagnostic, &source, json) {
                    return code;
                }
                if at_eof {
                    return 2;
                }
            }
        }
    }
    0
}

fn repl_output_failure(diagnostic: Diagnostic) -> i32 {
    if diagnostic.code == "E_BROKEN_PIPE" {
        0
    } else {
        1
    }
}

fn print_repl_diagnostic(diagnostic: &Diagnostic, source: &str, json: bool) -> Option<i32> {
    if let Some(code) = diagnostic.exit_signal() {
        return Some(code);
    }
    let source = diagnostic.origin().unwrap_or(source);
    if json {
        eprintln!("{}", diagnostic.render_json(source));
    } else {
        eprintln!("{}", diagnostic.render(source));
    }
    None
}

fn repl_incomplete(source: &str, diagnostic: &Diagnostic) -> bool {
    if diagnostic.code != codes::SYNTAX {
        return false;
    }
    if diagnostic.message.contains("unterminated") {
        return true;
    }
    diagnostic.span.start >= source.trim_end_matches('\n').len()
}

fn parse_capability_list(text: &str, json: bool, option: &str) -> Result<HashSet<Capability>, i32> {
    let mut capabilities = HashSet::new();
    for name in text
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        match Capability::parse(name) {
            Some(capability) => {
                capabilities.insert(capability);
            }
            None => {
                return Err(usage_error(
                    json,
                    &format!("zyq: unknown capability `{name}` in {option}"),
                ));
            }
        }
    }
    Ok(capabilities)
}

fn program_args(tokens: &[String]) -> Vec<String> {
    let mut args = tokens.to_vec();
    if args.first().map(String::as_str) == Some("--") {
        args.remove(0);
    }
    args
}

struct CapabilityPolicy {
    granted: HashSet<Capability>,
    restricted: bool,
}

/// Effective CLI capabilities: host-granted minus manifest scope minus
/// explicit denials. A manifest never grants, and `--deny` always wins.
fn capability_policy(cli: &Cli) -> Result<CapabilityPolicy, Diagnostic> {
    let manifest_path = match &cli.manifest {
        Some(path) => Some(path.clone()),
        None => cli
            .script_path
            .as_ref()
            .map(|script| format!("{script}.manifest"))
            .filter(|path| std::path::Path::new(path).exists()),
    };
    let mut granted: HashSet<Capability> = if cli.allow_all {
        Capability::ALL.into_iter().collect()
    } else {
        cli.allow.clone()
    };
    if let Some(path) = &manifest_path {
        let text = std::fs::read_to_string(path).map_err(|error| {
            Diagnostic::runtime(
                codes::IO,
                format!("cannot read manifest `{path}`: {error}"),
                Span::default(),
            )
            .recoverable()
        })?;
        let manifest = parse_manifest(&text, path)?;
        granted = granted.intersection(&manifest).copied().collect();
    }
    for denied in &cli.deny {
        granted.remove(denied);
    }
    let restricted = !(cli.allow_all && cli.deny.is_empty() && manifest_path.is_none());
    Ok(CapabilityPolicy {
        granted,
        restricted,
    })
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
    limits: Limits,
    stdin_available: bool,
    stdin_reason: Option<String>,
}

fn run_program(options: RunOptions, max_depth: usize) -> Result<Option<String>, Diagnostic> {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_output(Box::new(StdoutOutput));
    engine.set_args(options.args);
    engine.set_max_call_depth(max_depth);
    if let Some(fuel) = options.limits.fuel {
        engine.set_fuel(fuel);
    }
    if let Some(memory) = options.limits.memory {
        engine.set_memory_limit(Some(memory));
    }
    if let Some(deadline) = options.limits.deadline {
        engine.set_deadline_after(deadline);
    }
    engine.set_host(Box::new(CliHost {
        run_timeout: options.limits.run_timeout,
    }));
    engine.grant_capabilities(options.capabilities);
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
    if let Some(exit) = outcome.exit {
        std::process::exit(exit.0);
    }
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
    if let Some(code) = diagnostic.exit_signal() {
        return code;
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

struct CliHost {
    run_timeout: Option<std::time::Duration>,
}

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

    fn append_file(&mut self, path: &str, data: &str) -> Result<(), Diagnostic> {
        // Deliberately non-atomic: open in append mode then write.
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|error| io_error("cannot append to", path, &error))?;
        file.write_all(data.as_bytes())
            .map_err(|error| io_error("cannot append to", path, &error))
    }

    fn path_exists(&mut self, path: &str) -> Result<bool, Diagnostic> {
        match std::fs::metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io_error("cannot inspect", path, &error)),
        }
    }

    fn path_is_file(&mut self, path: &str) -> Result<bool, Diagnostic> {
        match std::fs::metadata(path) {
            Ok(metadata) => Ok(metadata.is_file()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io_error("cannot inspect", path, &error)),
        }
    }

    fn path_is_dir(&mut self, path: &str) -> Result<bool, Diagnostic> {
        match std::fs::metadata(path) {
            Ok(metadata) => Ok(metadata.is_dir()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io_error("cannot inspect", path, &error)),
        }
    }

    fn run_process(&mut self, argv: &[String]) -> Result<ProcessOutput, Diagnostic> {
        let Some(program) = argv.first() else {
            return Err(io_error(
                "cannot run",
                "",
                &std::io::Error::new(std::io::ErrorKind::InvalidInput, "empty argv"),
            ));
        };
        // The run deadline is computed before spawn: spawning (fork/exec
        // and reader-thread setup) is inside the timeout budget. An
        // unrepresentable timeout fails before any child exists.
        let deadline =
            match self.run_timeout {
                Some(limit) => Some(std::time::Instant::now().checked_add(limit).ok_or_else(
                    || {
                        Diagnostic::runtime(
                            codes::RANGE,
                            "run timeout is too large for the monotonic clock",
                            Span::default(),
                        )
                    },
                )?),
                None => None,
            };
        let limit = self.run_timeout.unwrap_or_default();
        let mut child = Command::new(program)
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| io_error("cannot run", program, &error))?;
        let stdout = child.stdout.take().ok_or_else(|| {
            Diagnostic::runtime(codes::INTERNAL, "child stdout unavailable", Span::default())
        })?;
        let stderr = child.stderr.take().ok_or_else(|| {
            Diagnostic::runtime(codes::INTERNAL, "child stderr unavailable", Span::default())
        })?;
        let out_reader = std::thread::spawn(move || read_capped(stdout));
        let err_reader = std::thread::spawn(move || read_capped(stderr));
        let status = match wait_with_timeout(&mut child, deadline, limit, program) {
            Ok(status) => status,
            Err(diagnostic) => {
                // On timeout (or wait failure) return immediately: a
                // descendant may still hold the pipes open, and joining the
                // readers would block until it exits. The child has been
                // killed and reaped; the detached readers end when the last
                // pipe holder closes.
                return Err(diagnostic);
            }
        };
        let (out, out_truncated, out_error) = out_reader.join().map_err(|_| {
            Diagnostic::runtime(codes::INTERNAL, "stdout reader panicked", Span::default())
        })?;
        let (err, err_truncated, err_error) = err_reader.join().map_err(|_| {
            Diagnostic::runtime(codes::INTERNAL, "stderr reader panicked", Span::default())
        })?;
        if let Some(error) = out_error {
            return Err(io_error("cannot read stdout of", program, &error));
        }
        if let Some(error) = err_error {
            return Err(io_error("cannot read stderr of", program, &error));
        }
        use std::os::unix::process::ExitStatusExt;
        Ok(ProcessOutput {
            code: status.code().map(i64::from),
            signal: status.signal().map(i64::from),
            out: String::from_utf8_lossy(&out).into_owned(),
            err: String::from_utf8_lossy(&err).into_owned(),
            truncated: out_truncated || err_truncated,
        })
    }
}

fn timeout_diagnostic(limit: std::time::Duration) -> Diagnostic {
    Diagnostic::runtime(
        codes::TIMEOUT,
        format!("process timed out after {} ms", limit.as_millis()),
        Span::default(),
    )
    .recoverable()
}

/// Waits for the direct child until `deadline` (computed by the caller
/// before spawn, so spawn time counts), killing and reaping it on
/// expiry. The deadline is checked before a finished status is
/// accepted: if it expires during spawn or reader setup, an already
/// finished child still times out. Only the direct child is signalled:
/// descendants that keep the pipes open are a documented limit. With
/// no deadline it simply waits; `limit` is only used for the timeout
/// message.
fn wait_with_timeout(
    child: &mut std::process::Child,
    deadline: Option<std::time::Instant>,
    limit: std::time::Duration,
    program: &str,
) -> Result<std::process::ExitStatus, Diagnostic> {
    let Some(deadline) = deadline else {
        return child
            .wait()
            .map_err(|error| io_error("cannot wait for", program, &error));
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if std::time::Instant::now() >= deadline {
                    return Err(timeout_diagnostic(limit));
                }
                return Ok(status);
            }
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(timeout_diagnostic(limit));
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(error) => return Err(io_error("cannot wait for", program, &error)),
        }
    }
}

/// Captures up to 1 MiB of one channel and keeps draining to EOF.
fn read_capped(mut reader: impl Read) -> (Vec<u8>, bool, Option<std::io::Error>) {
    const LIMIT: usize = 1 << 20;
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let room = LIMIT.saturating_sub(kept.len());
                if room == 0 {
                    truncated = true;
                } else if n <= room {
                    kept.extend_from_slice(&chunk[..n]);
                } else {
                    kept.extend_from_slice(&chunk[..room]);
                    truncated = true;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return (kept, truncated, Some(error)),
        }
    }
    (kept, truncated, None)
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
            read_line_limited(&mut lock, &mut buffer)
        };
        match read {
            Ok(false) => Ok(None),
            Ok(true) => {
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
            Some(reader) => read_line_limited(reader, &mut buffer),
            None => Ok(false),
        };
        match read {
            Ok(false) => {
                self.reader = None;
                Ok(None)
            }
            Ok(true) => {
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

/// Maximum bytes in one stream line (bounded memory for line streams).
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

/// Reads one line without letting it exceed [`MAX_LINE_BYTES`]. The buffer is
/// grown incrementally so the bound holds before the allocation.
fn read_line_limited(reader: &mut impl BufRead, buffer: &mut Vec<u8>) -> std::io::Result<bool> {
    buffer.clear();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(!buffer.is_empty());
        }
        if let Some(position) = available.iter().position(|byte| *byte == b'\n') {
            let take = position + 1;
            if buffer.len() + take > MAX_LINE_BYTES {
                return Err(line_too_long());
            }
            buffer.extend_from_slice(&available[..take]);
            reader.consume(take);
            return Ok(true);
        }
        let take = available.len();
        if buffer.len() + take > MAX_LINE_BYTES {
            return Err(line_too_long());
        }
        buffer.extend_from_slice(available);
        reader.consume(take);
    }
}

fn line_too_long() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        format!("line exceeds the maximum length ({MAX_LINE_BYTES} bytes)"),
    )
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
