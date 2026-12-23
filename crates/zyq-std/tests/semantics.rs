//! Integration tests for the standard library and the engine semantics.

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
fn normative_corpus_valid_programs() {
    let cases = [
        (">2+3*4", "14"),
        (">+/(2..100..2)^2", "171700"),
        ("a=[3,1,4,1,5]; >+/(a|?(_%2==0)|(_^2))", "16"),
        (">[1,2,3]==[1,2,4]", "false"),
        (">eq([1,2,3],[1,2,4])", "[true, true, false]"),
        ("a=[1,5,2,8]; >a[a>3]", "[5, 8]"),
        (
            "counter()={ n=0; ()->{ n=n+1; n } }; c=counter(); >c(),c(),c()",
            "1 2 3",
        ),
        (
            ">len(1..1000000000), (1..1000000000)[500]",
            "1000000000 501",
        ),
        (">fold((_1-_2),[10,1,2])", "7"),
        (">-2^2, 2^-2, 2^3^2, 0^0", "-4 0.25 512 1"),
        (
            "x=-9223372036854775808; >x/-1, x%-1",
            "9223372036854775808.0 0",
        ),
        (
            "fib(n)=if n<2 {n} else {fib(n-1)+fib(n-2)}; >fib(15)",
            "610",
        ),
        (">sort(unique([5,2,5,1]))", "[1, 2, 5]"),
        ("a=[10,20]; b=1; >a|(_*10)+b", "[101, 201]"),
        (">1..5|(_*_)", "[1, 4, 9, 16, 25]"),
        (
            "fs=[]; i:1..3 append(fs,()->i); >fs[0](),fs[1](),fs[2]()",
            "1 2 3",
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(ok(source), expected, "{source}");
    }
}

#[test]
fn normative_corpus_invalid_programs() {
    let cases = [
        ("if 1 { >\"oui\" }", codes::TYPE),
        (">9223372036854775807+1", codes::OVERFLOW),
        ("a=[1]; >a|_*2", codes::PLACEHOLDER),
        (">(_+_1)", codes::PLACEHOLDER),
        (">1..10..0", codes::RANGE),
        (">[1,2]+[1,2,3]", codes::LENGTH),
        ("x=-9223372036854775808; >x//-1", codes::OVERFLOW),
        (">9223372036854775808", codes::LITERAL),
        (">1/0", codes::DIVZERO),
        ("const x=1; x=2", codes::CONST),
        (">inconnu", codes::UNDEFINED),
        ("a=[1,2]; i:a { append(a,3) }", codes::MUTATION),
        ("x=1 y=2", codes::SYNTAX),
        (">1 2", codes::SYNTAX),
    ];
    for (source, expected) in cases {
        assert_eq!(error(source).code, expected, "{source}");
    }
    assert_eq!(ok("a=[1,2]; s=0; i:a { s=s+i; a=[9] }; >s"), "3");
}

#[test]
fn huge_ranges_are_not_materialized() {
    // These would take unbounded time/memory if a range were collected.
    assert_eq!(ok("len(1..1000000000)"), "1000000000");
    assert_eq!(ok("(1..1000000000)[999999999]"), "1000000000");
    assert_eq!(ok("first(1..1000000000|(_*2))"), "2");
    assert_eq!(ok("list(take(3,1..1000000000|(_*2)))"), "[2, 4, 6]");
    assert_eq!(ok("+/(1..1000000)"), "500000500000");
}

#[test]
fn sequences_reiterate_and_repeat_effects() {
    assert_eq!(
        ok("acc=[]; s=1..3|(append(acc,_)); count(s); count(s); >len(acc)"),
        "6"
    );
}

#[test]
fn captures_are_read_at_iteration_time() {
    assert_eq!(ok("x=1; s=1..3|(_+x); x=10; >list(s)"), "[11, 12, 13]");
}

#[test]
fn functions_are_hoisted_for_mutual_recursion() {
    assert_eq!(
        ok("even(n)=if n==0 {true} else {odd(n-1)}; odd(n)=if n==0 {false} else {even(n-1)}; >even(10), odd(10)"),
        "true false"
    );
}

#[test]
fn local_shadows_and_assignment_targets_the_nearest_binding() {
    assert_eq!(ok("x=1; f()={ x=2; local x=3; x }; >f(), x"), "3 2");
}

#[test]
fn const_binding_is_frozen_but_collection_contents_are_mutable() {
    assert_eq!(ok("const a=[1]; append(a,2); >a"), "[1, 2]");
    assert_eq!(error("const x=1; x=2").code, codes::CONST);
}

#[test]
fn loops_handle_break_and_continue() {
    assert_eq!(
        ok("s=0; i:1..10 { if i==3 { continue }; if i==6 { break }; s=s+i }; >s"),
        "12"
    );
    assert_eq!(ok("i=0; s=0; while i<5 { i=i+1; s=s+i }; >s"), "15");
}

#[test]
fn reassigning_a_loop_source_does_not_affect_the_iteration() {
    assert_eq!(ok("a=[1,2]; s=0; i:a { s=s+i; a=[9] }; >s"), "3");
}

#[test]
fn dictionaries_basic_semantics() {
    assert_eq!(
        ok("d={\"a\":1,\"b\":2}; >d[\"a\"], get(d,\"z\",9), keys(d), values(d), items(d)"),
        "1 9 [\"a\", \"b\"] [1, 2] [[\"a\", 1], [\"b\", 2]]"
    );
    assert_eq!(ok("d={1:\"a\"}; >get(d,1.0,\"z\")"), "a");
    assert_eq!(error("d={\"a\":1}; >d[\"z\"]").code, codes::KEY);
}

#[test]
fn coalesce_recovers_operational_errors_and_records_them() {
    assert_eq!(
        ok("x=([1][5]) ?? 42; >x, last_error()[\"code\"]"),
        "42 E_INDEX"
    );
    assert_eq!(ok(">none ?? 7"), "7");
}

#[test]
fn conditions_require_real_booleans() {
    assert_eq!(error("if 1 { >1 }").code, codes::TYPE);
}

#[test]
fn string_interpolation_is_evaluated() {
    assert_eq!(ok("x=2; >\"a{x+1}b\""), "a3b");
}

#[test]
fn range_direction_and_step() {
    assert_eq!(
        ok(">list(10..1..-2), list(1..10..-1)"),
        "[10, 8, 6, 4, 2] []"
    );
}

#[test]
fn structural_equality_is_scalar_and_order_insensitive_for_dicts() {
    assert_eq!(
        ok(">1==1.0, [1,[2]]==[1.0,[2]], {\"a\":1,\"b\":2}=={\"b\":2,\"a\":1}"),
        "true true true"
    );
    assert_eq!(error(">1==true").code, codes::TYPE);
}

#[test]
fn eq_is_elementwise_and_requires_equal_lengths() {
    assert_eq!(ok(">eq([1,2],[1,3])"), "[true, false]");
    assert_eq!(error(">eq([1],[1,2])").code, codes::LENGTH);
}

#[test]
fn division_modulo_and_power_semantics() {
    assert_eq!(ok(">7//2, -7//2, 7%2, -7%2, 7%-2"), "3 -4 1 1 -1");
    assert_eq!(ok(">2^-1"), "0.5");
    assert_eq!(error(">0^-1").code, codes::DIVZERO);
}

#[test]
fn higher_order_placeholders() {
    assert_eq!(ok(">map((_*2),[1,2])"), "[2, 4]");
    assert_eq!(ok(">filter((_>1),[1,2,3])"), "[2, 3]");
    assert_eq!(ok(">fold((_1-_2),[10,1,2])"), "7");
    assert_eq!(ok(">any([1,2,3],(_>2)), all([1,2,3],(_>0))"), "true true");
}

#[test]
fn sorting_and_extrema() {
    assert_eq!(ok(">min([3,1,2]), max([3,1,2])"), "1 3");
    assert_eq!(error(">sort([1,\"a\"])").code, codes::TYPE);
}

#[test]
fn copy_is_shallow_and_preserves_self_reference() {
    assert_eq!(
        ok("a=[1,[2]]; b=copy(a); append(b,3); >a, b"),
        "[1, [2]] [1, [2], 3]"
    );
    assert_eq!(ok("a=[[1]]; b=copy(a); b[0][0]=9; >a[0][0]"), "9");
    assert_eq!(ok("a=[]; append(a,a); b=copy(a); >b==b[0]"), "true");
}

#[test]
fn take_and_drop() {
    assert_eq!(
        ok(">list(take(3,1..10)), list(drop(3,1..5))"),
        "[1, 2, 3] [4, 5]"
    );
}

#[test]
fn group_by_preserves_key_order() {
    assert_eq!(ok(">group_by([1,2,3,4],(_%2))"), "{1: [1, 3], 0: [2, 4]}");
}

#[test]
fn range_bounds_are_evaluated_once() {
    assert_eq!(
        ok("n=0; f()={n=n+1; n}; r=f()..f(); >list(r), n"),
        "[1, 2] 2"
    );
}

#[test]
fn membership_and_len_are_cheap_on_huge_ranges() {
    assert_eq!(ok(">500 in 1..1000000000"), "true");
    assert_eq!(ok(">len(\"ééx\")"), "3");
}

#[test]
fn slices_and_mask_indices() {
    assert_eq!(ok(">[1,2,3,4][1..2]"), "[2, 3]");
    assert_eq!(ok(">\"abcd\"[1..2]"), "bc");
}

#[test]
fn negative_zero_and_nan() {
    assert_eq!(ok(">-0.0, 0.0"), "-0.0 0.0");
    assert_eq!(ok("x=1e308*10; >x-x==x-x"), "false");
}

#[test]
fn list_equality_length_mismatch_is_false_not_an_error() {
    assert_eq!(ok(">[1]==[1,2]"), "false");
}

#[test]
fn call_group_in_pipe_stage() {
    assert_eq!(ok(">[\"ax\",\"b\"]|contains(_,\"a\")"), "[true, false]");
}

#[test]
fn split_rejects_an_empty_separator() {
    assert_eq!(error(">split(\"abc\",\"\")").code, codes::RANGE);
}

#[test]
fn lazy_errors_are_observable_when_the_element_is_pulled() {
    // The first element is fine; the second divides by zero.
    assert_eq!(ok(">first(1..3|(10//(_-2)))"), "-10");
    assert_eq!(error(">count(1..3|(10//(_-2)))").code, codes::DIVZERO);
}

#[test]
fn conversions_at_numeric_limits() {
    assert_eq!(error(">1e999").code, codes::LITERAL);
    assert_eq!(error(">float(\"1e999\")").code, codes::CONVERT);
    assert_eq!(error(">num(\"1e999\")").code, codes::CONVERT);
    assert_eq!(error(">int(1e300)").code, codes::CONVERT);
    assert_eq!(
        ok(">int(1e18), float(3), num(\"42\"), num(\"4.5\")"),
        "1000000000000000000 3.0 42 4.5"
    );
    assert_eq!(ok(">int(-1e18)"), "-1000000000000000000");
}

#[test]
fn int_float_comparisons_are_exact_beyond_2_53() {
    assert_eq!(ok(">9007199254740993 == 9007199254740992.0"), "false");
    assert_eq!(ok(">9007199254740993 > 9007199254740992.0"), "true");
    assert_eq!(ok(">9007199254740992 == 9007199254740992.0"), "true");
    assert_eq!(ok(">9223372036854775807 > 9223372036854775808.0"), "false");
    assert_eq!(
        ok(">-9223372036854775808 == -9223372036854775808.0"),
        "true"
    );
}

#[test]
fn copy_of_cyclic_dicts_points_direct_self_reference_to_the_copy() {
    assert_eq!(
        ok("d={}; d[\"self\"]=d; c=copy(d); >c==c[\"self\"], c[\"self\"]==c"),
        "true true"
    );
    // Indirect cycles through nested collections still reference the original.
    assert_eq!(
        ok("d={}; e={\"d\":d}; d[\"e\"]=e; c=copy(d); >c[\"e\"][\"d\"]==d"),
        "true"
    );
}

#[test]
fn huge_counts_clamp_instead_of_truncating() {
    assert_eq!(ok(">take(9223372036854775807,[1,2,3])"), "[1, 2, 3]");
    assert_eq!(ok(">drop(9223372036854775807,[1,2,3])"), "[]");
    assert_eq!(ok(">take(9223372036854775807,\"abc\")"), "abc");
    assert_eq!(ok(">drop(9223372036854775807,\"abc\")"), "");
    assert_eq!(ok(">count(take(9223372036854775807,1..10))"), "10");
    assert_eq!(ok(">count(drop(9223372036854775807,1..10))"), "0");
}

#[test]
fn ranges_at_i64_limits() {
    assert_eq!(
        ok(">first(-9223372036854775808..9223372036854775807), last(-9223372036854775808..9223372036854775807)"),
        "-9223372036854775808 9223372036854775807"
    );
    assert_eq!(
        ok(">first(9223372036854775807..-9223372036854775808..-1), last(9223372036854775807..-9223372036854775808..-1)"),
        "9223372036854775807 -9223372036854775808"
    );
    assert_eq!(
        error(">len(-9223372036854775808..9223372036854775807)").code,
        codes::OVERFLOW
    );
    assert_eq!(
        ok(">list(-9223372036854775808..-9223372036854775806)"),
        "[-9223372036854775808, -9223372036854775807, -9223372036854775806]"
    );
}

#[test]
fn coalesce_categories_and_laziness() {
    for (program, expected) in [
        (r#">num("x") ?? 0"#, "0"),
        (r#"d={"a":1}; >d["z"] ?? 1"#, "1"),
        (">[1][5] ?? 2", "2"),
        (">none ?? 7", "7"),
        (">none ?? none ?? 3", "3"),
    ] {
        assert_eq!(ok(program), expected, "{program}");
    }
    for program in [
        r#">1+"a" ?? 0"#,
        ">inconnu ?? 0",
        ">1/0 ?? 0",
        ">9223372036854775807+1 ?? 0",
        "f(x)=x; >f() ?? 0",
    ] {
        assert!(eval(program).is_err(), "{program} must not be recovered");
    }
    assert_eq!(ok("x=0; f()={x=x+1; 5}; v=1 ?? f(); >x"), "0");
    assert_eq!(ok("x=0; f()={x=x+1; 5}; v=none ?? f(); >x"), "1");
}

#[test]
fn dictionary_key_identity_at_numeric_boundaries() {
    assert_eq!(
        ok(r#"d={9007199254740992:"a"}; >d[9007199254740992.0]"#),
        "a"
    );
    assert_eq!(
        error(r#"d={9007199254740993:"a"}; >d[9007199254740992.0]"#).code,
        codes::KEY
    );
    assert_eq!(
        ok(r#"d={-9223372036854775808:"a"}; >d[-9223372036854775808.0]"#),
        "a"
    );
    assert_eq!(
        ok(r#"d={9223372036854775807:"a"}; >get(d,9223372036854775808.0,"missing")"#),
        "missing"
    );
    assert_eq!(ok(r#"d={0:"a"}; >d[-0.0], d[0.0]"#), "a a");
    assert_eq!(
        ok(r#"d={1:"a",1.0:"b"}; >keys(d), values(d)"#),
        "[1] [\"b\"]"
    );
    assert_eq!(
        error("x=1e308*10; nan=x-x; d={}; d[nan]=1").code,
        codes::KEY_TYPE
    );
}

#[test]
fn dictionary_cycles_equality_display_aliasing_and_mutation() {
    assert_eq!(
        ok("a={}; a[\"self\"]=a; b={}; b[\"self\"]=b; >a==b"),
        "true"
    );
    assert_eq!(
        ok("a={}; a[\"self\"]=a; b={}; b[\"self\"]=b; a[\"v\"]=1; b[\"v\"]=2; >a==b"),
        "false"
    );
    assert_eq!(ok("a={}; a[\"self\"]=a; >a"), "{\"self\": {...}}");
    assert_eq!(
        ok("d={\"a\":1}; e=d; e[\"b\"]=2; >d"),
        "{\"a\": 1, \"b\": 2}"
    );
    assert_eq!(
        error("d={\"a\":1}; i:d { d[\"b\"]=2 }").code,
        codes::MUTATION
    );
    assert_eq!(
        ok("d={\"a\":1}; d[\"a\"]=9; >keys(d), values(d)"),
        "[\"a\"] [9]"
    );
}

#[test]
fn bool_and_int_keys_coexist_as_distinct_keys() {
    assert_eq!(
        ok("d={}; d[true]=1; d[1]=2; >d[true], d[1], get(d,true,0), get(d,1,0)"),
        "1 2 1 2"
    );
    assert_eq!(
        ok("d={true:1}; >get(d,1,99), 1 in d, true in d"),
        "99 false true"
    );
    assert_eq!(ok(">group_by([true,1],(_))"), "{true: [true], 1: [1]}");
    assert_eq!(ok(">unique([true,1])"), "[true, 1]");
    assert_eq!(ok(">{true:1}=={1:1}, {true:1}=={true:1}"), "false true");
    assert_eq!(error(">true==1").code, codes::TYPE);
    assert_eq!(ok(r#"d={1:"a"}; >d[1.0]"#), "a");
}

#[test]
fn fuel_covers_long_native_operations() {
    for program in [
        ">count(1..100000)",
        ">+/(1..100000)",
        ">len(list(1..100000))",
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
}

#[test]
fn memory_limit_covers_one_instruction_materialization() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        engine.run("a=list(1..100000)").unwrap_err().code,
        codes::MEMORY
    );

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    engine.run("a=[1]; >len(a)").unwrap();
    assert_eq!(engine.emitted_lines(), vec!["1"]);
}

#[test]
fn join_path_respects_budgets() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(r#"parts=["a"]; i:1..10000 { append(parts,"b") }"#)
        .unwrap();
    engine.set_fuel(4);
    assert_eq!(
        engine.run("join_path(parts)").unwrap_err().code,
        codes::FUEL
    );
    engine.set_fuel(4);
    assert_eq!(
        engine.run(r#"join_path(parts) ?? "x""#).unwrap_err().code,
        codes::FUEL
    );
    engine.set_fuel(1_000_000);
    engine.set_memory_limit(Some(1024));
    assert_eq!(
        engine.run("join_path(parts)").unwrap_err().code,
        codes::MEMORY
    );
}

#[test]
fn dirname_result_is_accounted() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.run(r#"p=repeat("a/",100000)"#).unwrap();
    engine.set_memory_limit(Some(1024));
    assert_eq!(engine.run("dirname(p)").unwrap_err().code, codes::MEMORY);
}

#[test]
fn join_path_empty_components() {
    assert_eq!(
        ok(r#">join_path(["a","","b"]), len(join_path(["",""]))"#),
        "a/b 0"
    );
}

#[test]
fn join_path_honors_a_deadline_during_processing() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(r#"parts=[]; i:1..300000 { append(parts,"abcdef") }"#)
        .unwrap();
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(
        engine.run("join_path(parts)").unwrap_err().code,
        codes::DEADLINE
    );
}

#[test]
fn join_path_charges_every_pass_even_for_empty_components() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(r#"parts=[]; i:1..10000 { append(parts,"") }"#)
        .unwrap();
    engine.set_fuel(100);
    assert_eq!(
        engine.run("join_path(parts)").unwrap_err().code,
        codes::FUEL
    );
    engine.set_fuel(100);
    assert_eq!(
        engine.run("join_path(parts) ?? []").unwrap_err().code,
        codes::FUEL
    );
}

#[test]
fn join_path_deadline_covers_empty_components() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine
        .run(r#"parts=[]; i:1..500000 { append(parts,"") }"#)
        .unwrap();
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(
        engine.run("join_path(parts)").unwrap_err().code,
        codes::DEADLINE
    );
    assert_eq!(
        engine.run("join_path(parts) ?? []").unwrap_err().code,
        codes::DEADLINE
    );
}
