use zyq_core::{codes, Diagnostic, Engine, Value};
use zyq_std::{capability_for, install};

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

#[test]
fn monotonic_ms_never_goes_backwards() {
    let out = eval("a=monotonic_ms(); sleep_ms(30); b=monotonic_ms(); >b>=a+20").unwrap();
    assert_eq!(out, "true");
}

#[test]
fn sleep_ms_range_checked() {
    assert_eq!(eval("sleep_ms(-1)").unwrap_err().code, codes::RANGE);
    assert_eq!(eval("sleep_ms(2147483648)").unwrap_err().code, codes::RANGE);
}

#[test]
fn time_needs_no_capability() {
    assert_eq!(capability_for("sleep_ms"), None);
    assert_eq!(capability_for("monotonic_ms"), None);
}
