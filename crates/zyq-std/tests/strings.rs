//! B2 string functions: S01–S03 and Unicode/edge acceptance tests.

use zyq_core::{codes, Diagnostic, Engine, Value};
use zyq_std::install;

fn eval(source: &str) -> Result<String, Diagnostic> {
    let mut engine = Engine::new();
    install(&mut engine);
    match engine.run(source) {
        Ok(outcome) => {
            let mut lines = engine.emitted_lines();
            if let Some(value) = outcome.last_value {
                if !matches!(value, Value::None) {
                    lines.push(engine.format_value(&value)?);
                }
            }
            Ok(lines.join("\n"))
        }
        Err(diagnostic) => Err(diagnostic),
    }
}

fn ok(source: &str) -> String {
    eval(source).unwrap_or_else(|diagnostic| {
        panic!(
            "`{source}` failed with {}: {}",
            diagnostic.code, diagnostic.message
        )
    })
}

fn error(source: &str) -> Diagnostic {
    eval(source).unwrap_err()
}

#[test]
fn s01_trim_boundaries() {
    assert_eq!(ok(r#">trim_start("  ab ")"#), "ab ");
    assert_eq!(ok(r#">trim_end("  ab ")"#), "  ab");
    assert_eq!(ok(r#">len(trim_start("")), len(trim_end(""))"#), "0 0");
    assert_eq!(
        ok(r#"s="  x  "; >trim_start(s)=="x  ", trim_end(s)=="  x", trim(s)=="x""#),
        "true true true"
    );
    assert_eq!(
        ok(r#">len(trim_start("\t\n x")), len(trim_end("x \t\n"))"#),
        "1 1"
    );
    assert_eq!(
        ok(">len(trim_start(\"\u{00a0}\u{2003}x\")), len(trim_end(\"x\u{00a0}\u{2003}\"))"),
        "1 1"
    );
    assert_eq!(
        ok(r#">len(trim_start("   ")), len(trim_end("   "))"#),
        "0 0"
    );
}

#[test]
fn s02_find_counts_code_points() {
    assert_eq!(ok(r#">find("héllo","l")"#), "2");
    assert_eq!(ok(r#">find("abc","z")"#), "none");
    assert_eq!(ok(r#">find("abc","")"#), "0");
    assert_eq!(ok(r#">find("a😀b😀","😀")"#), "1");
    assert_eq!(ok(">find(\"e\u{0301}x\",\"x\")"), "2");
    assert_eq!(ok(r#">find("é","e")"#), "none");
    assert_eq!(ok(r#">find("😀a","a")"#), "1");
    assert_eq!(ok(r#">find("abcabc","bc")"#), "1");
    assert_eq!(error(r#"find(1,"a")"#).code, codes::TYPE);
}

#[test]
fn s03_repeat() {
    assert_eq!(ok(r#">repeat("ab",3)"#), "ababab");
    assert_eq!(ok(r#">len(repeat("ab",0))"#), "0");
    assert_eq!(ok(r#">len(repeat("",9223372036854775807))"#), "0");
    assert_eq!(ok(r#">repeat("x",1)"#), "x");
    assert_eq!(error(r#"repeat("ab",-1)"#).code, codes::RANGE);
    assert_eq!(error(r#"repeat("",-1)"#).code, codes::RANGE);
    assert_eq!(error(r#"repeat("ab","x")"#).code, codes::TYPE);
    let code = error(r#"repeat("ab",9223372036854775807)"#).code;
    assert!(
        code == codes::OVERFLOW || code == codes::MEMORY,
        "unexpected code {code}"
    );
}

#[test]
fn repeat_checks_the_memory_budget_before_allocating() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        engine.run(r#"repeat("ab",1000000)"#).unwrap_err().code,
        codes::MEMORY
    );
    engine.set_memory_limit(None);
    let value = engine
        .run(r#"len(repeat("ab",1000))"#)
        .unwrap()
        .last_value
        .unwrap();
    assert!(matches!(value, Value::Int(2000)));
}
