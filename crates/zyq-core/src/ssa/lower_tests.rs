use super::{decode, encode, lower_program, verify};
use crate::parser::Parser;

fn lower(src: &str) -> super::Module {
    let program = Parser::parse_program(src).expect("parse");
    let m = lower_program(&program).expect("lower");
    verify(&m).expect("verify");
    let bytes = encode(&m).expect("encode");
    let decoded = decode(bytes.as_bytes()).expect("decode");
    assert_eq!(decoded, m);
    m
}

fn lower_err(src: &str) -> String {
    let program = Parser::parse_program(src).expect("parse");
    lower_program(&program)
        .expect_err("should fail")
        .to_string()
}

#[test]
fn minimal_main_returns_const() {
    let m = lower("main()={ return 42 }");
    assert_eq!(m.entry, "main");
    assert_eq!(m.functions.len(), 1);
    assert_eq!(m.functions[0].name, "main");
    assert_eq!(m.functions[0].ret, super::Type::I64);
}

#[test]
fn fallthrough_expression() {
    let m = lower("main()={ 7 }");
    let json = encode(&m).unwrap();
    assert!(json.contains("\"op\":\"ret\",\"value\":\"%v0\""));
}

#[test]
fn arithmetic_and_neg() {
    let m = lower("main()={ local a = 1; local b = 2; a + b * 3 - -a }");
    verify(&m).unwrap();
}

#[test]
fn comparison_and_if_merge() {
    let m = lower("main()={ local x = 1; if x < 2 { return 10 } else { return 20 } }");
    verify(&m).unwrap();
}

#[test]
fn if_merge_phi() {
    let m = lower("main()={ local x = 0; if true { x = 1 } else { x = 2 }; x }");
    let json = encode(&m).unwrap();
    assert!(json.contains("\"op\":\"condbr\""));
    assert!(json.contains("\"phis\":[{"));
}

#[test]
fn bool_and_or_short_circuit() {
    let m = lower("main()={ local a = true; local b = false; if a and (b or true) { return 1 } else { return 0 } }");
    verify(&m).unwrap();
}

#[test]
fn direct_call() {
    let m = lower("add(a,b)={ a + b }\nmain()={ add(1, 2) }");
    assert_eq!(m.functions[0].name, "add");
    assert_eq!(m.functions[1].name, "main");
    let json = encode(&m).unwrap();
    assert!(json
        .contains("\"op\":\"call\",\"dst\":\"%v2\",\"func\":\"add\",\"args\":[\"%v0\",\"%v1\"]"));
}

#[test]
fn unit_function_call_as_stmt() {
    let m = lower("touch(x)={ return }\nmain()={ touch(1); 0 }");
    let json = encode(&m).unwrap();
    assert!(json.contains("\"op\":\"call\",\"func\":\"touch\""));
}

#[test]
fn dead_code_after_return_is_checked() {
    let err = lower_err("main()={ return 1; local y = y }");
    assert!(err.contains("E_UNDEFINED") || err.contains("undefined"));
}

#[test]
fn rejects_while() {
    let err = lower_err("main()={ while true { return 0 } }");
    assert!(err.contains("while"));
}

#[test]
fn rejects_emit() {
    let err = lower_err("main()={ > 1; 0 }");
    assert!(err.contains("emit") || err.contains("not supported"));
}

#[test]
fn rejects_float() {
    let err = lower_err("main()={ 1.0 }");
    assert!(err.contains("float"));
}

#[test]
fn rejects_div_pow() {
    let err = lower_err("main()={ 1 / 2 }");
    assert!(err.contains("not supported"));
}

#[test]
fn rejects_unknown_name() {
    let err = lower_err("main()={ x }");
    assert!(err.contains("E_UNDEFINED"));
}

#[test]
fn rejects_type_mismatch() {
    let err = lower_err("main()={ local x = 1; x = true; x }");
    assert!(err.contains("type mismatch") || err.contains("mismatch"));
}

#[test]
fn rejects_expr_body() {
    let err = lower_err("main() = 1");
    assert!(err.contains("block"));
}

#[test]
fn nested_if_phi() {
    let m = lower(
        "main()={ local x = 0; if true { if false { x = 1 } else { x = 2 } } else { x = 3 }; x }",
    );
    verify(&m).unwrap();
}

// --- L2-FIX regression tests ---

#[test]
fn eq_unknown_lhs_is_accepted() {
    let m = lower("main()={ f(1) }\nf(x)={ if x == 0 { return 0 } else { return 1 } }");
    verify(&m).unwrap();
}

#[test]
fn ne_unknown_lhs_is_accepted() {
    let m = lower("main()={ f(1) }\nf(x)={ if x != 0 { return 1 } else { return 0 } }");
    verify(&m).unwrap();
}

#[test]
fn eq_unknown_rhs_is_accepted() {
    let m = lower("main()={ f(1) }\nf(x)={ if 0 == x { return 0 } else { return 1 } }");
    verify(&m).unwrap();
}

#[test]
fn both_eq_operands_unknown_is_rejected() {
    let err = lower_err("main()={ f(1,2) }\nf(x,y)={ if x == y { return 1 } else { return 0 } }");
    assert!(err.contains("cannot infer type of"), "unexpected: {err}");
}

fn chain_src(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        if i < n - 1 {
            src.push_str(&format!("f{i}()={{ return f{}() }}\n", i + 1));
        } else {
            src.push_str(&format!("f{i}()={{ return true }}\n"));
        }
    }
    src.push_str("main()={ if f0() { return 1 } else { return 0 } }");
    src
}

#[test]
fn chain_of_10_functions_lowers() {
    let src = chain_src(10);
    let m = lower(&src);
    verify(&m).unwrap();
}

#[test]
fn chain_of_20_functions_lowers() {
    let src = chain_src(20);
    let m = lower(&src);
    verify(&m).unwrap();
}

#[test]
fn forward_bool_ret_in_eq_is_accepted() {
    let m =
        lower("main()={ if zoo() == true { return 1 } else { return 0 } }\nzoo()={ return true }");
    verify(&m).unwrap();
}

#[test]
fn forward_bool_ret_in_cond_is_accepted() {
    let m = lower("main()={ if zoo() { return 1 } else { return 0 } }\nzoo()={ return true }");
    verify(&m).unwrap();
}

#[test]
fn mutual_recursion_with_eq_is_accepted() {
    let m = lower("main()={ f(2) }\nf(x)={ if x==0 { return 0 } else { return g(x-1) } }\ng(x)={ if x==0 { return 0 } else { return f(x-1) } }");
    verify(&m).unwrap();
}

#[test]
fn incompatible_call_argument_is_rejected_in_inference() {
    let err = lower_err("f(x)={ return x + 1 }\nmain()={ f(true) }");
    assert!(err.contains("mismatch") || err.contains("type"));
}

#[test]
fn unused_param_defaults_to_i64() {
    // L2-005: unused parameter default i64 is preserved
    let m = lower("touch(x)={ return }\nmain()={ touch(1); 0 }");
    verify(&m).unwrap();
}
