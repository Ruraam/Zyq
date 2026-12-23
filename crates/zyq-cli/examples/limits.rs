//! Demonstrates the embedding limits: fuel, deadline, accounted memory and
//! call depth all stop a runaway program with a structured diagnostic.
//!
//! Run with: `cargo run -p zyq-cli --example limits`

use std::time::Duration;

use zyq_core::Engine;
use zyq_std::install;

fn main() {
    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_fuel(10_000);
    let diagnostic = engine.run("while true {}").unwrap_err();
    println!("fuel: {}", diagnostic.code);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_deadline_after(Duration::from_millis(20));
    let diagnostic = engine.run("while true {}").unwrap_err();
    println!("deadline: {}", diagnostic.code);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_memory_limit(Some(16 * 1024));
    let diagnostic = engine.run("a=[1]; i:1..100000 { a=[a] }").unwrap_err();
    println!("memory: {}", diagnostic.code);

    let mut engine = Engine::new();
    install(&mut engine);
    engine.set_max_call_depth(8);
    let diagnostic = engine
        .run("f(n)=if n==0 {0} else {f(n-1)}; >f(100)")
        .unwrap_err();
    println!("depth: {}", diagnostic.code);
}
