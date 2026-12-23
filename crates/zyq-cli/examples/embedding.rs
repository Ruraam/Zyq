//! Minimal embedding example: create an instance, register a host native
//! function, evaluate code, convert the result, and observe `exit` as a
//! signal handed back to the host (the host keeps running).
//!
//! Run with: `cargo run -p zyq-cli --example embedding`

use zyq_core::{Capability, Diagnostic, Engine, EvalOutcome, Span, Value};
use zyq_std::install;

fn host_double(_engine: &mut Engine, args: &[Value], span: Span) -> Result<Value, Diagnostic> {
    match &args[0] {
        Value::Int(i) => Ok(Value::Int(i * 2)),
        other => Err(Diagnostic::runtime(
            "E_TYPE",
            format!("double expects an int, got {}", other.type_name()),
            span,
        )),
    }
}

fn main() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.grant_capabilities([Capability::Args]);
    engine.register_native("double", 1, Some(1), host_double);

    let outcome = engine
        .eval_source("x=[1,2,3]; >x|double; len(x)")
        .expect("valid ZYQ program");
    println!("emitted = {:?}", engine.emitted_lines());
    match outcome {
        EvalOutcome::Value(value) => {
            println!("value = {}", engine.format_value(&value).expect("format"));
            println!(
                "host = {:?}",
                engine.to_host_value(&value).expect("host conversion")
            );
        }
        EvalOutcome::Exit(signal) => println!("unexpected exit {}", signal.0),
    }

    match engine.eval_source("exit(3)").expect("valid exit") {
        EvalOutcome::Exit(signal) => {
            println!("exit signal = {} (host still alive)", signal.0)
        }
        EvalOutcome::Value(value) => println!("unexpected value {value:?}"),
    }

    engine.teardown();
    println!("done");
}
