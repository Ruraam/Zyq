//! B1 native JSON tests: J01–J09, R01 and RFC 8259 edge cases.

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
fn j01_object_maps_to_dict() {
    assert_eq!(ok(r#">from_json("\{\"a\":1}")"#), r#"{"a": 1}"#);
}

#[test]
fn j02_i64_is_exact_beyond_2_53() {
    assert_eq!(ok(r#">from_json("9007199254740993")"#), "9007199254740993");
}

#[test]
fn j03_duplicate_keys_are_refused() {
    let diagnostic = error(r#"from_json("\{\"a\":1,\"a\":2}")"#);
    assert_eq!(diagnostic.code, codes::JSON);
    assert!(
        diagnostic.message.contains("byte 7"),
        "{}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("duplicate"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn j04_read_errors_are_recoverable() {
    assert_eq!(ok(r#">from_json("bad") ?? "fb""#), "fb");
    assert_eq!(
        ok(r#">from_json("bad") ?? "fb"; >last_error()["code"]"#),
        "fb\nE_JSON"
    );
}

#[test]
fn j05_nan_is_refused_never_null() {
    let diagnostic = error("x=1e308*10.0; n=x-x; to_json(n)");
    assert_eq!(diagnostic.code, codes::JSON);
    assert!(!diagnostic.recoverable);
    // The fallback is not used for a programming error.
    assert_eq!(
        error("x=1e308*10.0; n=x-x; to_json(n) ?? \"fb\"").code,
        codes::JSON
    );
}

#[test]
fn j06_cycles_are_refused() {
    let diagnostic = error(r#"d={}; d["self"]=d; to_json(d)"#);
    assert_eq!(diagnostic.code, codes::JSON);
    assert!(!diagnostic.recoverable);
}

#[test]
fn j07_non_string_keys_are_refused() {
    let diagnostic = error(r#"to_json({1:"x"})"#);
    assert_eq!(diagnostic.code, codes::JSON);
    assert!(!diagnostic.recoverable);
}

#[test]
fn j08_round_trip_and_key_order() {
    assert_eq!(
        ok(
            r#"v={"a":[1,2],"b":{"c":true},"z":none}; >from_json(to_json(v))==v, keys(from_json(to_json(v)))"#
        ),
        "true [\"a\", \"b\", \"z\"]"
    );
}

#[test]
fn j09_pretty_uses_two_spaces() {
    assert_eq!(
        ok(r#">to_json_pretty({"a":[1,true]})"#),
        "{\n  \"a\": [\n    1,\n    true\n  ]\n}"
    );
}

#[test]
fn rfc_8259_edges() {
    // Empty containers and primitives.
    assert_eq!(
        ok(r#">from_json("[]"), from_json("\{}"), from_json("null")"#),
        "[] {} none"
    );
    assert_eq!(ok(r#">to_json([]), to_json("\{}")"#), "[] \"{}\"");
    // Escapes, control characters, Unicode and surrogate pairs.
    assert_eq!(
        ok(r#">from_json("\{\"q\":\"a\\\"b\\\\c\\n\\t\",\"u\":\"é\",\"s\":\"\\ud83d\\ude00\"}")"#),
        "{\"q\": \"a\\\"b\\\\c\\n\\t\", \"u\": \"é\", \"s\": \"😀\"}"
    );
    assert_eq!(ok(r#">to_json({"q":"a\"b\\c\n"})"#), r#"{"q":"a\"b\\c\n"}"#);
    // Floats keep their type through the round-trip.
    assert_eq!(ok(r#">to_json(from_json("[1,2.5,3.0]"))"#), "[1,2.5,3.0]");
    assert_eq!(
        ok(r#">from_json(to_json([0.5,-0.0,3.0]))==[0.5,-0.0,3.0]"#),
        "true"
    );
    // Trailing content, out-of-range integers and non-finite numbers.
    assert_eq!(error(r#"from_json("\{} garbage")"#).code, codes::JSON);
    assert_eq!(
        error(r#"from_json("99999999999999999999")"#).code,
        codes::JSON
    );
    assert_eq!(error(r#"from_json("1e999")"#).code, codes::JSON);
    assert_eq!(error(r#"from_json("01")"#).code, codes::JSON);
    assert_eq!(error(r#"from_json("[1,]")"#).code, codes::JSON);
    // Values that are not JSON data.
    assert_eq!(error("to_json(1..3)").code, codes::JSON);
    assert_eq!(error("to_json(1..3|(_))").code, codes::JSON);
}

#[test]
fn depth_limit_is_a_resource_error() {
    let deep = format!("{}1{}", "[".repeat(200), "]".repeat(200));
    let program = format!(r#"from_json("{deep}")"#);
    let diagnostic = error(&program);
    assert_eq!(diagnostic.code, codes::DEPTH);
    assert!(!diagnostic.recoverable);

    let diagnostic = error("a=1; i:1..200 { a=[a] }; to_json(a)");
    assert_eq!(diagnostic.code, codes::DEPTH);
    assert!(!diagnostic.recoverable);
}

fn huge_array_program() -> String {
    let json = format!("[{}]", "1,".repeat(100_000) + "1");
    format!(r#"from_json("{json}")"#)
}

#[test]
fn resource_limits_keep_their_own_codes() {
    let program = huge_array_program();

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    let diagnostic = engine.run(&program).unwrap_err();
    assert_eq!(diagnostic.code, codes::FUEL);
    assert!(!diagnostic.recoverable);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_deadline(std::time::Instant::now());
    let diagnostic = engine.run(&program).unwrap_err();
    assert_eq!(diagnostic.code, codes::DEADLINE);
    assert!(!diagnostic.recoverable);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    let diagnostic = engine.run(&program).unwrap_err();
    assert_eq!(diagnostic.code, codes::MEMORY);
    assert!(!diagnostic.recoverable);
}

#[test]
fn coalesce_never_hides_programming_or_resource_errors() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    let diagnostic = engine
        .run(&format!("{} ?? 0", huge_array_program()))
        .unwrap_err();
    assert_eq!(diagnostic.code, codes::FUEL);

    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(r#"x=0; f()={x=x+1; "fb"}; v=from_json("1") ?? f(); >x"#)
        .unwrap();
    assert_eq!(engine.emitted_lines(), vec!["0"]);
}

#[test]
fn depth_limit_is_consistent_between_parse_and_serialize() {
    // 128 nested lists round-trip through both directions.
    assert_eq!(
        ok("a=1; i:1..128 { a=[a] }; s=to_json(a); b=from_json(s); >a==b"),
        "true"
    );
    // 129 containers are refused by the serializer.
    assert_eq!(
        error("a=1; i:1..129 { a=[a] }; to_json(a)").code,
        codes::DEPTH
    );
    // 128 nested arrays parse; 129 are refused.
    let deep = format!("{}1{}", "[".repeat(128), "]".repeat(128));
    assert_eq!(ok(&format!(r#">type(from_json("{deep}"))"#)), "list");
    let deeper = format!("{}1{}", "[".repeat(129), "]".repeat(129));
    let diagnostic = error(&format!(r#"from_json("{deeper}")"#));
    assert_eq!(diagnostic.code, codes::DEPTH);
    assert!(!diagnostic.recoverable);
}

#[test]
fn serialization_respects_resource_limits() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run("x=list(1..100000)").unwrap();
    engine.set_fuel(4);
    assert_eq!(engine.run("to_json(x)").unwrap_err().code, codes::FUEL);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.run("x=[1,2,3]").unwrap();
    engine.set_deadline(std::time::Instant::now());
    assert_eq!(
        engine.run("to_json_pretty(x)").unwrap_err().code,
        codes::DEADLINE
    );

    let mut engine = Engine::new();
    install(&mut engine);
    let long = "a".repeat(10_000);
    engine.run(&format!("x={{\"k\":\"{long}\"}}")).unwrap();
    engine.set_memory_limit(Some(1024));
    assert_eq!(engine.run("to_json(x)").unwrap_err().code, codes::MEMORY);

    // Resource diagnostics are never recovered by ??.
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run("x=list(1..100000)").unwrap();
    engine.set_fuel(4);
    assert_eq!(engine.run("to_json(x) ?? 0").unwrap_err().code, codes::FUEL);
}

#[test]
fn error_offsets_point_at_the_offending_byte() {
    let cases = [
        (r#"from_json("[1 2]")"#, 3),
        (r#"from_json("[1,2}")"#, 4),
        (r#"from_json("\{\"a\" 1}")"#, 5),
        (r#"from_json("\{\"a\":1 2}")"#, 7),
        (r#"from_json("\{1:2}")"#, 1),
        (r#"from_json("\"\\q\"")"#, 1),
        (r#"from_json("\"\\u12x4\"")"#, 5),
        (r#"from_json("\"\\udc00\"")"#, 1),
        (r#"from_json("[1")"#, 2),
    ];
    for (program, offset) in cases {
        let diagnostic = error(program);
        assert_eq!(diagnostic.code, codes::JSON, "{program}");
        assert!(
            diagnostic.message.contains(&format!("byte {offset}")),
            "{program}: expected byte {offset}, got {}",
            diagnostic.message
        );
    }
}
