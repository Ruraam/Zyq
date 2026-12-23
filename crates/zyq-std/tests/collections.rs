//! B3 collection primitives: C01–C07 and budget regression tests.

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
fn c01_sort_by() {
    assert_eq!(
        ok(r#">sort_by(["bbb","a","cc"],len)"#),
        r#"["a", "cc", "bbb"]"#
    );
    assert_eq!(ok(">sort_by([3,1,2,4],(_%2))"), "[2, 4, 3, 1]");
    assert_eq!(
        ok("x=0; f(n)={x=x+1; n}; >sort_by([3,1,2],f), x"),
        "[1, 2, 3] 3"
    );
    assert_eq!(ok("a=[3,1,2]; sort_by(a,(_)); >a"), "[3, 1, 2]");
    assert_eq!(error(r#"sort_by([1,"a"],(_))"#).code, codes::TYPE);
    assert_eq!(ok(">sort_by([],(_))"), "[]");
}

#[test]
fn c02_flatten_list() {
    assert_eq!(ok(">flatten([1,[2,3],4])"), "[1, 2, 3, 4]");
    assert_eq!(ok(">flatten([[1,[2]],3])"), "[1, [2], 3]");
    assert_eq!(ok(">flatten([[],[1],[]])"), "[1]");
    assert_eq!(ok(r#">flatten([1,[2],"x"])"#), r#"[1, 2, "x"]"#);
    assert_eq!(error("flatten(42)").code, codes::TYPE);
    assert_eq!(ok("a=[]; append(a,a); b=flatten(a); >b[0]==a"), "true");
}

#[test]
fn c04_flatten_lazy_sources() {
    assert_eq!(
        ok(">list(flatten(1..3)), type(flatten(1..3))"),
        "[1, 2, 3] seq"
    );
    assert_eq!(ok(">list(flatten(1..3|(_)))"), "[1, 2, 3]");
    assert_eq!(ok(">list(take(3, flatten(1..1000000000)))"), "[1, 2, 3]");
    assert_eq!(ok(">type(flatten([1]))"), "list");
}

#[test]
fn c05_zip_lists_and_ranges() {
    assert_eq!(ok(r#">zip([1,2],["a","b"])"#), r#"[[1, "a"], [2, "b"]]"#);
    assert_eq!(error("zip([1,2,3],[\"a\"])").code, codes::LENGTH);
    assert_eq!(error("zip(1..3, 1..4)").code, codes::LENGTH);
    assert_eq!(ok(">zip([],[])"), "[]");
    assert_eq!(
        ok(">list(take(3, zip(1..1000000000, 1..1000000000)))"),
        "[[1, 1], [2, 2], [3, 3]]"
    );
}

#[test]
fn c06_enumerate() {
    assert_eq!(ok(r#">enumerate(["a","b"])"#), r#"[[0, "a"], [1, "b"]]"#);
    assert_eq!(
        ok(">list(take(3, enumerate(1..1000000000)))"),
        "[[0, 1], [1, 2], [2, 3]]"
    );
    assert_eq!(ok(">type(enumerate(1..3))"), "seq");
}

#[test]
fn c07_find_first() {
    assert_eq!(ok(">find_first(1..100,(_%7==0))"), "7");
    assert_eq!(ok(">find_first([1,2],(_>5))"), "none");
    assert_eq!(error("find_first([1],(_+1))").code, codes::TYPE);
    assert_eq!(
        ok("x=0; f(n)={x=x+1; n==3}; >find_first(1..10,f), x"),
        "3 3"
    );
    assert_eq!(ok(">find_first([none,1],(_==none))"), "none");
}

#[test]
fn budgets_cover_collection_primitives() {
    for program in [
        "sort_by(1..100000,(_))",
        "list(flatten(1..100000))",
        "count(zip(1..100000,1..100000))",
        "count(enumerate(1..100000))",
        "find_first(1..100000,(_>999999))",
    ] {
        let mut engine = Engine::new();
        install(&mut engine);
        engine.set_fuel(4);
        assert_eq!(
            engine.run(program).unwrap_err().code,
            codes::FUEL,
            "{program}"
        );
    }
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    assert_eq!(
        engine.run("sort_by(1..100000,(_)) ?? []").unwrap_err().code,
        codes::FUEL
    );
}

#[test]
fn memory_limit_covers_collection_materialization() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        engine.run("sort_by(1..100000,(_))").unwrap_err().code,
        codes::MEMORY
    );
}

#[test]
fn zip_deferred_mismatch_has_a_real_message() {
    let diagnostic = error("count(zip(1..3, 1..1000000000|(_)))");
    assert_eq!(diagnostic.code, codes::LENGTH);
    assert!(
        !diagnostic.message.contains("0 and 0"),
        "{}",
        diagnostic.message
    );
    assert!(diagnostic.message.contains("zip"), "{}", diagnostic.message);
}

#[test]
fn sort_by_string_comparisons_are_charged() {
    let long = "a".repeat(100_000);
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(&format!(r#"x="{}"; y="{}b""#, long, long))
        .unwrap();
    engine.set_fuel(4);
    assert_eq!(
        engine.run("sort_by([x,y],(_))").unwrap_err().code,
        codes::FUEL
    );
    engine.set_fuel(4);
    assert_eq!(
        engine.run("sort_by([x,y],(_)) ?? []").unwrap_err().code,
        codes::FUEL
    );
}

#[test]
fn flatten_buffer_is_accounted() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run("sub=list(1..1000)").unwrap();
    engine.set_memory_limit(Some(50 * 1024));
    assert_eq!(
        engine.run("flatten([sub])").unwrap_err().code,
        codes::MEMORY
    );
    assert_eq!(
        engine.run("flatten([sub]) ?? []").unwrap_err().code,
        codes::MEMORY
    );
}

#[test]
fn materialized_branches_consume_the_budget() {
    for program in ["flatten([x])", "zip(x,x)", "enumerate(x)"] {
        let mut engine = Engine::new();
        install(&mut engine);
        engine.run("x=list(1..100000)").unwrap();
        engine.set_fuel(4);
        assert_eq!(
            engine.run(program).unwrap_err().code,
            codes::FUEL,
            "{program}"
        );

        let mut engine = Engine::new();
        install(&mut engine);
        engine.run("x=list(1..100000)").unwrap();
        engine.set_fuel(4);
        assert_eq!(
            engine.run(&format!("{program} ?? []")).unwrap_err().code,
            codes::FUEL,
            "{program}"
        );
    }
}

#[test]
fn flatten_copy_honors_a_deadline_during_processing() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run("x=list(1..1000000)").unwrap();
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(
        engine.run("flatten([x])").unwrap_err().code,
        codes::DEADLINE
    );
}
