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
