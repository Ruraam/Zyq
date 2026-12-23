//! B5 math primitives: M01–M04 plus budget regressions.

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
fn m01_clamp() {
    assert_eq!(ok(">clamp(15,0,10), clamp(5,0,10)"), "10 5");
    assert_eq!(error("clamp(5,10,0)").code, codes::RANGE);
    assert_eq!(ok(">clamp(1.5,0,10), type(clamp(1.5,0,10))"), "1.5 float");
    assert_eq!(
        ok(">clamp(9007199254740993,9007199254740992.0,1e19), type(clamp(9007199254740993,9007199254740992.0,1e19))"),
        "9007199254740993 int"
    );
    assert_eq!(
        ok(">clamp(-9223372036854775808,-9223372036854775808.0,0), type(clamp(-9223372036854775808,-9223372036854775808.0,0))"),
        "-9223372036854775808 int"
    );
    assert_eq!(
        error("x=1e308*10.0; n=x-x; clamp(n,0,1)").code,
        codes::DOMAIN
    );
}

#[test]
fn m02_sign() {
    assert_eq!(ok(">sign(-3), sign(0), sign(3)"), "-1 0 1");
    assert_eq!(ok(">sign(-0.0), sign(0.0)"), "0 0");
    assert_eq!(ok(">sign(1e308*10), sign(-1e308*10)"), "1 -1");
    assert_eq!(ok(">type(sign(1.5))"), "int");
    assert_eq!(error("x=1e308*10.0; n=x-x; sign(n)").code, codes::DOMAIN);
}

#[test]
fn m03_mean_r02_table() {
    assert_eq!(ok(">mean([1,2,3,4])"), "2.5");
    assert_eq!(error("mean([])").code, codes::EMPTY);
    assert_eq!(error("mean([1,\"a\"])").code, codes::TYPE);
    // Strict left-to-right order, no reassociation.
    assert_eq!(ok(">mean([1e16,1,-1e16])"), "0.0");
    // Non-finite normative table.
    assert_eq!(ok("x=1e308*10.0; n=x-x; >mean([n,1])"), "nan");
    assert_eq!(ok(">mean([1e308*10,1])"), "inf");
    assert_eq!(ok(">mean([1e308*10,-1e308*10])"), "nan");
    assert_eq!(ok(">mean([1e308,1e308])"), "inf");
    // Finite accumulation overflows to +inf, then -inf gives NaN.
    assert_eq!(ok(">mean([1e308,1e308,-1e308*10])"), "nan");
}

#[test]
fn m03_mean_is_o1_and_respects_limits() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(1024));
    engine.run(">mean(1..100000)").unwrap();
    assert_eq!(engine.emitted_lines(), vec!["50000.5"]);
}

#[test]
fn m04_gcd_lcm() {
    assert_eq!(
        ok(">gcd(12,18), gcd(0,0), gcd(-12,18), gcd(12,-18)"),
        "6 0 6 6"
    );
    assert_eq!(ok(">lcm(4,6), lcm(0,5), lcm(-4,6)"), "12 0 12");
    assert_eq!(error("gcd(-9223372036854775808,0)").code, codes::OVERFLOW);
    assert_eq!(error("lcm(-9223372036854775808,1)").code, codes::OVERFLOW);
    assert_eq!(error("gcd(1.5,2)").code, codes::TYPE);
    assert_eq!(ok(">gcd(9223372036854775807,9223372036854775806)"), "1");
    assert_eq!(error("lcm(9223372036854775807,2)").code, codes::OVERFLOW);
}

#[test]
fn math_budgets_are_cooperative_and_never_recovered() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    assert_eq!(engine.run("mean(1..100000)").unwrap_err().code, codes::FUEL);
    engine.set_fuel(4);
    assert_eq!(
        engine.run("mean(1..100000) ?? 0").unwrap_err().code,
        codes::FUEL
    );

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(4);
    assert_eq!(
        engine
            .run("gcd(7540113804746346429,4660046610375530309)")
            .unwrap_err()
            .code,
        codes::FUEL
    );

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_deadline(std::time::Instant::now());
    assert_eq!(engine.run("mean(1..10)").unwrap_err().code, codes::DEADLINE);
}

#[test]
fn mean_deadline_is_checked_during_processing() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_deadline_after(std::time::Duration::from_millis(1));
    assert_eq!(
        engine.run("mean(1..5000000)").unwrap_err().code,
        codes::DEADLINE
    );
}
