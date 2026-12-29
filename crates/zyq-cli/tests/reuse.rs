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
        .eval_source("s = repeat(\"a\", 12000000)\nlen(s)")
        .unwrap();

    // Short future deadline: entry/checks can pass, but skipping ~12M chars must hit deadline.
    engine.set_deadline(std::time::Instant::now() + std::time::Duration::from_millis(1));
    let err = engine.eval_source("drop(11999999, s)").unwrap_err();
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

#[test]
fn map_list_preserves_order_and_engine_reusable_after_fuel() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);

    let out = engine
        .eval_source("double(x) = x * 2\nmap(double, [1,2,3])")
        .unwrap();
    if let EvalOutcome::Value(Value::List(obj)) = out {
        let items = obj.items().borrow().clone();
        assert!(matches!(
            items.as_slice(),
            [Value::Int(2), Value::Int(4), Value::Int(6)]
        ));
    } else {
        panic!("expected list");
    }

    engine.set_fuel(10);
    let err = engine
        .eval_source("id(x) = x\nmap(id, list(0..10000))")
        .unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::FUEL);

    engine.set_fuel(u64::MAX);
    let out = engine
        .eval_source("inc(x) = x + 1\nmap(inc, [0,1])")
        .unwrap();
    if let EvalOutcome::Value(Value::List(obj)) = out {
        let items = obj.items().borrow().clone();
        assert!(matches!(items.as_slice(), [Value::Int(1), Value::Int(2)]));
    } else {
        panic!("expected list");
    }
}

#[test]
fn filter_list_preserves_order_and_predicate_type_error() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);

    let out = engine
        .eval_source("even(x) = x % 2 == 0\nfilter(even, [1,2,3,4,5,6])")
        .unwrap();
    if let EvalOutcome::Value(Value::List(obj)) = out {
        let items = obj.items().borrow().clone();
        assert!(matches!(
            items.as_slice(),
            [Value::Int(2), Value::Int(4), Value::Int(6)]
        ));
    } else {
        panic!("expected list");
    }

    // predicate returns non-bool -> E_TYPE (same as before)
    let err = engine
        .eval_source("id(x) = x\nfilter(id, [1])")
        .unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::TYPE);

    // callback error propagates
    let err = engine
        .eval_source("boom(x) = x / 0\nfilter(boom, [1])")
        .unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::DIVZERO);
}

#[test]
fn map_filter_budget_deadline_with_cheap_callback() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);
    let _ = engine
        .eval_source("id(x) = x\nt(x) = true\nxs = list(0..200000)\nlen(xs)")
        .unwrap();

    // Fuel: cheap callback, but bounded checkpoints/ticks must stop it.
    engine.set_fuel(50);
    let err = engine.eval_source("map(id, xs)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::FUEL);

    engine.set_fuel(u64::MAX);
    engine.set_fuel(50);
    let err = engine.eval_source("filter(t, xs)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::FUEL);

    // Engine reusable after budget error.
    engine.set_fuel(u64::MAX);
    let out = engine.eval_source("filter(t, [1,2])").unwrap();
    if let EvalOutcome::Value(Value::List(obj)) = out {
        assert!(matches!(
            obj.items().borrow().as_slice(),
            [Value::Int(1), Value::Int(2)]
        ));
    } else {
        panic!("expected list");
    }

    // Deadline: setup done before deadline, cheap callback, large list.
    let _ = engine
        .eval_source("ys = list(0..2000000)\nlen(ys)")
        .unwrap();
    engine.set_deadline(std::time::Instant::now() + std::time::Duration::from_millis(1));
    let err = engine.eval_source("map(id, ys)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::DEADLINE);
}

#[test]
fn map_filter_memory_hint_precedes_output_allocation() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);
    engine.set_memory_limit(Some(8 * 1024 * 1024));
    let _ = engine
        .eval_source("id(x) = x\nt(x) = true\nxs = list(0..20000)\nlen(xs)")
        .unwrap();

    // Tighten below projected output buffer; pre-hint should reject before allocating output.
    engine.set_memory_limit(Some(64 * 1024));
    let err = engine.eval_source("map(id, xs)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::MEMORY);

    let err = engine.eval_source("filter(t, xs)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::MEMORY);
}

#[test]
fn group_by_preserves_order_and_propagates_errors() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);

    let out = engine
        .eval_source("key(x) = x % 2\nxs = [1,2,3,4]\ng = group_by(xs, key)\n[g[1], g[0]]")
        .unwrap();
    if let EvalOutcome::Value(Value::List(obj)) = out {
        let groups = obj.items().borrow().clone();
        assert_eq!(groups.len(), 2);
        if let Value::List(g1) = &groups[0] {
            assert!(matches!(
                g1.items().borrow().as_slice(),
                [Value::Int(1), Value::Int(3)]
            ));
        } else {
            panic!("expected list");
        }
        if let Value::List(g0) = &groups[1] {
            assert!(matches!(
                g0.items().borrow().as_slice(),
                [Value::Int(2), Value::Int(4)]
            ));
        } else {
            panic!("expected list");
        }
    } else {
        panic!("expected list");
    }

    let err = engine
        .eval_source("boom(x) = x / 0\ngroup_by([1], boom)")
        .unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::DIVZERO);
}

#[test]
fn group_by_budget_fuel_deadline_and_reuse() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);
    let _ = engine
        .eval_source("id(x) = x\nxs = list(0..4000)\nlen(xs)")
        .unwrap();

    // Many unique keys => quadratic inner scans; fuel should interrupt.
    engine.set_fuel(200);
    let err = engine.eval_source("group_by(xs, id)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::FUEL);

    // Engine reusable after budget error.
    engine.set_fuel(u64::MAX);
    let out = engine
        .eval_source("id2(x) = x\ngroup_by([1,1,2], id2)[1]")
        .unwrap();
    if let EvalOutcome::Value(Value::List(obj)) = out {
        assert!(matches!(
            obj.items().borrow().as_slice(),
            [Value::Int(1), Value::Int(1)]
        ));
    } else {
        panic!("expected list");
    }

    // Deadline: large unique-key input, short future deadline.
    let _ = engine.eval_source("ys = list(0..20000)\nlen(ys)").unwrap();
    engine.set_deadline(std::time::Instant::now() + std::time::Duration::from_millis(1));
    let err = engine.eval_source("group_by(ys, id)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::DEADLINE);
}

#[test]
fn group_by_memory_limit_is_enforced() {
    let mut engine = Engine::new();
    zyq_std::install(&mut engine);
    engine.set_memory_limit(Some(8 * 1024 * 1024));
    let _ = engine
        .eval_source("id(x) = x\nxs = list(0..20000)\nlen(xs)")
        .unwrap();
    engine.set_memory_limit(Some(64 * 1024));
    let err = engine.eval_source("group_by(xs, id)").unwrap_err();
    assert_eq!(err.code, zyq_core::diagnostic::codes::MEMORY);
}
