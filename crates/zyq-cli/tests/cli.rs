//! End-to-end CLI tests: the lot 1 matrix plus robustness checks.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn zyq(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(args)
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
