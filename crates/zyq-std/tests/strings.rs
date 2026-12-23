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

#[test]
fn fuel_and_deadline_cover_the_string_traversals() {
    let programs = [
        format!(r#"trim_start("{}x")"#, " ".repeat(10_000)),
        format!(r#"trim_end("x{}")"#, " ".repeat(10_000)),
        format!(r#"len(find("{}y","y"))"#, "a".repeat(10_000)),
        r#"len(repeat("a",100000))"#.to_string(),
    ];
    for program in programs {
        let mut engine = Engine::new();
        install(&mut engine);
        engine.set_fuel(4);
        assert_eq!(engine.run(&program).unwrap_err().code, codes::FUEL);

        // Never recovered by ??.
        let mut engine = Engine::new();
        install(&mut engine);
        engine.set_fuel(4);
        assert_eq!(
            engine.run(&format!("{program} ?? 0")).unwrap_err().code,
            codes::FUEL
        );

        // An already-expired deadline is a resource error.
        let mut engine = Engine::new();
        install(&mut engine);
        engine.set_deadline(std::time::Instant::now());
        assert_eq!(engine.run(&program).unwrap_err().code, codes::DEADLINE);
    }

    // Immediate case preserved: repeat("", n) does not traverse n.
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(8);
    let value = engine
        .run(r#"len(repeat("",9223372036854775807))"#)
        .unwrap()
        .last_value
        .unwrap();
    assert!(matches!(value, Value::Int(0)));
}

#[test]
fn string_results_are_accounted_before_allocation() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    let input = format!("{}{}x", " ".repeat(10_000), "a".repeat(10_000));
    let program = format!(r#"trim_start("{input}")"#);
    assert_eq!(engine.run(&program).unwrap_err().code, codes::MEMORY);
    assert_eq!(
        engine
            .run(&format!("{program} ?? \"fb\""))
            .unwrap_err()
            .code,
        codes::MEMORY
    );

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    let input = format!("{}x{}", "a".repeat(10_000), " ".repeat(10_000));
    let program = format!(r#"trim_end("{input}")"#);
    assert_eq!(engine.run(&program).unwrap_err().code, codes::MEMORY);
}

fn steps_for(program: &str) -> u64 {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run(program).unwrap();
    engine.steps()
}

#[test]
fn checkpoint_cadence_is_independent_of_utf8_width() {
    // Same number of characters scanned/copied, different byte widths.
    let ascii = format!(r#"trim_start(" {}")"#, "a".repeat(10_000));
    let unicode = format!(r#"trim_start(" {}")"#, "😀".repeat(10_000));
    assert_eq!(steps_for(&ascii), steps_for(&unicode));

    let ascii = format!(r#"trim_end("{} ")"#, "a".repeat(10_000));
    let unicode = format!(r#"trim_end("{} ")"#, "😀".repeat(10_000));
    assert_eq!(steps_for(&ascii), steps_for(&unicode));

    let ascii = format!(r#"find("{}z","z")"#, "a".repeat(10_000));
    let unicode = format!(r#"find("{}z","z")"#, "😀".repeat(10_000));
    assert_eq!(steps_for(&ascii), steps_for(&unicode));
}

#[test]
fn fuel_covers_unicode_multibyte_traversals() {
    let programs = [
        format!(r#"trim_start("{}x")"#, "\u{2003}".repeat(10_000)),
        format!(r#"trim_end("x{}")"#, "\u{2003}".repeat(10_000)),
        format!(r#"find("{}z","z")"#, "😀".repeat(10_000)),
        r#"repeat("😀",10000)"#.to_string(),
    ];
    for program in programs {
        let mut engine = Engine::new();
        install(&mut engine);
        engine.set_fuel(4);
        assert_eq!(engine.run(&program).unwrap_err().code, codes::FUEL);
        let mut engine = Engine::new();
        install(&mut engine);
        engine.set_fuel(4);
        assert_eq!(
            engine.run(&format!("{program} ?? 0")).unwrap_err().code,
            codes::FUEL
        );
    }
}

#[test]
fn deadline_is_checked_during_processing() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(&format!(r#"x="{}""#, "\u{2003}".repeat(3_000_000)))
        .unwrap();
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(
        engine.run("trim_start(x)").unwrap_err().code,
        codes::DEADLINE
    );

    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(&format!(r#"x="x{}""#, "\u{2003}".repeat(3_000_000)))
        .unwrap();
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(engine.run("trim_end(x)").unwrap_err().code, codes::DEADLINE);

    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(&format!(r#"x="{}z"; y="z""#, "😀".repeat(3_000_000)))
        .unwrap();
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(engine.run("find(x,y)").unwrap_err().code, codes::DEADLINE);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(
        engine.run(r#"repeat("😀",5000000)"#).unwrap_err().code,
        codes::DEADLINE
    );
}

#[test]
fn find_charges_internal_comparisons() {
    let haystack = "a".repeat(1000) + "b";
    let needle = "a".repeat(1000) + "c";
    let program = format!(r#"find("{haystack}","{needle}")"#);
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    assert_eq!(engine.run(&program).unwrap_err().code, codes::FUEL);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    assert_eq!(
        engine.run(&format!("{program} ?? 0")).unwrap_err().code,
        codes::FUEL
    );
}

#[test]
fn repeat_charges_each_copy_in_bounded_chunks() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run(r#"x=repeat("😀",250000)"#).unwrap();
    engine.set_fuel(4);
    assert_eq!(engine.run("repeat(x,1)").unwrap_err().code, codes::FUEL);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.run(r#"x=repeat("😀",250000)"#).unwrap();
    engine.set_fuel(4);
    assert_eq!(
        engine.run("repeat(x,1) ?? 0").unwrap_err().code,
        codes::FUEL
    );
}
