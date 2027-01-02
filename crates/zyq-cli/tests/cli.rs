//! End-to-end CLI tests: the lot 1 matrix plus robustness checks.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn zyq(args: &[&str]) -> Output {
    // Existing tests keep their original capability context explicitly.
    let mut full = vec!["--allow-all"];
    full.extend_from_slice(args);
    Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(&full)
        .output()
        .expect("run zyq")
}

fn assert_case(
    id: &str,
    program: &str,
    stdout: Option<&str>,
    stderr_code: Option<&str>,
    code: i32,
) {
    let output = zyq(&["-e", program]);
    let out = String::from_utf8_lossy(&output.stdout);
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(code),
        "{id}: exit code (stderr: {err})"
    );
    match stdout {
        Some(expected) => assert_eq!(out, format!("{expected}\n"), "{id}: stdout"),
        None => assert!(out.is_empty(), "{id}: expected no stdout, got {out:?}"),
    }
    if let Some(expected) = stderr_code {
        assert!(
            err.contains(expected),
            "{id}: stderr {err:?} misses {expected}"
        );
    }
}

#[test]
fn lot1_matrix() {
    // Valid programs from docs/test-matrix.md (lot 1).
    let valid = [
        ("V01", ">2+3*4", "14"),
        ("V02", ">+/(2..100..2)^2", "171700"),
        ("V03", "a=[3,1,4,1,5]; >+/(a|?(_%2==0)|(_^2))", "16"),
        ("V04", ">[1,2,3]==[1,2,4]", "false"),
        ("V05", ">eq([1,2,3],[1,2,4])", "[true, true, false]"),
        ("V06", "a=[1,5,2,8]; >a[a>3]", "[5, 8]"),
        (
            "V07",
            "counter()={ n=0; ()->{ n=n+1; n } }; c=counter(); >c(),c(),c()",
            "1 2 3",
        ),
        (
            "V08",
            ">len(1..1000000000), (1..1000000000)[500]",
            "1000000000 501",
        ),
        ("V10", ">fold((_1-_2),[10,1,2])", "7"),
        ("V11", ">-2^2, 2^-2, 2^3^2, 0^0", "-4 0.25 512 1"),
        (
            "V13",
            "x=-9223372036854775808; >x/-1, x%-1",
            "9223372036854775808.0 0",
        ),
        (
            "V16",
            "fib(n)=if n<2 {n} else {fib(n-1)+fib(n-2)}; >fib(15)",
            "610",
        ),
        ("V17", ">sort(unique([5,2,5,1]))", "[1, 2, 5]"),
        ("V18", "a=[10,20]; b=1; >a|(_*10)+b", "[101, 201]"),
        ("V19", ">1..5|(_*_)", "[1, 4, 9, 16, 25]"),
        (
            "V20",
            "fs=[]; i:1..3 append(fs,()->i); >fs[0](),fs[1](),fs[2]()",
            "1 2 3",
        ),
        ("V-I13a", "a=[1,2]; s=0; i:a { s=s+i; a=[9] }; >s", "3"),
        ("P01", "2+3*4", "14"),
        ("P02", "2^32", "4294967296"),
        ("P03", "+/(2..100..2)^2", "171700"),
        ("P04", "1..5|(_*_)", "[1, 4, 9, 16, 25]"),
        ("S11", "a=[2,4,6]; >a|(_*2)*2+1", "[9, 17, 25]"),
    ];
    for (id, program, expected) in valid {
        assert_case(id, program, Some(expected), None, 0);
    }

    // Invalid programs: exit code and error code from the matrix.
    let invalid = [
        ("I01", "if 1 { >\"oui\" }", "E_TYPE", 1),
        ("I02", ">9223372036854775807+1", "E_OVERFLOW", 1),
        ("I03", "a=[1]; >a|_*2", "E_PLACEHOLDER", 2),
        ("I04", ">(_+_1)", "E_PLACEHOLDER", 2),
        ("I05", ">1..10..0", "E_RANGE", 1),
        ("I06", ">[1,2]+[1,2,3]", "E_LENGTH", 1),
        ("I08", "x=-9223372036854775808; >x//-1", "E_OVERFLOW", 1),
        ("I09", ">9223372036854775808", "E_LITERAL", 2),
        ("I10", ">1/0", "E_DIVZERO", 1),
        ("I11", "const x=1; x=2", "E_CONST", 1),
        ("I12", ">inconnu", "E_UNDEFINED", 1),
        ("I13b", "a=[1,2]; i:a { append(a,3) }", "E_MUTATION", 1),
        ("I15", "x=1 y=2", "E_SYNTAX", 2),
        ("I16", ">1 2", "E_SYNTAX", 2),
    ];
    for (id, program, code, exit) in invalid {
        assert_case(id, program, None, Some(code), exit);
    }
}

#[test]
fn diagnostics_report_one_based_positions() {
    let cases = [
        ("x=1 y=2", "1:5"),
        (">1 2", "1:4"),
        (">9223372036854775808", "1:2"),
        (">inconnu", "1:2"),
        ("if 1 { >\"oui\" }", "1:4"),
        (">1..10..0", "1:9"),
        (">1/0", "1:3"),
        (">[1,2]+[1,2,3]", "1:7"),
        (">9223372036854775807+1", "1:21"),
    ];
    for (program, position) in cases {
        let output = zyq(&["-e", program]);
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(
            err.contains(position),
            "`{program}`: stderr {err:?} misses position {position}"
        );
        assert!(
            err.contains("-->"),
            "`{program}`: diagnostic has no position line"
        );
    }
}

