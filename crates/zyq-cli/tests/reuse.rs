use zyq_core::interp::EvalOutcome;
use zyq_core::{Engine, Value};

#[test]
fn engine_reusable_after_budget_error_in_copy_native() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);

    engine.set_fuel(10);
    let err = engine.eval_source("reverse(list(0..10000))").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::FUEL);

    engine.set_fuel(u64::MAX);
    let out = engine.eval_source("reverse([1,2,3])").unwrap();
    assert!(matches!(out, EvalOutcome::Value(Value::List(_))));
    if let EvalOutcome::Value(Value::List(obj)) = out {
        let items = obj.items().borrow().clone();
        assert!(matches!(
            items.as_slice(),
            [Value::Int(3), Value::Int(2), Value::Int(1)]
        ));
    }
}

#[test]
fn drop_string_skip_path_respects_fuel_and_engine_reusable() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);

    // Setup: create a large string (no tight fuel limit).
    let setup = engine
        .eval_source("s = repeat(\"a\", 20000)\nlen(s)")
        .unwrap();
    assert!(matches!(setup, EvalOutcome::Value(Value::Int(20000))));

    // Drop almost everything: the skip loop must checkpoint (not only write loop).
    engine.set_fuel(10);
    let err = engine.eval_source("drop(19999, s)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::FUEL);

    // Engine remains reusable.
    engine.set_fuel(u64::MAX);
    let out = engine.eval_source("drop(3, \"héllo\")").unwrap();
    if let EvalOutcome::Value(Value::Str(st)) = out {
        assert_eq!(st.text, "lo");
    } else {
        panic!("expected string");
    }
}

#[test]
fn drop_string_skip_path_respects_deadline() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);
    // Setup before deadline: build a long string so skip traversal dominates.
    let _ = engine
        .eval_source("s = repeat(\"a\", 4000000)\nlen(s)")
        .unwrap();

    // Short future deadline: entry/checks can pass, but skipping ~4M chars must hit deadline.
    engine.set_deadline(std::time::Instant::now() + std::time::Duration::from_millis(2));
    let err = engine.eval_source("drop(3999999, s)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::DEADLINE);
}

#[test]
fn take_drop_empty_result_do_not_reject_huge_source_by_pre_hint() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);
    engine.set_memory_limit(Some(1024 * 1024));

    let _ = engine
        .eval_source("s = repeat(\"a\", 200000)\nlen(s)")
        .unwrap();

    // Tighten limit below source size: old source-sized pre-hint would reject; empty result should not.
    engine.set_memory_limit(Some(64 * 1024));

    let out = engine.eval_source("take(0, s)").unwrap();
    if let EvalOutcome::Value(Value::Str(st)) = out {
        assert_eq!(st.text, "");
    } else {
        panic!("expected string");
    }

    let out = engine.eval_source("drop(200000, s)").unwrap();
    if let EvalOutcome::Value(Value::Str(st)) = out {
        assert_eq!(st.text, "");
    } else {
        panic!("expected string");
    }
}