#[test]
fn explicit_emit_is_never_doubled_by_e() {
    let output = zyq(&["-e", ">1+2"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
    let output = zyq(&["-e", "1+2"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
    let output = zyq(&["-e", ">1; 2+3"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n5\n");
}

#[test]
fn file_mode_has_no_implicit_print() {
    let dir = std::env::temp_dir().join(format!("zyq-cli-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let silent = dir.join("silent.zyq");
    std::fs::write(&silent, "x=1+2\nx*2\n").unwrap();
    let output = zyq(&[silent.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty(), "file mode must not print values");

    let loud = dir.join("loud.zyq");
    std::fs::write(&loud, ">1+2\n").unwrap();
    let output = zyq(&[loud.to_str().unwrap()]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn demonstration_program_runs_end_to_end() {
    let demo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo.zyq");
    let output = zyq(&[demo.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected = "\
[2, 4, 6, 8, 10, 12]
[2, 4, 6]
[4, 16, 36]
[5, 9, 13, 17, 21, 25]
385
1 2 3
[false, false, false, true, true, true]
[4, 5, 6]
";
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
}

#[test]
fn stdin_program_mode_has_no_implicit_print() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(b">1+2\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
}

#[test]
fn malformed_input_never_panics() {
    let malformed = [
        "(",
        "[",
        "{",
        "1+",
        "|",
        "a|",
        "if",
        "if 1 {",
        "x=",
        "1..",
        "1..2..",
        "->",
        "_",
        "f(",
        "\"unterminated",
        "1 2 3",
        "const",
        "..",
        "a[b",
        "()",
        "a|(_0)",
        "x=1 y=2",
        "1..10..0",
    ];
    for source in malformed {
        let output = zyq(&["-e", source]);
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(!err.contains("panicked"), "`{source}` panicked: {err}");
    }
}

#[test]
fn deeply_nested_input_is_rejected_without_crashing() {
    let source = format!("{}1{}", "(".repeat(2000), ")".repeat(2000));
    let output = zyq(&["-e", &source]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
}

#[test]
fn usage_errors() {
    let output = zyq(&[]);
    assert_eq!(output.status.code(), Some(2));
    let output = zyq(&["--help"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("usage:"));
    let output = zyq(&["--nope"]);
    assert_eq!(output.status.code(), Some(2));
    let output = zyq(&["-e"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn multiline_programs_and_insignificant_newlines() {
    let program = "\
a=[
  1,
  2,
]
x = (1 +
     2)
>a, x
";
    assert_case("multiline", program, Some("[1, 2] 3"), None, 0);
}

#[test]
fn none_is_not_printed_by_e() {
    let output = zyq(&["-e", "none"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    let output = zyq(&["-e", ">1; none"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n");
    let output = zyq(&["-e", ""]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
}

#[test]
fn emitted_output_survives_a_later_error() {
    let output = zyq(&["-e", ">1; inconnu"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_UNDEFINED"));
}

#[test]
fn bug01_integer_power_at_limits() {
    assert_case(
        "BUG01-a",
        ">1^4294967296, 0^4294967296, (-1)^4294967297",
        Some("1 0 -1"),
        None,
        0,
    );
    assert_case(
        "BUG01-b",
        ">1^9223372036854775807, 0^9223372036854775807, (-1)^9223372036854775807",
        Some("1 0 -1"),
        None,
        0,
    );
    assert_case("BUG01-c", ">2^4294967296", None, Some("E_OVERFLOW"), 1);
}

#[test]
fn bug02_non_finite_float_literals_are_rejected() {
    assert_case("BUG02-a", "1e999", None, Some("E_LITERAL"), 2);
    assert_case("BUG02-b", ">1e999", None, Some("E_LITERAL"), 2);
    let output = zyq(&["-e", ">1e999"]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("1:2"),
        "literal position must be reported"
    );
}

#[test]
fn bug03_negative_indexing() {
    assert_case(
        "BUG03-a",
        ">[1,2,3][-1], [1,2,3][-2], [1,2,3][-3]",
        Some("3 2 1"),
        None,
        0,
    );
    assert_case(
        "BUG03-b",
        ">(1..10)[-1], (10..2..-2)[-1]",
        Some("10 2"),
        None,
        0,
    );
    assert_case("BUG03-c", ">[1,2,3][-4]", None, Some("E_INDEX"), 1);
}

#[test]
fn unicode_diagnostics_count_code_points() {
    let output = zyq(&["-e", "x=\"éé\"; >y"]);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(
        err.contains("1:10"),
        "expected code-point column 10, got {err}"
    );
}

fn zyq_with_stack_limit(stack_kb: u32, program: &str) -> Output {
    Command::new("sh")
        .args([
            "-c",
            &format!("ulimit -s {stack_kb}; exec \"$1\" -e \"$2\""),
            "sh",
            env!("CARGO_BIN_EXE_zyq"),
            program,
        ])
        .output()
        .expect("run zyq under ulimit")
}

#[test]
fn reduced_process_stack_keeps_the_depth_guard_reliable() {
    let output = zyq_with_stack_limit(1024, "f(n)=if n==0 {0} else {f(n-1)}; >f(200)");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");

    let output = zyq_with_stack_limit(1024, "f(n)=if n==0 {0} else {f(n-1)}; >f(1000)");
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(err.contains("E_DEPTH"), "stderr: {err}");
    assert!(!err.contains("overflowed"), "stack overflow leaked: {err}");
}

#[test]
fn deeply_nested_expression_with_a_reduced_stack_is_structured() {
    let source = format!("{}1{}", "(".repeat(500), ")".repeat(500));
    let output = zyq_with_stack_limit(1024, &source);
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(err.contains("E_SYNTAX"), "stderr: {err}");
    assert!(!err.contains("overflowed"), "stack overflow leaked: {err}");
}

#[test]
fn program_arguments_reach_args() {
    let output = zyq(&["-e", ">args()", "a", "b"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "[\"a\", \"b\"]\n");
}

#[test]
fn bug04_negative_exponent_parity() {
    assert_case("BUG04-a", ">(-1)^-9007199254740993", Some("-1.0"), None, 0);
    assert_case(
        "BUG04-b",
        ">(-1)^-9223372036854775807",
        Some("-1.0"),
        None,
        0,
    );
    assert_case("BUG04-c", ">(-2)^-9007199254740993", Some("-0.0"), None, 0);
    assert_case(
        "BUG04-d",
        ">(-2.0)^-9007199254740993",
        Some("-0.0"),
        None,
        0,
    );
    assert_case(
        "BUG04-e",
        ">(-1)^-9223372036854775808",
        Some("1.0"),
        None,
        0,
    );
}

// ---------------------------------------------------------------------------
// Lot 2: streams, files, capabilities, JSON diagnostics
// ---------------------------------------------------------------------------

fn run_with_stdin(args: &[&str], input: &str) -> Output {
    let mut full = vec!["--allow-all"];
    full.extend_from_slice(args);
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(&full)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn zyq");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("wait zyq")
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("zyq-lot2-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn lot2_matrix_v14_and_v15() {
    let output = run_with_stdin(
        &["-e", r#">count(stdin|?contains(_,"ERROR"))"#],
        "ERROR a\nok\nERROR b\n",
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");

    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "-e",
            r#"port=num(env("PORT")) ?? 8080; >port"#,
        ])
        .env_remove("PORT")
        .output()
        .expect("run zyq");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "8080\n");
}

#[test]
fn stdin_stream_semantics() {
    let output = run_with_stdin(&["-e", ">first(stdin), first(stdin)"], "a\nb\n");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "a b\n");

    let output = run_with_stdin(&["-e", ">count(take(0,stdin)), first(stdin)"], "a\nb\n");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0 a\n");

    let output = run_with_stdin(&["-e", "s=stdin; >list(s), list(s)"], "a\nb\n");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "[\"a\", \"b\"] []\n"
    );

    let output = run_with_stdin(
        &["-e", r#">any(stdin,(_=="b")), first(stdin)"#],
        "a\nb\nc\n",
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "true c\n");
}

#[test]
fn infinite_stream_with_early_exit_terminates() {
    let output = Command::new("sh")
        .args([
            "-c",
            "yes ERROR | timeout 10 \"$1\" --allow-all -e '>count(take(100,stdin))'",
            "sh",
            env!("CARGO_BIN_EXE_zyq"),
        ])
        .output()
        .expect("run pipeline");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "100\n");
}

#[test]
fn stdin_program_makes_the_stream_unavailable() {
    let output = run_with_stdin(&["-"], ">stdin\n");
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("E_CAPABILITY"), "{err}");
    assert!(err.contains("read from stdin"), "{err}");
}

#[test]
fn executable_shebang_script() {
    let dir = TempDir::new("shebang");
    let script = dir.join("hello.zyq");
    std::fs::write(&script, format!("#!{}\n>1+2\n", env!("CARGO_BIN_EXE_zyq"))).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(&script).output().expect("run script");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
}

#[test]
fn line_stream_edge_cases() {
    let dir = TempDir::new("lines");
    let path = dir.join("crlf.txt");
    std::fs::write(&path, "a\r\n\r\nb").unwrap();
    let program = format!(r#">list(lines("{}"))"#, path.display());
    let output = zyq(&["-e", &program]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "[\"a\", \"\", \"b\"]\n"
    );

    let invalid = dir.join("invalid.bin");
    std::fs::write(&invalid, [0xffu8, b'\n']).unwrap();
    let program = format!(r#">first(lines("{}"))"#, invalid.display());
    let output = zyq(&["-e", &program]);
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("E_IO"), "{err}");
    assert!(err.contains("invalid UTF-8"), "{err}");

    let long = dir.join("long.txt");
    std::fs::write(&long, format!("{}\n", "x".repeat(1_000_000))).unwrap();
    let program = format!(r#">len(first(lines("{}")))"#, long.display());
    let output = zyq(&["-e", &program]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1000000\n");
}

#[test]
fn partial_stdin_reads_are_joined_into_one_line() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow-all", "-e", ">first(stdin)"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"a").unwrap();
    stdin.flush().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    stdin.write_all(b"b\n").unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ab\n");
}

#[test]
fn file_descriptors_do_not_leak_across_streams() {
    let dir = TempDir::new("fds");
    let path = dir.join("data.txt");
    std::fs::write(&path, "line\n").unwrap();
    let program = format!(
        r#"p="{}"; i:1..2000 {{ first(lines(p)) }}; >len(list_dir("/proc/self/fd"))"#,
        path.display()
    );
    let output = zyq(&["-e", &program]);
    assert_eq!(output.status.code(), Some(0));
    let count: i64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .expect("fd count");
    assert!(count < 20, "file descriptors leaked: {count}");
}

#[test]
fn multi_million_line_stream_under_a_memory_limit() {
    let output = Command::new("sh")
        .args([
            "-c",
            r#"yes ERROR | head -n 3000000 | (ulimit -v 196608; exec "$1" --allow-all -e '>count(stdin|?contains(_,"ERROR"))')"#,
            "sh",
            env!("CARGO_BIN_EXE_zyq"),
        ])
        .output()
        .expect("run memory-limited pipeline");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3000000\n");
}

#[test]
fn sigint_exits_130() {
    let output = Command::new("timeout")
        .args([
            "--preserve-status",
            "-s",
            "INT",
            "1",
            env!("CARGO_BIN_EXE_zyq"),
            "-e",
            "while true {}",
        ])
        .output()
        .expect("run timeout");
    assert_eq!(output.status.code(), Some(130));
}

#[test]
fn broken_stdout_is_a_clean_silent_exit() {
    let output = Command::new("bash")
        .args([
            "-c",
            "\"$1\" -e 'i:1..1000000 >i' | head -1 >/dev/null; echo ${PIPESTATUS[0]}",
            "bash",
            env!("CARGO_BIN_EXE_zyq"),
        ])
        .output()
        .expect("run pipeline");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");
    assert!(output.stderr.is_empty(), "broken pipe must stay silent");
}

#[test]
fn json_diagnostics_are_valid_and_do_not_pollute_stdout() {
    let programs = [
        ">1 2",
        "if 1 { >\"x\" }",
        ">inconnu",
        "a|_*2",
        "1e999",
        "x=1 y=2",
    ];
    for program in programs {
        let output = zyq(&["--json", "-e", program]);
        assert!(
            output.stdout.is_empty(),
            "{program}: stdout must stay clean"
        );
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(json_valid(err.trim()), "{program}: invalid JSON: {err}");
        assert!(err.contains("\"code\""), "{program}: {err}");
    }
}

#[test]
fn manifest_restricts_capabilities() {
    let dir = TempDir::new("manifest");
    let data = dir.join("data.txt");
    std::fs::write(&data, "content").unwrap();
    let manifest = dir.join("caps.txt");
    std::fs::write(&manifest, "fs.read\n").unwrap();

    let program = format!(r#">read("{}")"#, data.display());
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--manifest",
            manifest.to_str().unwrap(),
            "-e",
            &program,
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "content\n");

    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--manifest",
            manifest.to_str().unwrap(),
            "-e",
            r#"env("HOME") ?? "denied""#,
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
}

#[test]
fn paths_symlinks_and_traversal() {
    let dir = TempDir::new("paths");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let file = sub.join("file.txt");
    std::fs::write(&file, "nested").unwrap();
    std::os::unix::fs::symlink(&file, dir.join("link.txt")).unwrap();

    let relative = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "-e",
            r#">read("sub/file.txt"), read("link.txt")"#,
        ])
        .current_dir(&dir.path)
        .output()
        .unwrap();
    assert_eq!(
        relative.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&relative.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&relative.stdout), "nested nested\n");

    let program = format!(
        r#">read("{}"), list_dir("{}")"#,
        file.display(),
        sub.display()
    );
    let absolute = zyq(&["-e", &program]);
    assert_eq!(absolute.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&absolute.stdout),
        "nested [\"file.txt\"]\n"
    );
}

#[test]
fn write_errors_are_operational_and_recoverable() {
    let output = zyq(&[
        "-e",
        r#">write("/no/such/directory/file.txt","x") ?? "recovered", last_error()["code"]"#,
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "recovered E_IO\n");
}

#[test]
fn deferred_lines_errors_are_distinguishable() {
    let first = zyq(&["-e", r#"s=lines("/absent.txt") ?? []; >type(s)"#]);
    assert_eq!(String::from_utf8_lossy(&first.stdout), "stream\n");

    let second = zyq(&["-e", r#"n=count(lines("/absent.txt")) ?? 0; >n"#]);
    assert_eq!(String::from_utf8_lossy(&second.stdout), "0\n");
}

/// Minimal JSON syntax validator (objects, arrays, strings, numbers,
/// literals), used to check every JSON diagnostic automatically.
fn json_valid(text: &str) -> bool {
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    if !parser.value() {
        return false;
    }
    parser.skip_ws();
    parser.pos == parser.bytes.len()
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl JsonParser<'_> {
    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> bool {
        match self.bytes.get(self.pos) {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string(),
            Some(b't') => self.literal("true"),
            Some(b'f') => self.literal("false"),
            Some(b'n') => self.literal("null"),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => false,
        }
    }

    fn literal(&mut self, text: &str) -> bool {
        if self.bytes[self.pos..].starts_with(text.as_bytes()) {
            self.pos += text.len();
            true
        } else {
            false
        }
    }

    fn object(&mut self) -> bool {
        if !self.eat(b'{') {
            return false;
        }
        self.skip_ws();
        if self.eat(b'}') {
            return true;
        }
        loop {
            self.skip_ws();
            if !self.string() {
                return false;
            }
            self.skip_ws();
            if !self.eat(b':') {
                return false;
            }
            self.skip_ws();
            if !self.value() {
                return false;
            }
            self.skip_ws();
            if self.eat(b'}') {
                return true;
            }
            if !self.eat(b',') {
                return false;
            }
        }
    }

    fn array(&mut self) -> bool {
        if !self.eat(b'[') {
            return false;
        }
        self.skip_ws();
        if self.eat(b']') {
            return true;
        }
        loop {
            self.skip_ws();
            if !self.value() {
                return false;
            }
            self.skip_ws();
            if self.eat(b']') {
                return true;
            }
            if !self.eat(b',') {
                return false;
            }
        }
    }

    fn string(&mut self) -> bool {
        if !self.eat(b'"') {
            return false;
        }
        while let Some(&byte) = self.bytes.get(self.pos) {
            match byte {
                b'"' => {
                    self.pos += 1;
                    return true;
                }
                b'\\' => {
                    self.pos += 1;
                    match self.bytes.get(self.pos) {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => {
                            self.pos += 1
                        }
                        Some(b'u') => {
                            self.pos += 1;
                            for _ in 0..4 {
                                if !matches!(
                                    self.bytes.get(self.pos),
                                    Some(b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F')
                                ) {
                                    return false;
                                }
                                self.pos += 1;
                            }
                        }
                        _ => return false,
                    }
                }
                0x00..=0x1f => return false,
                _ => self.pos += 1,
            }
        }
        false
    }

    fn number(&mut self) -> bool {
        self.eat(b'-');
        if self.eat(b'0') {
            // no leading digits after zero
        } else if matches!(self.bytes.get(self.pos), Some(b'1'..=b'9')) {
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        } else {
            return false;
        }
        if self.eat(b'.') {
            if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return false;
            }
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return false;
            }
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        true
    }
}

#[test]
fn script_manifest_is_discovered_automatically() {
    let dir = TempDir::new("automanifest");
    let data = dir.join("data.txt");
    std::fs::write(&data, "x").unwrap();
    let script = dir.join("script.zyq");
    std::fs::write(
        &script,
        format!(r#">read("{}"); >env("HOME")"#, data.display()),
    )
    .unwrap();
    std::fs::write(format!("{}.manifest", script.display()), "fs.read\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow-all"])
        .arg(&script)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "x\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
}

#[test]
fn json_diagnostic_columns_count_unicode_code_points() {
    let output = zyq(&["--json", "-e", "x=\"é\"; >y"]);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("\"column\":9"), "{err}");
}

fn run_with_stdin_bytes(args: &[&str], input: &[u8]) -> Output {
    let mut full = vec!["--allow-all"];
    full.extend_from_slice(args);
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(&full)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn zyq");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(input)
        .expect("write stdin");
    child.wait_with_output().expect("wait zyq")
}

#[test]
fn bug05_derived_stream_error_closes_the_stream() {
    let output = run_with_stdin(&["-e", "s=stdin|num; >first(s) ?? 0; >first(s)"], "x\n42\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("E_STREAM_CLOSED"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn bug05_derived_aliases_close_but_the_source_can_stay_open() {
    // Aliases of the derived stream share its closed state.
    let output = run_with_stdin(
        &["-e", "s=stdin|num; t=s; >first(s) ?? 0; >first(t)"],
        "x\n42\n",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_STREAM_CLOSED"));

    // A separately referenced source keeps working.
    let output = run_with_stdin(
        &["-e", "base=stdin; s=base|num; >first(s) ?? 0; >first(base)"],
        "x\n42\n",
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n42\n");
}

#[test]
fn bug05_take_and_drop_chains_close_on_error() {
    for program in [
        "s=take(5,stdin|num); >first(s) ?? 0; >first(s)",
        "s=drop(0,stdin|num); >first(s) ?? 0; >first(s)",
        "s=stdin|num|(_*2); >first(s) ?? 0; >first(s)",
    ] {
        let output = run_with_stdin(&["-e", program], "x\n42\n");
        assert_eq!(output.status.code(), Some(1), "{program}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n", "{program}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("E_STREAM_CLOSED"),
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn bug05_descriptors_close_for_thousands_of_errored_derived_streams() {
    let dir = TempDir::new("derived-fds");
    let path = dir.join("data.txt");
    std::fs::write(&path, "x\n42\n").unwrap();
    let program = format!(
        r#"p="{}"; i:1..2000 {{ s=lines(p)|num; first(s) ?? 0 }}; >len(list_dir("/proc/self/fd"))"#,
        path.display()
    );
    let output = zyq(&["-e", &program]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let count: i64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .expect("fd count");
    assert!(count < 20, "file descriptors leaked: {count}");
}

#[test]
fn bug06_deferred_errors_are_localized_in_json() {
    let output = run_with_stdin_bytes(&["--json", "-e", "x=1; >count(stdin)"], b"ok\n\xff");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("\"start\":6"), "{err}");
    assert!(err.contains("\"end\":18"), "{err}");
    assert!(err.contains("\"line\":1"), "{err}");
    assert!(err.contains("\"column\":7"), "{err}");

    let output = run_with_stdin(
        &["--json", "-e", "s=stdin|num; >first(s) ?? 0; >first(s)"],
        "x\n42\n",
    );
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("E_STREAM_CLOSED"), "{err}");
    assert!(err.contains("\"start\":2"), "{err}");
    assert!(err.contains("\"column\":3"), "{err}");
}

#[test]
fn bug07_usage_errors_respect_json() {
    for args in [
        vec!["--json", "-e"],
        vec!["--json", "--bad"],
        vec!["--json"],
        vec!["--json", "--manifest"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
            .args(&args)
            .output()
            .expect("run zyq");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?} polluted stdout");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(json_valid(err.trim()), "{args:?}: {err}");
        assert!(err.contains("E_USAGE"), "{args:?}: {err}");
    }
}

#[test]
fn bug06_residual_loop_and_reduction_spans() {
    let output = run_with_stdin_bytes(&["--json", "-e", "x=1; i:stdin { >i }"], b"ok\n\xff");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ok\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("\"start\":7"), "{err}");
    assert!(err.contains("\"end\":12"), "{err}");
    assert!(err.contains("\"column\":8"), "{err}");

    let output = run_with_stdin_bytes(&["--json", "-e", "x=1; >+/(stdin|num)"], b"1\n\xff");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("\"start\":9"), "{err}");
    assert!(err.contains("\"end\":18"), "{err}");
    assert!(err.contains("\"column\":10"), "{err}");
}

// ---------------------------------------------------------------------------
// Lot 3: dicts, expand/check, REPL, run/exit
// ---------------------------------------------------------------------------

#[test]
fn lot3_matrix_v09_and_i07() {
    assert_case("V09", r#"d={"a":1}; >get(d,"z",10)"#, Some("10"), None, 0);
    assert_case("I07", r#"d={"a":1}; >d["z"]"#, None, Some("E_KEY"), 1);
}

#[test]
fn run_executes_without_a_shell() {
    let output = zyq(&[
        "-e",
        r#"r=run(["printf","%s","a b; $(echo nope)"]); >r["out"], r["code"]"#,
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "a b; $(echo nope) 0\n"
    );
}

#[test]
fn run_reports_codes_signals_and_truncation() {
    let output = zyq(&["-e", r#"r=run(["sh","-c","exit 3"]); >r["code"]"#]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");

    let output = zyq(&[
        "-e",
        r#"r=run(["sh","-c","kill -TERM $$"]); >r["code"], r["signal"]"#,
    ]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "none 15\n");

    let output = zyq(&[
        "-e",
        r#"r=run(["sh","-c","head -c 3000000 /dev/zero | tr \"\\0\" a"]); >len(r["out"]), r["truncated"]"#,
    ]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1048576 true\n");

    let output = zyq(&[
        "-e",
        r#">run(["definitely-not-a-program-zyq"]) ?? "spawn-failed""#,
    ]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "spawn-failed\n");

    // stdin of the child is null: `cat` sees EOF immediately.
    let output = zyq(&["-e", r#"r=run(["cat"]); >len(r["out"])"#]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");
}

#[test]
fn run_drains_both_channels_without_deadlock() {
    let program = r#"r=run(["sh","-c","for i in 1 2 3 4 5 6 7 8 9 10; do head -c 300000 /dev/zero | tr \"\\0\" o; head -c 300000 /dev/zero | tr \"\\0\" e >&2; done"]); >r["code"], len(r["out"]), len(r["err"]), r["truncated"]"#;
    let output = Command::new("timeout")
        .args([
            "20",
            env!("CARGO_BIN_EXE_zyq"),
            "--allow-all",
            "-e",
            program,
        ])
        .output()
        .expect("run timeout");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "0 1048576 1048576 true\n"
    );
}

#[test]
fn run_capability_is_never_recovered() {
    let dir = TempDir::new("run-cap");
    let manifest = dir.join("caps.txt");
    std::fs::write(&manifest, "fs.read\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--manifest",
            manifest.to_str().unwrap(),
            "-e",
            r#">run(["true"]) ?? "fallback""#,
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
}

#[test]
fn exit_sets_the_cli_exit_code() {
    let output = zyq(&["-e", ">1; exit(3); >2"]);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n");
    let output = zyq(&["-e", "exit(300)"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_RANGE"));
}

#[test]
fn expand_is_stable_and_shows_laziness() {
    let output = zyq(&["expand", "-e", ">1..1000000000|(_*2)"]);
    assert_eq!(output.status.code(), Some(0));
    let expected = "\
# 1
form: (emit (pipe-map (range 1 1000000000) (lambda (_) (mul _ 2))))
plan:
  - [static] pipe map over range: lazy seq, O(1) extra memory, elements pulled on demand
  - [static] range: lazy, O(1) length/index, O(1) memory while iterating
  - [static] lambda/function stage: O(1) creation, body runs per element
";
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);

    let output = zyq(&["expand", "-e", "f(x)"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("value-dependent"), "{stdout}");
    assert!(stdout.contains("unknown"), "{stdout}");
}

#[test]
fn expand_never_executes_the_program() {
    let dir = TempDir::new("expand");
    let marker = dir.join("must-not-exist.txt");
    let program = format!(
        r#"write("{}","x"); side()={{ write("{}","y") }}; side()"#,
        marker.display(),
        marker.display()
    );
    let output = zyq(&["expand", "-e", &program]);
    assert_eq!(output.status.code(), Some(0));
    assert!(!marker.exists(), "expand executed the program");
}

#[test]
fn check_reports_static_errors_without_executing() {
    let valid = zyq(&["check", "-e", "x=1; f(n)=n+x; >f(2)"]);
    assert_eq!(
        valid.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );

    for (program, code) in [
        (">inconnu", "E_UNDEFINED"),
        ("const x=1; x=2", "E_CONST"),
        ("return 1", "E_RETURN"),
        ("break", "E_BREAK"),
    ] {
        let output = zyq(&["check", "-e", program]);
        assert_eq!(output.status.code(), Some(2), "{program}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{program}"
        );
    }

    let dir = TempDir::new("check");
    let marker = dir.join("must-not-exist.txt");
    let program = format!(
        r#"write("{}","x"); side()={{ write("{}","y") }}; side()"#,
        marker.display(),
        marker.display()
    );
    let output = zyq(&["check", "-e", &program]);
    assert_eq!(output.status.code(), Some(0));
    assert!(!marker.exists(), "check executed the program");
}

#[test]
fn check_uses_declared_capabilities_and_json() {
    let dir = TempDir::new("check-cap");
    let manifest = dir.join("caps.txt");
    std::fs::write(&manifest, "fs.read\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--manifest",
            manifest.to_str().unwrap(),
            "check",
            "-e",
            r#"env("HOME")"#,
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));

    let output = zyq(&["--json", "check", "-e", ">inconnu"]);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("E_UNDEFINED"), "{err}");
}

#[test]
fn repl_is_scriptable_and_keeps_state() {
    let input = "x=1\nx+1\nans\nf(n)={\n n+1\n}\nf(2)\n@bad\nx\n";
    let output = run_with_stdin(&["--repl"], input);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n2\n3\n1\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_SYNTAX"));
}

#[test]
fn repl_ans_rules() {
    let input = "1+1\nx=5\nans\n>9\nans\n@bad\nans\n2+2\nans\n";
    let output = run_with_stdin(&["--repl"], input);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "2\n2\n9\n2\n2\n4\n4\n"
    );
}

#[test]
fn repl_keeps_variables_and_functions_after_errors() {
    let input = "x=1\nx=2; inconnu\nx\nf()=7\n@bad\nf()\n";
    let output = run_with_stdin(&["--repl"], input);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n7\n");
}

#[test]
fn repl_has_no_prompt_in_a_pipeline() {
    let output = run_with_stdin(&["--repl"], "1+1\n");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("zyq>"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("zyq>"));
}

#[test]
fn exit_inside_the_repl_terminates_the_process() {
    let output = run_with_stdin(&["--repl"], "exit(4)\n");
    assert_eq!(output.status.code(), Some(4));
}

// ---------------------------------------------------------------------------
// Lot 3-bis: BUG-08..BUG-12 and REPL robustness
// ---------------------------------------------------------------------------

#[test]
fn bug08_repl_honors_granted_capabilities() {
    let dir = TempDir::new("bug08");
    let empty = dir.join("empty.manifest");
    std::fs::write(&empty, "").unwrap();
    let input = ">read(\"/etc/hostname\") ?? \"leak\"\n>run([\"true\"]) ?? \"leak\"\n>env(\"HOME\") ?? \"leak\"\n>args() ?? \"leak\"\n";
    let output = run_with_stdin(&["--manifest", empty.to_str().unwrap(), "--repl"], input);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty(), "recovered a denied capability");
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(err.matches("E_CAPABILITY").count(), 4, "{err}");

    let read_only = dir.join("read.manifest");
    std::fs::write(&read_only, "fs.read\n").unwrap();
    let data = dir.join("data.txt");
    std::fs::write(&data, "hermetic content").unwrap();
    let program = format!(">read(\"{}\")\n", data.display());
    let output = run_with_stdin(
        &["--manifest", read_only.to_str().unwrap(), "--repl"],
        &program,
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "hermetic content\n"
    );
}

#[test]
fn bug09_check_and_execution_agree() {
    let check = zyq(&["check", "-e", "f()=x\nx=1\n>f()"]);
    assert_eq!(
        check.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    let run = zyq(&["-e", "f()=x\nx=1\n>f()"]);
    assert_eq!(String::from_utf8_lossy(&run.stdout), "1\n");

    let check = zyq(&["check", "-e", "i:1..1 { f()={break}; f() }"]);
    assert_eq!(check.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&check.stderr).contains("E_BREAK"));

    let run = zyq(&["-e", "i:1..1 { f()={break}; f() }"]);
    assert_eq!(run.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&run.stderr).contains("E_BREAK"));
}

#[test]
fn bug10_expand_is_honest_about_redefinitions_and_complexity() {
    let output = zyq(&["expand", "-e", "sort(x)=x\n>sort(42)"]);
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("unknown"), "{out}");
    assert!(!out.contains("materializes and sorts"), "{out}");

    let output = zyq(&["expand", "-e", "lines(x)=[1,2]\n>lines(\"u\")|(_*2)"]);
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("[value-dependent] pipe"), "{out}");
    assert!(!out.contains("lazy one-shot stream"), "{out}");

    let output = zyq(&["expand", "-e", ">get({\"a\":1},\"a\",0)"]);
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("O(n) linear"), "{out}");
    assert!(!out.contains("O(1) average"), "{out}");
}

#[test]
fn bug11_broken_stdout_is_clean_for_expand_and_repl() {
    let dir = TempDir::new("bug11");
    let big = dir.join("big.zyq");
    std::fs::write(&big, ">1\n".repeat(5000)).unwrap();
    let output = Command::new("bash")
        .args([
            "-c",
            r#""$1" expand "$2" | head -c 10 >/dev/null; echo ${PIPESTATUS[0]}"#,
            "bash",
            env!("CARGO_BIN_EXE_zyq"),
            big.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let input = dir.join("big.repl");
    let line = format!(">\"{}\"\n", "a".repeat(1000));
    std::fs::write(&input, line.repeat(100)).unwrap();
    let output = Command::new("bash")
        .args([
            "-c",
            r#""$1" --repl < "$2" | head -1 >/dev/null; echo ${PIPESTATUS[0]}"#,
            "bash",
            env!("CARGO_BIN_EXE_zyq"),
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn repl_incomplete_at_eof_is_reported() {
    let output = run_with_stdin(&["--repl"], "f(n)={\n");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_SYNTAX"));
}

#[test]
fn repl_diagnostics_use_the_defining_entry_source() {
    let output = run_with_stdin(&["--repl"], "f()={\n >missing\n}\nf()\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains(">missing"), "{err}");
    assert!(err.contains("2:3"), "{err}");

    let output = run_with_stdin(&["--json", "--repl"], "f()={\n >missing\n}\nf()\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("\"start\":8"), "{err}");
    assert!(err.contains("\"line\":2"), "{err}");
}

#[test]
fn repl_nested_closure_keeps_the_defining_source() {
    let output = run_with_stdin(&["--repl"], "f()=()->missing\ng=f()\ng()\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("f()=()->missing"), "{err}");
    assert!(err.contains("1:9"), "{err}");

    let output = run_with_stdin(&["--json", "--repl"], "f()=()->missing\ng=f()\ng()\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("\"start\":8"), "{err}");
    assert!(err.contains("\"line\":1"), "{err}");
}

#[test]
fn bug16_deferred_exit_sets_the_cli_code() {
    let output = zyq(&["-e", "1..3|(_+exit(7))"]);
    assert_eq!(output.status.code(), Some(7));
    let output = zyq(&["-e", ">1..3|(_+exit(7))"]);
    assert_eq!(output.status.code(), Some(7));
    let output = run_with_stdin(&["--repl"], "1..3|(_+exit(7))\n");
    assert_eq!(output.status.code(), Some(7));
}

// ---------------------------------------------------------------------------
// Phase 2B, sub-lot B1: native JSON
// ---------------------------------------------------------------------------

#[test]
fn b1_json_cli_matrix() {
    assert_case(
        "J01",
        r#">from_json("\{\"a\":1}")"#,
        Some(r#"{"a": 1}"#),
        None,
        0,
    );
    assert_case(
        "J02",
        r#">from_json("9007199254740993")"#,
        Some("9007199254740993"),
        None,
        0,
    );
    assert_case(
        "J03",
        r#"from_json("\{\"a\":1,\"a\":2}")"#,
        None,
        Some("E_JSON"),
        1,
    );
    assert_case("J04", r#">from_json("bad") ?? "fb""#, Some("fb"), None, 0);
    assert_case(
        "J05",
        "x=1e308*10.0; n=x-x; to_json(n)",
        None,
        Some("E_JSON"),
        1,
    );
    assert_case("J07", r#"to_json({1:"x"})"#, None, Some("E_JSON"), 1);
    assert_case(
        "J09",
        r#">to_json_pretty({"a":[1,true]})"#,
        Some("{\n  \"a\": [\n    1,\n    true\n  ]\n}"),
        None,
        0,
    );
}

#[test]
fn b1_json_diagnostics_text_and_json_agree() {
    let program = r#"from_json("\{\"a\":1,\"a\":2}")"#;
    let text = zyq(&["-e", program]);
    let json = zyq(&["--json", "-e", program]);
    let text_err = String::from_utf8_lossy(&text.stderr);
    let json_err = String::from_utf8_lossy(&json.stderr);
    assert!(text_err.contains("E_JSON"), "{text_err}");
    assert!(text_err.contains("byte 7"), "{text_err}");
    assert!(json_valid(json_err.trim()), "{json_err}");
    assert!(json_err.contains("\"code\":\"E_JSON\""), "{json_err}");
    assert!(json_err.contains("byte 7"), "{json_err}");
    assert!(json.stdout.is_empty());
}

#[test]
fn b1_expand_and_check() {
    let output = zyq(&["expand", "-e", r#"from_json("1")"#]);
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("temporary duplicate-key index"), "{out}");

    let output = zyq(&["expand", "-e", "to_json([1])"]);
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("O(n) output"), "{out}");

    assert_eq!(
        zyq(&["check", "-e", r#"from_json("1")"#]).status.code(),
        Some(0)
    );
    for program in ["from_json()", "to_json(1,2)"] {
        let output = zyq(&["check", "-e", program]);
        assert_eq!(output.status.code(), Some(2), "{program}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("E_ARITY"),
            "{program}"
        );
    }
    let output = zyq(&["--json", "check", "-e", "from_json()"]);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("E_ARITY"), "{err}");
}

#[test]
fn b2_strings_cli() {
    assert_case("S01a", r#">trim_start("  ab ")"#, Some("ab "), None, 0);
    assert_case("S02a", r#">find("héllo","l")"#, Some("2"), None, 0);
    assert_case("S03a", r#">repeat("ab",3)"#, Some("ababab"), None, 0);
    assert_case("S03d", r#"repeat("ab",-1)"#, None, Some("E_RANGE"), 1);
}

#[test]
fn b3_collections_cli() {
    assert_case(
        "C01a",
        r#">sort_by(["bbb","a","cc"],len)"#,
        Some(r#"["a", "cc", "bbb"]"#),
        None,
        0,
    );
    assert_case(
        "C02a",
        ">flatten([1,[2,3],4])",
        Some("[1, 2, 3, 4]"),
        None,
        0,
    );
    assert_case(
        "C05a",
        r#">zip([1,2],["a","b"])"#,
        Some(r#"[[1, "a"], [2, "b"]]"#),
        None,
        0,
    );
    assert_case(
        "C06a",
        r#">enumerate(["a","b"])"#,
        Some(r#"[[0, "a"], [1, "b"]]"#),
        None,
        0,
    );
    assert_case("C07a", ">find_first(1..100,(_%7==0))", Some("7"), None, 0);
    assert_case("C05b", r#"zip([1,2,3],["a"])"#, None, Some("E_LENGTH"), 1);

    let output = zyq(&["check", "-e", "sort_by(1)"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_ARITY"));
}

// ---------------------------------------------------------------------------
// Phase 2B, sub-lot B4: files and paths
// ---------------------------------------------------------------------------

#[test]
fn b4_append_exists_and_metadata() {
    let dir = TempDir::new("b4-files");
    let file = dir.join("f.txt");
    let file_s = file.display().to_string();
    let missing = dir.join("missing.txt");
    let missing_s = missing.display().to_string();
    let absent = dir.join("absent.txt");
    let absent_s = absent.display().to_string();

    let program =
        format!(r#"write("{file_s}","a"); append_file("{file_s}","b"); >read("{file_s}")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ab\n");

    let program = format!(r#"append_file("{missing_s}","x"); >read("{missing_s}")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "x\n");

    let program = format!(r#">exists("{file_s}"), is_file("{file_s}"), is_dir("{file_s}")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "true true false\n");

    let dir_s = dir.path.display().to_string();
    let program = format!(r#">exists("{dir_s}"), is_file("{dir_s}"), is_dir("{dir_s}")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "true false true\n");

    let program = format!(r#">exists("{absent_s}"), is_file("{absent_s}"), is_dir("{absent_s}")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "false false false\n"
    );

    // A path below a regular file is an operational error, never `false`.
    let nested = format!("{file_s}/child");
    let program = format!(r#"exists("{nested}")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_IO"));

    // Appending to a directory is an operational error.
    let program = format!(r#"append_file("{dir_s}","x")"#);
    let output = zyq(&["-e", &program]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_IO"));
}

#[test]
fn b4_symlinks_are_followed() {
    let dir = TempDir::new("b4-links");
    let file = dir.join("target.txt");
    std::fs::write(&file, "x").unwrap();
    let valid = dir.join("valid");
    std::os::unix::fs::symlink(&file, &valid).unwrap();
    let broken = dir.join("broken");
    std::os::unix::fs::symlink(dir.join("absent"), &broken).unwrap();

    let valid_s = valid.display().to_string();
    let program = format!(r#">exists("{valid_s}"), is_file("{valid_s}"), is_dir("{valid_s}")"#);
    assert_eq!(
        String::from_utf8_lossy(&zyq(&["-e", &program]).stdout),
        "true true false\n"
    );

    let broken_s = broken.display().to_string();
    let program = format!(r#">exists("{broken_s}"), is_file("{broken_s}"), is_dir("{broken_s}")"#);
    assert_eq!(
        String::from_utf8_lossy(&zyq(&["-e", &program]).stdout),
        "false false false\n"
    );
}

#[test]
fn b4_file_capabilities_are_never_recovered() {
    let dir = TempDir::new("b4-caps");
    let file = dir.join("f.txt");
    std::fs::write(&file, "x").unwrap();
    let file_s = file.display().to_string();
    let read_only = dir.join("read.manifest");
    std::fs::write(&read_only, "fs.read\n").unwrap();
    let write_only = dir.join("write.manifest");
    std::fs::write(&write_only, "fs.write\n").unwrap();

    let program = format!(r#">append_file("{file_s}","y") ?? false"#);
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--manifest",
            read_only.to_str().unwrap(),
            "-e",
            &program,
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");

    let program = format!(r#">exists("{file_s}") ?? false"#);
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--manifest",
            write_only.to_str().unwrap(),
            "-e",
            &program,
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
}

#[test]
fn b4_lexical_paths() {
    assert_case(
        "F04a",
        r#">basename("/a/b/c.txt"), dirname("/a/b/c.txt"), join_path(["a","b","c"])"#,
        Some("c.txt /a/b a/b/c"),
        None,
        0,
    );
    assert_case(
        "F04b",
        r#">len(basename("")), dirname("")"#,
        Some("0 ."),
        None,
        0,
    );
    assert_case(
        "F04c",
        r#">basename("/"), dirname("/"), basename("a/.."), dirname("a"), dirname("a/b")"#,
        Some("/ / .. . a"),
        None,
        0,
    );
    assert_case(
        "F04d",
        r#">basename("a//b//"), dirname("a//b//")"#,
        Some("b a"),
        None,
        0,
    );
    assert_case(
        "F04e",
        ">join_path([\"a\",\"/b\",\"c\"])",
        Some("/b/c"),
        None,
        0,
    );
    assert_case(
        "F04f",
        r#">len(join_path([])), join_path(["a",""]), join_path(["","a"])"#,
        Some("0 a/ a"),
        None,
        0,
    );
}

#[test]
fn b5_math_cli() {
    assert_case("M01a", ">clamp(15,0,10)", Some("10"), None, 0);
    assert_case(
        "M02a",
        ">sign(-3), sign(0), sign(3)",
        Some("-1 0 1"),
        None,
        0,
    );
    assert_case("M03a", ">mean([1,2,3,4])", Some("2.5"), None, 0);
    assert_case("M04a", ">gcd(12,18), lcm(4,6)", Some("6 12"), None, 0);
    assert_case("M01c", "clamp(5,10,0)", None, Some("E_RANGE"), 1);
    assert_case("M03b", "mean([])", None, Some("E_EMPTY"), 1);
}

// ---------------------------------------------------------------------------
// D1: capability policy (--allow/--deny/--allow-all/manifest/--)
// ---------------------------------------------------------------------------

fn zyq_raw(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(args)
        .output()
        .expect("run zyq")
}

fn zyq_raw_with_stdin(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn zyq");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("wait zyq")
}

#[test]
fn d1_default_deny_and_explicit_allow() {
    let dir = TempDir::new("d1-deny");
    let file = dir.join("data.txt");
    std::fs::write(&file, "x").unwrap();
    let program = format!(r#">read("{}")"#, file.display());

    let output = zyq_raw(&["-e", &program]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));

    let output = zyq_raw(&["--allow", "fs.read", "-e", &program]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "x\n");

    let output = zyq_raw(&["--allow-all", "-e", &program]);
    assert_eq!(output.status.code(), Some(0));

    let output = zyq_raw(&[
        "--allow",
        "fs.read,env",
        "-e",
        &format!(r#">read("{}"), env("HOME")"#, file.display()),
    ]);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn d1_deny_has_absolute_priority() {
    for args in [
        vec!["--allow-all", "--deny", "env", "-e", r#"env("HOME")"#],
        vec!["--allow", "env", "--deny", "env", "-e", r#"env("HOME")"#],
    ] {
        let output = zyq_raw(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"),
            "{args:?}"
        );
    }
    let output = zyq_raw(&["--allow-all", "--deny", "env", "-e", ">1+1"]);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn d1_manifest_only_restricts() {
    let dir = TempDir::new("d1-manifest");
    let file = dir.join("data.txt");
    std::fs::write(&file, "x").unwrap();
    let manifest = dir.join("caps.txt");
    std::fs::write(&manifest, "fs.read\n").unwrap();
    let program = format!(r#">read("{}"); >env("HOME")"#, file.display());

    // A manifest alone grants nothing (default deny).
    let output = zyq_raw(&["--manifest", manifest.to_str().unwrap(), "-e", &program]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));

    // With --allow-all the manifest is the scope: read yes, env no.
    let output = zyq_raw(&[
        "--allow-all",
        "--manifest",
        manifest.to_str().unwrap(),
        "-e",
        &program,
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "x\n");
}

#[test]
fn d1_explicit_manifest_wins_and_never_falls_back() {
    let dir = TempDir::new("d1-priority");
    let data = dir.join("data.txt");
    std::fs::write(&data, "x").unwrap();
    let script = dir.join("script.zyq");
    std::fs::write(
        &script,
        format!(
            r#">read("{}"); >write("{}","y")"#,
            data.display(),
            dir.join("out.txt").display()
        ),
    )
    .unwrap();
    std::fs::write(format!("{}.manifest", script.display()), "fs.write\n").unwrap();
    let explicit = dir.join("explicit.manifest");
    std::fs::write(&explicit, "fs.read\n").unwrap();

    let output = zyq_raw(&[
        "--allow-all",
        "--manifest",
        explicit.to_str().unwrap(),
        script.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "x\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));

    // A missing explicit manifest is an error, not a silent fallback to the
    // adjacent one.
    let output = zyq_raw(&[
        "--allow-all",
        "--manifest",
        dir.join("missing.manifest").to_str().unwrap(),
        script.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_IO"));
    assert!(output.stdout.is_empty());
}

#[test]
fn d1_adjacent_manifest_is_auto_loaded_as_a_restriction() {
    let dir = TempDir::new("d1-adjacent");
    let script = dir.join("script.zyq");
    std::fs::write(&script, r#">env("HOME")"#).unwrap();
    std::fs::write(format!("{}.manifest", script.display()), "fs.read\n").unwrap();
    let output = zyq_raw(&["--allow-all", script.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
}

#[test]
fn d1_program_loading_is_not_the_fs_read_capability() {
    let dir = TempDir::new("d1-loading");
    let script = dir.join("plain.zyq");
    std::fs::write(&script, ">1+1\n").unwrap();
    let output = zyq_raw(&["--allow-all", "--deny", "fs.read", script.to_str().unwrap()]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
}

#[test]
fn d1_double_dash_separates_options_from_program_arguments() {
    let output = zyq_raw(&["--allow-all", "-e", ">args()", "--", "--allow", "env"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "[\"--allow\", \"env\"]\n"
    );

    let output = zyq_raw(&["--allow-all", "--", "-e", ">1+1"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
}

#[test]
fn d1_unknown_capability_is_a_usage_error() {
    let output = zyq_raw(&["--allow", "nope", "-e", "1"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown capability"));
}

#[test]
fn d1_repl_obeys_default_deny() {
    let output = zyq_raw_with_stdin(&["--repl"], ">read(\"/etc/hostname\")\n");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
    assert!(output.stdout.is_empty());
}

// ---------------------------------------------------------------------------
// D2: bounded parser depth
// ---------------------------------------------------------------------------

fn deep_interpolation(n: usize) -> String {
    let mut source = "1".to_string();
    for _ in 0..n {
        source = format!("\"x{{{source}}}\"");
    }
    source
}

fn deep_cases(n: usize) -> Vec<(&'static str, String)> {
    vec![
        ("parens", format!("{}1{}", "(".repeat(n), ")".repeat(n))),
        ("lists", format!("{}1{}", "[".repeat(n), "]".repeat(n))),
        (
            "dicts",
            format!(">{}1{}", "{\"a\":".repeat(n), "}".repeat(n)),
        ),
        ("calls", format!("{}1{}", "f(".repeat(n), ")".repeat(n))),
        ("unary", format!("{}1", "-".repeat(n))),
        ("power", format!("{}2", "2^".repeat(n))),
        ("blocks", format!("{}1{}", "{".repeat(n), "}".repeat(n))),
        ("interpolation", deep_interpolation(n)),
        (
            "else-if",
            format!("if true {{1}} {}else {{2}}", "else if true {1} ".repeat(n)),
        ),
        ("lambda", format!("{}1", "()->".repeat(n))),
        ("iteration", format!("{}1", "i:1..2 ".repeat(n))),
    ]
}

#[test]
fn d2_deep_inputs_are_structured_in_every_mode() {
    for (name, source) in deep_cases(200) {
        for args in [
            vec!["-e", source.as_str()],
            vec!["check", "-e", source.as_str()],
            vec!["expand", "-e", source.as_str()],
        ] {
            let output = zyq_raw(&args);
            assert_eq!(output.status.code(), Some(2), "{name} {args:?}");
            let err = String::from_utf8_lossy(&output.stderr);
            assert!(err.contains("E_SYNTAX"), "{name}: {err}");
            assert!(!err.contains("panicked"), "{name}: {err}");
            assert!(!err.contains("overflowed"), "{name}: {err}");
        }
    }

    let mut session = String::new();
    for (_, source) in deep_cases(200) {
        session.push_str(&source);
        session.push('\n');
    }
    let output = run_with_stdin(&["--repl"], &session);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("nesting is too deep"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    assert!(!err.contains("overflowed"), "{err}");
}

#[test]
fn d3_overlong_stream_lines_are_rejected() {
    let dir = TempDir::new("d3-line");
    let path = dir.join("long.txt");
    let mut data = vec![b'a'; 8 * 1024 * 1024 + 1];
    data.push(b'\n');
    std::fs::write(&path, data).unwrap();
    let program = format!(r#">first(lines("{}"))"#, path.display());
    let output = zyq_raw(&["--allow-all", "-e", &program]);
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("E_IO"), "{err}");
    assert!(err.contains("maximum length"), "{err}");
}

// ---------------------------------------------------------------------------
// D4: CLI limits and process timeout
// ---------------------------------------------------------------------------

#[test]
fn d4_cli_limits_are_validated_and_applied() {
    let output = zyq(&["--fuel", "4", "-e", "while true {}"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_FUEL"));

    let output = zyq(&["--memory", "1024", "-e", "a=[1]; i:1..100000 { a=[a] }"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_MEMORY"));

    let output = zyq(&["--deadline", "1", "-e", "mean(1..5000000)"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_DEADLINE"));

    for args in [
        vec!["--fuel", "x", "-e", "1"],
        vec!["--memory", "x", "-e", "1"],
        vec!["--deadline", "x", "-e", "1"],
        // D6-bis: --run-timeout 0 is a valid immediate timeout, not a
        // usage error (exercised in d4_run_timeout_releases_resources).
        vec!["--run-timeout", "x", "-e", "1"],
        vec!["--fuel"],
    ] {
        let output = zyq(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            !String::from_utf8_lossy(&output.stderr).is_empty(),
            "{args:?}"
        );
    }

    let output = zyq(&["--json", "--fuel", "x", "-e", "1"]);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(json_valid(err.trim()), "{err}");
    assert!(err.contains("E_USAGE"), "{err}");
}

#[test]
fn d4_run_timeout_releases_resources() {
    // D6-bis, deterministic: with --run-timeout 0 the deadline computed
    // before spawn is already expired when spawn() returns, so even an
    // immediately finished child must not be accepted. (Bitingly fails
    // if wait_with_timeout accepts try_wait() status before checking.)
    let output = zyq(&["--run-timeout", "0", "-e", r#"run(["true"])"#]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_TIMEOUT"));

    let output = zyq(&["--run-timeout", "0", "-e", r#"run(["true"]) ?? "timeout""#]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "timeout\n");

    let started = std::time::Instant::now();
    let output = zyq(&[
        "--run-timeout",
        "50",
        "-e",
        r#">run(["sleep","0.3"]) ?? "timeout""#,
    ]);
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "timeout\n");

    let output = zyq(&["--run-timeout", "50", "-e", r#"run(["sleep","0.3"])"#]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_TIMEOUT"));

    let output = zyq(&["--run-timeout", "50", "-e", r#">run(["true"])["code"]"#]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n");

    // Repeated timeouts must not leak descriptors.
    let output = zyq(&[
        "--run-timeout",
        "20",
        "-e",
        r#"i:1..20 { run(["sleep","0.2"]) ?? "timeout" }; >len(list_dir("/proc/self/fd"))"#,
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let count: i64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .expect("fd count");
    assert!(count < 20, "descriptors leaked: {count}");
}

// ---------------------------------------------------------------------------
// D4-bis: timeout without joining descendant pipes, per-entry REPL budget
// ---------------------------------------------------------------------------

#[test]
fn d4_bis_timeout_returns_without_joining_descendant_pipes() {
    let started = std::time::Instant::now();
    let output = zyq(&[
        "--run-timeout",
        "100",
        "-e",
        r#"run(["sh","-c","sleep 2 & wait"])"#,
    ]);
    let elapsed = started.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "run() waited for the descendant: {elapsed:?}"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_TIMEOUT"));
}

#[test]
fn d4_bis_repl_budget_is_per_entry() {
    let output = run_with_stdin(
        &["--repl", "--fuel", "20"],
        ">count(1..10)\n>count(1..10)\n",
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "10\n10\n",
        "fuel is not reset per entry: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = run_with_stdin(&["--repl", "--deadline", "10"], "mean(1..5000000)\n1+1\n");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("2\n"),
        "deadline is not reset per entry: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn d4_bis_strict_option_values() {
    for option in ["--fuel", "--memory", "--deadline", "--run-timeout"] {
        for value in ["-1", "+1", "1_0", " 1", "18446744073709551616"] {
            let output = zyq(&[option, value, "-e", "1"]);
            assert_eq!(output.status.code(), Some(2), "{option} {value}");
        }
    }

    let output = zyq(&["--fuel", "0", "-e", "1+1"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_FUEL"));

    let output = zyq(&["--deadline", "0", "-e", "1+1"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_DEADLINE"));
}

#[test]
fn d4_bis_limits_apply_to_script_files() {
    // D6 reliquat — biting form: the script must exceed the fuel budget,
    // so this fails if limits stop being applied to script files (the
    // previous `>1+1` under `--fuel 100` passed either way). The same
    // script without a limit is the finite control case.
    let dir = TempDir::new("d4-script");
    let script = dir.join("s.zyq");
    std::fs::write(&script, ">count(1..1000000)\n").unwrap();

    let output = zyq(&["--fuel", "4", script.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_FUEL"));

    let output = zyq(&["--deadline", "1", script.to_str().unwrap()]);
    assert!(output.status.code() == Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_DEADLINE"));

    let output = zyq(&[script.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1000000\n");
}

// Capability header hardening (adapted from 95beb47 without Bash mode:
// process.run is exercised through run().

#[test]
fn script_header_cannot_self_grant_process_run() {
    let dir = std::env::temp_dir().join(format!("zyq-cap-header-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("selfgrant.zyq");
    std::fs::write(
        &script,
        "# zyq: --allow process.run\nr=run([\"printf\",\"hi\"])\n>r[\"out\"]\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([script.to_str().unwrap()])
        .output()
        .expect("run zyq");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_CAPABILITY"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn script_header_allow_all_cannot_self_grant() {
    let dir = std::env::temp_dir().join(format!("zyq-cap-header-all-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("selfgrant.zyq");
    std::fs::write(
        &script,
        "# zyq: --allow-all\nr=run([\"printf\",\"hi\"])\n>r[\"out\"]\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([script.to_str().unwrap()])
        .output()
        .expect("run zyq");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_CAPABILITY"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_allow_grants_process_run() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow",
            "process.run",
            "-e",
            r#"r=run(["printf","ok"]); >r["out"]"#,
        ])
        .output()
        .expect("run zyq");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ok\n");
}

#[test]
fn deny_process_run_wins_over_allow_all_and_header() {
    let dir = std::env::temp_dir().join(format!("zyq-cap-deny-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("selfgrant.zyq");
    std::fs::write(
        &script,
        "# zyq: --allow-all\nr=run([\"printf\",\"hi\"])\n>r[\"out\"]\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--deny",
            "process.run",
            script.to_str().unwrap(),
        ])
        .output()
        .expect("run zyq");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_CAPABILITY"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_restriction_prevents_privilege_elevation() {
    let dir = std::env::temp_dir().join(format!("zyq-cap-manifest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("prog.manifest");
    std::fs::write(&manifest, "fs.read\n").unwrap();
    let script = dir.join("selfgrant.zyq");
    std::fs::write(
        &script,
        "# zyq: --allow-all\nr=run([\"printf\",\"hi\"])\n>r[\"out\"]\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--manifest",
            manifest.to_str().unwrap(),
            "--allow-all",
            script.to_str().unwrap(),
        ])
        .output()
        .expect("run zyq");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_CAPABILITY"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_timeout_kills_descendant_holding_pipes() {
    let start = std::time::Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--run-timeout",
            "200",
            "-e",
            r#"run(["sh","-c","sleep 999 >&1 & exit 0"])"#,
        ])
        .output()
        .expect("run zyq");
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "zyq hung: {:?}",
        elapsed
    );
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_TIMEOUT"), "stderr: {err}");
}

#[test]
fn check_detects_undefined_capture_not_masked_by_other_scope() {
    let out = zyq(&["check", "-e", "f()=x\ng()={ x=1 }\n>f()"]);
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_UNDEFINED"), "stderr: {err}");
    assert!(err.contains("undefined name `x`"), "stderr: {err}");
}

#[test]
fn check_allows_forward_top_level_reference() {
    let out = zyq(&["check", "-e", "f()=x\nx=1\n>f()"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn memory_limit_catches_large_read() {
    let dir = std::env::temp_dir().join(format!("zyq-mem-read-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.txt");
    std::fs::write(&big, "a".repeat(200_000)).unwrap();
    let script = dir.join("t.zyq");
    std::fs::write(
        &script,
        format!("r=read({:?})\n>len(r)\n", big.to_string_lossy()),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--max-memory",
            "50000",
            script.to_str().unwrap(),
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_MEMORY") || err.contains("memory"),
        "stderr: {err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn memory_limit_catches_large_json_parse() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--memory",
            "20000",
            "-e",
            "x=from_json(\"[\" + join((0..5000) | str, \",\") + \"]\")\n>len(x)",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_MEMORY") || err.to_lowercase().contains("memory"),
        "stderr: {err}"
    );
}

#[test]
fn fuel_limits_expensive_native_loop() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--fuel",
            "1000",
            "-e",
            "s=join((0..100000) | str, \",\")\n>len(s)",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_FUEL") || err.contains("fuel"),
        "stderr: {err}"
    );
}

#[test]
fn memory_limit_catches_large_emit() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--memory", "20", "-e", ">repeat(\"a\",100)"])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_MEMORY") || err.to_lowercase().contains("memory"),
        "stderr: {err}"
    );
}

#[test]
fn deadline_interrupts_expensive_native_work() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--deadline",
            "1",
            "-e",
            "s=join((0..1000000) | str, \",\")\n>len(s)",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_DEADLINE") || err.to_lowercase().contains("deadline"),
        "stderr: {err}"
    );
}

#[test]
fn memory_limit_catches_large_string_concat() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--memory",
            "20000",
            "-e",
            "a=repeat(\"a\",20000)\nb=repeat(\"b\",20000)\nc=a+b\n>len(c)",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_MEMORY") || err.to_lowercase().contains("memory"),
        "stderr: {err}"
    );
}

#[test]
fn memory_error_is_reported_cleanly() {
    let script = "big = repeat(\"a\", 200000)\n> len(big)";
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--memory", "5000", "-e", script])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_MEMORY") || err.to_lowercase().contains("memory"),
        "stderr: {err}"
    );
}

#[test]
fn memory_limit_catches_large_formatting() {
    // formatting builds a big string; memory limit should stop it.
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--memory",
            "2000",
            "-e",
            "a=split(repeat(\"a\",500),\"a\")\n>str(a)",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_MEMORY") || err.to_lowercase().contains("memory"),
        "stderr: {err}"
    );
}

#[test]
fn fuel_limits_formatting_work() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--fuel",
            "50",
            "-e",
            "a=split(repeat(\"a\",5000),\"a\")\n>str(a)",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_FUEL") || err.to_lowercase().contains("fuel"),
        "stderr: {err}"
    );
}

#[test]
fn deadline_interrupts_formatting_work() {
    // Large workload so formatting cannot complete before a short deadline in debug or release.
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--deadline", "1", "-e", "a=list(0..2000000)\n>str(a)"])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("E_DEADLINE") || err.to_lowercase().contains("deadline"),
        "stderr: {err}"
    );
}

#[test]
fn fuel_exhausted_before_process_spawn_returns_e_fuel_no_side_effect() {
    let dir = std::env::temp_dir().join(format!("zyq-fuel-spawn-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let marker = dir.join("marker.txt");
    let script = format!(
        "run([\"sh\",\"-c\",\"echo hi > {}\"])\n>\"ok\"",
        marker.to_string_lossy()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow-all", "--fuel", "0", "-e", &script])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_FUEL"), "stderr: {err}");
    assert!(!marker.exists(), "process should not have been spawned");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fuel_positive_does_not_decrease_during_process_wait() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--fuel",
            "10",
            "-e",
            "run([\"sleep\",\"1\"])\n>\"ok\"",
        ])
        .output()
        .expect("run zyq");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ok");
}

#[test]
fn deadline_interrupts_process_wait_with_e_deadline() {
    let start = std::time::Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--deadline",
            "1",
            "-e",
            "run([\"sleep\",\"2\"])",
        ])
        .output()
        .expect("run zyq");
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(3),
        "hung: {:?}",
        elapsed
    );
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_DEADLINE"), "stderr: {err}");
}

#[test]
fn run_timeout_still_returns_e_timeout() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--run-timeout",
            "100",
            "-e",
            "run([\"sleep\",\"2\"])",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_TIMEOUT"), "stderr: {err}");
}

#[test]
fn deadline_has_priority_over_run_timeout_when_both_expired() {
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--deadline",
            "1",
            "--run-timeout",
            "1",
            "-e",
            "run([\"sleep\",\"2\"])",
        ])
        .output()
        .expect("run zyq");
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_DEADLINE"), "stderr: {err}");
}

#[test]
fn deadline_interrupts_run_process() {
    let dir = std::env::temp_dir().join(format!("zyq-deadline-run-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("s.sh");
    std::fs::write(&script, "sleep 2\n").unwrap();
    for args in [
        vec![
            "--allow-all",
            "--deadline",
            "1",
            "-e",
            "run([\"sleep\",\"2\"])",
        ],
        vec![
            "--allow-all",
            "--deadline",
            "1",
            "-e",
            &format!("run([\"sh\",\"{}\"])", script.display()),
        ],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
            .args(&args)
            .output()
            .expect("run zyq");
        assert_ne!(out.status.code(), Some(0));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("E_DEADLINE"), "args={args:?} stderr: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deadline_kills_descendant_holding_pipes() {
    let start = std::time::Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--allow-all",
            "--deadline",
            "50",
            "-e",
            r#"run(["sh","-c","sleep 999 >&1 & exit 0"])"#,
        ])
        .output()
        .expect("run zyq");
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "zyq hung: {:?}",
        elapsed
    );
    assert_ne!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_DEADLINE"), "stderr: {err}");
}

#[test]
fn p24b1_take_drop_list_budget_and_edges() {
    let ok = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["-e", "a=list(0..5)\n>take(2,a)\n>drop(2,a)\n>take(0,a)\n>drop(0,a)\n>take(10,a)\n>drop(10,a)"])
        .output().expect("run");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("[0, 1]"));
    assert!(out.contains("[2, 3, 4, 5]"));
    assert!(out.contains("[0, 1, 2, 3, 4, 5]"));
    assert!(out.contains("[]"));

    let fuel = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--fuel", "5", "-e", "take(5000,list(0..10000))"])
        .output()
        .expect("run");
    assert_ne!(fuel.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&fuel.stderr).contains("E_FUEL"));

    let deadline = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--deadline", "1", "-e", "drop(1,list(0..200000))"])
        .output()
        .expect("run");
    assert_ne!(deadline.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&deadline.stderr).contains("E_DEADLINE"));
}

#[test]
fn p24b1_take_drop_string_budget_and_unicode() {
    let ok = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "-e",
            "s=\"héllo😀\"\n>take(2,s)\n>drop(2,s)\n>take(0,s)\n>drop(99,s)",
        ])
        .output()
        .expect("run");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("hé"));
    assert!(out.contains("llo😀"));

    let fuel = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--fuel", "5", "-e", "take(5000,repeat(\"a\",10000))"])
        .output()
        .expect("run");
    assert_ne!(fuel.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&fuel.stderr).contains("E_FUEL"));
}

#[test]
fn p24b1_reverse_list_string_budget_and_unicode() {
    let ok = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["-e", ">reverse([1,2,3])\n>reverse(\"a😀b\")\n>reverse([])"])
        .output()
        .expect("run");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("[3, 2, 1]"));
    assert!(out.contains("b😀a"));
    assert!(out.contains("[]"));

    let fuel = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--fuel", "5", "-e", "reverse(list(0..10000))"])
        .output()
        .expect("run");
    assert_ne!(fuel.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&fuel.stderr).contains("E_FUEL"));

    let deadline = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--deadline", "1", "-e", "reverse(list(0..200000))"])
        .output()
        .expect("run");
    assert_ne!(deadline.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&deadline.stderr).contains("E_DEADLINE"));
}

#[test]
fn p24b1_keys_values_budget() {
    let ok = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["-e", "d={\"a\":1,\"b\":2}\n>keys(d)\n>values(d)"])
        .output()
        .expect("run");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("[\"a\", \"b\"]"));
    assert!(out.contains("[1, 2]"));

    let fuel = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--fuel",
            "5",
            "-e",
            "d={}\ni:0..5000 { d[str(i)]=i }\nkeys(d)",
        ])
        .output()
        .expect("run");
    assert_ne!(fuel.status.code(), Some(0));
    let err = String::from_utf8_lossy(&fuel.stderr);
    assert!(err.contains("E_FUEL") || err.contains("E_DEADLINE"));

    let deadline = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--deadline",
            "1",
            "-e",
            "d={}\ni:0..200000 { d[str(i)]=i }\nvalues(d)",
        ])
        .output()
        .expect("run");
    assert_ne!(deadline.status.code(), Some(0));
    let err = String::from_utf8_lossy(&deadline.stderr);
    assert!(err.contains("E_DEADLINE") || err.contains("E_FUEL"));
}

#[test]
fn p24b1_copy_list_dict_budget_and_self_ref() {
    let ok = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["-e", "a=[1,2]\nb=copy(a)\nb[0]=9\n>a\n>b\nd={\"x\":1}\nd2=copy(d)\nd2[\"x\"]=2\n>d[\"x\"]\n>d2[\"x\"]"])
        .output().expect("run");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("[1, 2]"));
    assert!(out.contains("[9, 2]"));
    assert!(out.contains("1\n2") || out.contains("1\r\n2"));

    let fuel = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--fuel", "5", "-e", "copy(list(0..10000))"])
        .output()
        .expect("run");
    assert_ne!(fuel.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&fuel.stderr).contains("E_FUEL"));
}

#[test]
fn p24b1_concat_list_budget_and_edges() {
    let ok = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "-e",
            ">concat([1,2],[3])\n>concat([], [1])\n>concat([1],[])",
        ])
        .output()
        .expect("run");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("[1, 2, 3]"));
    assert!(out.contains("[1]"));

    let fuel = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--fuel", "5", "-e", "concat(list(0..5000), list(0..5000))"])
        .output()
        .expect("run");
    assert_ne!(fuel.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&fuel.stderr).contains("E_FUEL"));

    let deadline = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "--deadline",
            "1",
            "-e",
            "concat(list(0..200000), list(0..200000))",
        ])
        .output()
        .expect("run");
    assert_ne!(deadline.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&deadline.stderr).contains("E_DEADLINE"));
}

fn atomic_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zyq-atomic-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn atomic_replace_create_then_conflict() {
    let dir = atomic_dir("create");
    let target = dir.join("journal");
    let path = target.to_str().unwrap();
    let program = format!(
        "a=atomic_replace_if_hash(\"{path}\",\"absent\",\"first\")\nb=atomic_replace_if_hash(\"{path}\",\"absent\",\"second\")\n>a,b"
    );
    let output = zyq(&["--allow", "fs.atomic_write", "-e", &program]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "written conflict\n"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "first");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_replace_digest_match_and_mismatch() {
    let dir = atomic_dir("digest");
    let target = dir.join("journal");
    std::fs::write(&target, "seed").unwrap();
    let path = target.to_str().unwrap();
    let program = format!(
        "a=atomic_replace_if_hash(\"{path}\",sha256(\"seed\"),\"next\")\nb=atomic_replace_if_hash(\"{path}\",sha256(\"seed\"),\"stale\")\n>a,b"
    );
    let output = zyq(&["--allow", "fs.atomic_write", "-e", &program]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "written conflict\n"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "next");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_replace_requires_its_own_capability() {
    let dir = atomic_dir("denied");
    let target = dir.join("journal");
    let path = target.to_str().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args([
            "-e",
            &format!("atomic_replace_if_hash(\"{path}\",\"absent\",\"data\")"),
        ])
        .output()
        .unwrap();
    assert_ne!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CAPABILITY"));
    assert!(!target.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_replace_rejects_malformed_digest_before_io() {
    let dir = atomic_dir("invalid");
    let target = dir.join("journal");
    std::fs::write(&target, "unchanged").unwrap();
    let path = target.to_str().unwrap();
    let output = zyq(&[
        "--allow",
        "fs.atomic_write",
        "-e",
        &format!("atomic_replace_if_hash(\"{path}\",\"ABCDEF\",\"changed\")"),
    ]);
    assert_ne!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_RANGE"));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "unchanged");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_replace_prepublication_error_preserves_target() {
    let dir = atomic_dir("prepublish");
    let target = dir.join("target-directory");
    std::fs::create_dir(&target).unwrap();
    let path = target.to_str().unwrap();
    let output = zyq(&[
        "--allow",
        "fs.atomic_write",
        "-e",
        &format!("atomic_replace_if_hash(\"{path}\",\"absent\",\"data\")"),
    ]);
    assert_ne!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_IO"));
    assert!(target.is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_replace_removes_orphan_temp() {
    let dir = atomic_dir("orphan");
    let target = dir.join("journal");
    let orphan = dir.join(".journal.zyq-tmp-orphan");
    std::fs::write(&orphan, "incomplete").unwrap();
    let path = target.to_str().unwrap();
    let output = zyq(&[
        "--allow",
        "fs.atomic_write",
        "-e",
        &format!(">atomic_replace_if_hash(\"{path}\",\"absent\",\"complete\")"),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "written\n");
    assert!(!orphan.exists());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "complete");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_replace_serializes_two_writers() {
    let dir = atomic_dir("race");
    let target = dir.join("journal");
    std::fs::write(&target, "seed").unwrap();
    let path = target.to_str().unwrap();
    let make_child = |replacement: &str| {
        Command::new(env!("CARGO_BIN_EXE_zyq"))
            .args([
                "--allow",
                "fs.atomic_write",
                "-e",
                &format!(">atomic_replace_if_hash(\"{path}\",sha256(\"seed\"),\"{replacement}\")"),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = make_child("writer-one").wait_with_output().unwrap();
    let second = make_child("writer-two").wait_with_output().unwrap();
    assert_eq!(first.status.code(), Some(0));
    assert_eq!(second.status.code(), Some(0));
    let mut results = vec![
        String::from_utf8_lossy(&first.stdout).trim().to_string(),
        String::from_utf8_lossy(&second.stdout).trim().to_string(),
    ];
    results.sort();
    assert_eq!(results, vec!["conflict".to_string(), "written".to_string()]);
    let final_content = std::fs::read_to_string(&target).unwrap();
    assert!(final_content == "writer-one" || final_content == "writer-two");
    assert!(dir.join(".journal.zyq.lock").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
