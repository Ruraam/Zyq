use super::*;

const MINIMAL_JSON: &str = r#"{"format":"zyqssa/0","target":"x86_64-linux-musl","entry":"main","functions":[{"name":"main","params":[],"ret":"i64","entry":"b0","blocks":[{"id":"b0","phis":[],"instrs":[{"op":"const","dst":"%v0","type":"i64","value":"42"}],"term":{"op":"ret","value":"%v0"}}]}],"externs":[]}"#;

fn minimal_module() -> Module {
    Module {
        entry: "main".to_string(),
        functions: vec![Function {
            name: "main".to_string(),
            params: Vec::new(),
            ret: Type::I64,
            blocks: vec![Block {
                id: "b0".to_string(),
                phis: Vec::new(),
                instrs: vec![Instr::Const {
                    dst: "%v0".to_string(),
                    ty: Type::I64,
                    value: ConstValue::I64(42),
                }],
                term: Term::Ret {
                    value: Some("%v0".to_string()),
                },
            }],
        }],
        externs: Vec::new(),
    }
}

fn comprehensive_module() -> Module {
    Module {
        entry: "main".to_string(),
        functions: vec![
            Function {
                name: "helper".to_string(),
                params: vec![
                    Param {
                        name: "%p0".to_string(),
                        ty: Type::I64,
                    },
                    Param {
                        name: "%p1".to_string(),
                        ty: Type::I64,
                    },
                ],
                ret: Type::I64,
                blocks: vec![Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![
                        Instr::Neg {
                            dst: "%v0".to_string(),
                            arg: "%p0".to_string(),
                        },
                        Instr::Binop {
                            dst: "%v1".to_string(),
                            op: BinOp::Add,
                            lhs: "%v0".to_string(),
                            rhs: "%p1".to_string(),
                        },
                        Instr::Cmp {
                            dst: "%v2".to_string(),
                            op: CmpOp::Lt,
                            lhs: "%p0".to_string(),
                            rhs: "%p1".to_string(),
                        },
                    ],
                    term: Term::Ret {
                        value: Some("%v1".to_string()),
                    },
                }],
            },
            Function {
                name: "main".to_string(),
                params: Vec::new(),
                ret: Type::I64,
                blocks: vec![
                    Block {
                        id: "b0".to_string(),
                        phis: Vec::new(),
                        instrs: vec![
                            Instr::Const {
                                dst: "%v0".to_string(),
                                ty: Type::I64,
                                value: ConstValue::I64(10),
                            },
                            Instr::Const {
                                dst: "%v1".to_string(),
                                ty: Type::I64,
                                value: ConstValue::I64(-3),
                            },
                            Instr::Binop {
                                dst: "%v2".to_string(),
                                op: BinOp::Mod,
                                lhs: "%v0".to_string(),
                                rhs: "%v1".to_string(),
                            },
                            Instr::Cmp {
                                dst: "%v3".to_string(),
                                op: CmpOp::Gt,
                                lhs: "%v0".to_string(),
                                rhs: "%v1".to_string(),
                            },
                        ],
                        term: Term::CondBr {
                            cond: "%v3".to_string(),
                            then_label: "b1".to_string(),
                            else_label: "b2".to_string(),
                        },
                    },
                    Block {
                        id: "b1".to_string(),
                        phis: Vec::new(),
                        instrs: vec![
                            Instr::Const {
                                dst: "%v4".to_string(),
                                ty: Type::I1,
                                value: ConstValue::I1(true),
                            },
                            Instr::Neg {
                                dst: "%v5".to_string(),
                                arg: "%v0".to_string(),
                            },
                        ],
                        term: Term::Br {
                            label: "b3".to_string(),
                        },
                    },
                    Block {
                        id: "b2".to_string(),
                        phis: Vec::new(),
                        instrs: vec![
                            Instr::Const {
                                dst: "%v6".to_string(),
                                ty: Type::I1,
                                value: ConstValue::I1(false),
                            },
                            Instr::Call {
                                dst: Some("%v7".to_string()),
                                func: "helper".to_string(),
                                args: vec!["%v0".to_string(), "%v1".to_string()],
                            },
                        ],
                        term: Term::Br {
                            label: "b3".to_string(),
                        },
                    },
                    Block {
                        id: "b3".to_string(),
                        phis: vec![Phi {
                            dst: "%v8".to_string(),
                            ty: Type::I64,
                            inputs: vec![
                                PhiInput {
                                    label: "b1".to_string(),
                                    value: "%v5".to_string(),
                                },
                                PhiInput {
                                    label: "b2".to_string(),
                                    value: "%v7".to_string(),
                                },
                            ],
                        }],
                        instrs: vec![Instr::Call {
                            dst: None,
                            func: "sink".to_string(),
                            args: vec!["%v8".to_string()],
                        }],
                        term: Term::Ret {
                            value: Some("%v8".to_string()),
                        },
                    },
                ],
            },
            Function {
                name: "sink".to_string(),
                params: vec![Param {
                    name: "%p0".to_string(),
                    ty: Type::I64,
                }],
                ret: Type::Unit,
                blocks: vec![Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: Vec::new(),
                    term: Term::Ret { value: None },
                }],
            },
        ],
        externs: Vec::new(),
    }
}

fn decode_error(input: &str) -> SsaError {
    decode(input.as_bytes()).unwrap_err()
}

fn assert_schema_error(module: &Module) {
    let error = verify(module).expect_err("module should fail verification");
    assert_eq!(error.stage, ErrorStage::Schema, "{error:?}");
    let encoded = encode(module).expect_err("encoding should reject invalid module");
    assert_eq!(encoded.stage, ErrorStage::Schema, "{encoded:?}");
}

fn assert_schema_contains(module: &Module, needle: &str) {
    let error = verify(module).expect_err("module should fail verification");
    assert_eq!(error.stage, ErrorStage::Schema, "{error:?}");
    assert!(
        error.message.contains(needle),
        "expected {needle:?} in {error:?}"
    );
}

#[test]
fn minimal_module_round_trip_is_byte_exact() {
    let module = minimal_module();
    assert_eq!(encode(&module).unwrap(), MINIMAL_JSON);
    let decoded = decode(MINIMAL_JSON.as_bytes()).unwrap();
    assert_eq!(decoded, module);
    assert_eq!(encode(&decoded).unwrap(), MINIMAL_JSON);
}

#[test]
fn comprehensive_module_round_trip_covers_every_opcode() {
    let module = comprehensive_module();
    verify(&module).unwrap();
    let encoded = encode(&module).unwrap();
    let decoded = decode(encoded.as_bytes()).unwrap();
    assert_eq!(decoded, module);
    assert_eq!(encode(&decoded).unwrap(), encoded);
    assert!(!encoded.contains('\n'));
    assert!(!encoded.contains(' '));
}

#[test]
fn canonical_serialization_uses_documented_key_order() {
    let module = comprehensive_module();
    let encoded = encode(&module).unwrap();
    assert!(encoded.starts_with(
        r#"{"format":"zyqssa/0","target":"x86_64-linux-musl","entry":"main","functions":[{"name":"helper","params":[{"name":"%p0","type":"i64"},"#
    ));
    assert!(encoded.contains(
        r#"{"id":"b3","phis":[{"dst":"%v8","type":"i64","inputs":[["b1","%v5"],["b2","%v7"]]}],"instrs":[{"op":"call","func":"sink","args":["%v8"]}],"term":{"op":"ret","value":"%v8"}}"#
    ));
    assert!(encoded.ends_with(r#""externs":[]}"#));
}

#[test]
fn utf8_and_bom_are_rejected_at_stage_one() {
    let invalid = [b'{', 0xff, b'}'];
    let error = decode(&invalid).unwrap_err();
    assert_eq!(error.stage, ErrorStage::Utf8);

    let mut with_bom = vec![0xef, 0xbb, 0xbf];
    with_bom.extend_from_slice(MINIMAL_JSON.as_bytes());
    let error = decode(&with_bom).unwrap_err();
    assert_eq!(error.stage, ErrorStage::Utf8);
}

#[test]
fn malformed_json_is_rejected_at_scan_stage() {
    for input in [
        "{",
        "{} trailing",
        "{\"a\":}",
        "{\"a\":01}",
        "{\"a\":+1}",
        "{\"a\":\"unterminated}",
        "{\"a\":\"\\q\"}",
        "{\"a\":\"\\u12\"}",
        "{\"a\":\"\\u00G1\"}",
        "{\"a\":\"\\uD800\"}",
        "{\"a\":\"\\uDC00\"}",
        "{\"a\":\"\\uD800\\u0041\"}",
        "{\"a\":\"raw\ncontrol\"}",
        "{\"a\":\"smile \\uD83D\\uDE00\"} x",
    ] {
        let error = decode_error(input);
        assert_eq!(error.stage, ErrorStage::Scan, "{input:?}: {error:?}");
    }

    let trailing_newline = format!("{MINIMAL_JSON}\n");
    assert_eq!(decode_error(&trailing_newline).stage, ErrorStage::Scan);
}

#[test]
fn escaped_surrogate_pair_is_scanned_before_schema_rejection() {
    let input = MINIMAL_JSON.replacen("zyqssa/0", r"zyqssa\uD83D\uDE00", 1);
    let error = decode_error(&input);
    assert_eq!(error.stage, ErrorStage::Schema, "{error:?}");
}

#[test]
fn duplicate_keys_are_detected_after_decoding() {
    let collision = r#"{"a":1,"\u0061":2}"#;
    let error = decode_error(collision);
    assert_eq!(error.stage, ErrorStage::DuplicateKey);
    assert!(error.message.contains("dup"));

    let raw_duplicate =
        format!("{{\"format\":\"zyqssa/0\",\"format\":\"zyqssa/0\",\"target\":\"{TARGET}\"}}");
    assert_eq!(decode_error(&raw_duplicate).stage, ErrorStage::DuplicateKey);
}

#[test]
fn valid_but_noncanonical_forms_fail_at_canonical_stage() {
    let whitespace = MINIMAL_JSON.replacen("{\"format\"", "{ \"format\"", 1);
    assert_eq!(decode_error(&whitespace).stage, ErrorStage::Canonical);

    let reordered = MINIMAL_JSON.replacen(
        r#""format":"zyqssa/0","target":"x86_64-linux-musl""#,
        r#""target":"x86_64-linux-musl","format":"zyqssa/0""#,
        1,
    );
    assert_eq!(decode_error(&reordered).stage, ErrorStage::Canonical);

    let escaped_key = MINIMAL_JSON.replacen(r#""format""#, r#""form\u0061t""#, 1);
    assert_eq!(decode_error(&escaped_key).stage, ErrorStage::Canonical);

    let uppercase_hex = MINIMAL_JSON.replacen(r#""format""#, r#""f\u006Frmat""#, 1);
    assert_eq!(decode_error(&uppercase_hex).stage, ErrorStage::Canonical);

    let escaped_slash = MINIMAL_JSON.replacen("zyqssa/0", r"zyqssa\/0", 1);
    assert_eq!(decode_error(&escaped_slash).stage, ErrorStage::Canonical);

    let escaped_value = MINIMAL_JSON.replacen(r#""type":"i64""#, r#""type":"i\u0036\u0034""#, 1);
    assert_eq!(decode_error(&escaped_value).stage, ErrorStage::Canonical);

    let leading_space = format!(" {MINIMAL_JSON}");
    assert_eq!(decode_error(&leading_space).stage, ErrorStage::Canonical);
}

#[test]
fn schema_shape_errors_are_rejected_before_canonicalization() {
    let unknown_field = MINIMAL_JSON.replacen(r#""format""#, r#""formatx""#, 1);
    assert_eq!(decode_error(&unknown_field).stage, ErrorStage::Schema);

    let missing_field = MINIMAL_JSON.replacen(r#""format":"zyqssa/0","#, "", 1);
    assert_eq!(decode_error(&missing_field).stage, ErrorStage::Schema);

    let null_field = MINIMAL_JSON.replacen(r#""entry":"main""#, r#""entry":null"#, 1);
    assert_eq!(decode_error(&null_field).stage, ErrorStage::Schema);

    let wrong_format = MINIMAL_JSON.replacen("zyqssa/0", "zyqssa/1", 1);
    assert_eq!(decode_error(&wrong_format).stage, ErrorStage::Schema);

    let wrong_target = MINIMAL_JSON.replacen(TARGET, "x86_64-unknown-linux-gnu", 1);
    assert_eq!(decode_error(&wrong_target).stage, ErrorStage::Schema);

    let unknown_opcode = MINIMAL_JSON.replacen(r#""op":"const""#, r#""op":"nop""#, 1);
    assert_eq!(decode_error(&unknown_opcode).stage, ErrorStage::Schema);

    let unknown_terminator = MINIMAL_JSON.replacen(r#""op":"ret""#, r#""op":"jump""#, 1);
    assert_eq!(decode_error(&unknown_terminator).stage, ErrorStage::Schema);
}

#[test]
fn i64_constant_domain_is_strict() {
    for value in [
        r#""01""#,
        r#""+1""#,
        r#""-0""#,
        r#"" 1""#,
        r#""9223372036854775808""#,
        r#""-9223372036854775809""#,
        r#""""#,
    ] {
        let input = MINIMAL_JSON.replacen(r#""value":"42""#, &format!(r#""value":{value}"#), 1);
        let error = decode_error(&input);
        assert_eq!(error.stage, ErrorStage::Schema, "{value}: {error:?}");
    }

    let numeric = MINIMAL_JSON.replacen(r#""value":"42""#, r#""value":1"#, 1);
    assert_eq!(decode_error(&numeric).stage, ErrorStage::Schema);

    for value in ["0", "-1", "9223372036854775807", "-9223372036854775808"] {
        let input = MINIMAL_JSON.replacen(r#""value":"42""#, &format!(r#""value":"{value}""#), 1);
        decode(input.as_bytes()).unwrap();
    }
}

fn i1_module_json(value: &str) -> String {
    format!(
        r#"{{"format":"zyqssa/0","target":"{TARGET}","entry":"main","functions":[{{"name":"main","params":[],"ret":"i64","entry":"b0","blocks":[{{"id":"b0","phis":[],"instrs":[{{"op":"const","dst":"%v0","type":"i1","value":{value}}},{{"op":"const","dst":"%v1","type":"i64","value":"42"}}],"term":{{"op":"ret","value":"%v1"}}}}]}}],"externs":[]}}"#
    )
}

#[test]
fn i1_constant_requires_exact_json_zero_or_one() {
    for value in ["0", "1"] {
        let input = i1_module_json(value);
        let decoded = decode(input.as_bytes()).unwrap();
        assert_eq!(encode(&decoded).unwrap(), input);
    }
    for value in ["-0", "1.0", "0.0", "1e0", "1E0", r#""1""#, "true"] {
        let input = i1_module_json(value);
        let error = decode_error(&input);
        assert_eq!(error.stage, ErrorStage::Schema, "{value}: {error:?}");
    }
    for value in ["01", "00", "+1"] {
        let input = i1_module_json(value);
        let error = decode_error(&input);
        assert_eq!(error.stage, ErrorStage::Scan, "{value}: {error:?}");
    }
}

#[test]
fn module_level_rules_are_enforced() {
    let mut module = minimal_module();
    module.functions.clear();
    assert_schema_error(&module);

    let mut module = minimal_module();
    module.entry = "missing".to_string();
    assert_schema_contains(&module, "entry function");

    let mut module = minimal_module();
    module.functions[0].params.push(Param {
        name: "%p0".to_string(),
        ty: Type::I64,
    });
    assert_schema_contains(&module, "no parameters");

    let mut module = minimal_module();
    module.functions[0].ret = Type::Unit;
    assert_schema_contains(&module, "return i64");

    let mut module = minimal_module();
    module.externs.push(Extern {
        name: "external".to_string(),
        params: vec![Type::I64],
        ret: Type::I64,
    });
    assert_schema_contains(&module, "externs");

    let mut module = minimal_module();
    module.functions[0].name = "bad-name".to_string();
    module.entry = "bad-name".to_string();
    assert_schema_contains(&module, "symbol");

    let mut module = comprehensive_module();
    module.functions.swap(0, 1);
    assert_schema_contains(&module, "ascending order");

    let mut module = minimal_module();
    let duplicate = module.functions[0].clone();
    module.functions.push(duplicate);
    assert_schema_contains(&module, "ascending order");

    let mut module = minimal_module();
    module.functions[0].blocks.clear();
    assert_schema_contains(&module, "at least one block");

    let mut module = minimal_module();
    module.functions[0].blocks[0].id = "b1".to_string();
    assert_schema_contains(&module, "block id");

    let mut module = minimal_module();
    module.functions[0].params.push(Param {
        name: "%p1".to_string(),
        ty: Type::I64,
    });
    assert_schema_contains(&module, "parameter name");

    let mut module = minimal_module();
    module.functions[0].params.push(Param {
        name: "%p0".to_string(),
        ty: Type::Unit,
    });
    assert_schema_contains(&module, "parameter type");
}

#[test]
fn operand_references_and_dominance_are_checked() {
    let mut module = minimal_module();
    module.functions[0].blocks[0].term = Term::Ret {
        value: Some("%v1".to_string()),
    };
    assert_schema_contains(&module, "undefined value");

    let mut module = minimal_module();
    module.functions[0].blocks[0].term = Term::Ret {
        value: Some("nonsense".to_string()),
    };
    assert_schema_contains(&module, "invalid operand");

    let mut module = minimal_module();
    module.functions[0].blocks[0].term = Term::Ret {
        value: Some("%v00".to_string()),
    };
    assert_schema_contains(&module, "invalid value id");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs = vec![Instr::Binop {
        dst: "%v0".to_string(),
        op: BinOp::Add,
        lhs: "%v0".to_string(),
        rhs: "%v0".to_string(),
    }];
    assert_schema_contains(&module, "does not precede");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs = vec![
        Instr::Binop {
            dst: "%v0".to_string(),
            op: BinOp::Add,
            lhs: "%v1".to_string(),
            rhs: "%v1".to_string(),
        },
        Instr::Const {
            dst: "%v1".to_string(),
            ty: Type::I64,
            value: ConstValue::I64(1),
        },
    ];
    assert_schema_contains(&module, "does not precede");

    let mut module = comprehensive_module();
    if let Instr::Call { args, .. } = &mut module.functions[1].blocks[2].instrs[1] {
        args[0] = "%v4".to_string();
    } else {
        panic!("expected call");
    }
    assert_schema_contains(&module, "dominate");

    let mut module = comprehensive_module();
    if let Instr::Neg { arg, .. } = &mut module.functions[0].blocks[0].instrs[0] {
        *arg = "%p9".to_string();
    } else {
        panic!("expected neg");
    }
    assert_schema_contains(&module, "undefined parameter");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs = vec![Instr::Const {
        dst: "%v1".to_string(),
        ty: Type::I64,
        value: ConstValue::I64(1),
    }];
    assert_schema_contains(&module, "expected compact value id");
}

#[test]
fn instruction_types_are_enforced() {
    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs[0] = Instr::Const {
        dst: "%v0".to_string(),
        ty: Type::I1,
        value: ConstValue::I64(1),
    };
    assert_schema_contains(&module, "constant type and value");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs[0] = Instr::Const {
        dst: "%v0".to_string(),
        ty: Type::Unit,
        value: ConstValue::I64(1),
    };
    assert_schema_contains(&module, "constant type and value");

    let module = Module {
        entry: "main".to_string(),
        functions: vec![
            Function {
                name: "helper".to_string(),
                params: vec![Param {
                    name: "%p0".to_string(),
                    ty: Type::I1,
                }],
                ret: Type::I64,
                blocks: vec![Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![
                        Instr::Neg {
                            dst: "%v0".to_string(),
                            arg: "%p0".to_string(),
                        },
                        Instr::Const {
                            dst: "%v1".to_string(),
                            ty: Type::I64,
                            value: ConstValue::I64(0),
                        },
                    ],
                    term: Term::Ret {
                        value: Some("%v1".to_string()),
                    },
                }],
            },
            minimal_module().functions.remove(0),
        ],
        externs: Vec::new(),
    };
    assert_schema_contains(&module, "neg operand");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs = vec![
        Instr::Const {
            dst: "%v0".to_string(),
            ty: Type::I1,
            value: ConstValue::I1(true),
        },
        Instr::Const {
            dst: "%v1".to_string(),
            ty: Type::I64,
            value: ConstValue::I64(1),
        },
        Instr::Binop {
            dst: "%v2".to_string(),
            op: BinOp::Add,
            lhs: "%v0".to_string(),
            rhs: "%v1".to_string(),
        },
    ];
    module.functions[0].blocks[0].term = Term::Ret {
        value: Some("%v2".to_string()),
    };
    assert_schema_contains(&module, "binop operands");

    let module = Module {
        entry: "main".to_string(),
        functions: vec![
            Function {
                name: "cmp_i1".to_string(),
                params: vec![
                    Param {
                        name: "%p0".to_string(),
                        ty: Type::I1,
                    },
                    Param {
                        name: "%p1".to_string(),
                        ty: Type::I1,
                    },
                ],
                ret: Type::I1,
                blocks: vec![Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![Instr::Cmp {
                        dst: "%v0".to_string(),
                        op: CmpOp::Eq,
                        lhs: "%p0".to_string(),
                        rhs: "%p1".to_string(),
                    }],
                    term: Term::Ret {
                        value: Some("%v0".to_string()),
                    },
                }],
            },
            minimal_module().functions.remove(0),
        ],
        externs: Vec::new(),
    };
    verify(&module).unwrap();
    let encoded = encode(&module).unwrap();
    assert_eq!(decode(encoded.as_bytes()).unwrap(), module);

    let mut module = Module {
        entry: "main".to_string(),
        functions: vec![
            Function {
                name: "cmp_i1".to_string(),
                params: vec![
                    Param {
                        name: "%p0".to_string(),
                        ty: Type::I1,
                    },
                    Param {
                        name: "%p1".to_string(),
                        ty: Type::I1,
                    },
                ],
                ret: Type::I1,
                blocks: vec![Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![Instr::Cmp {
                        dst: "%v0".to_string(),
                        op: CmpOp::Lt,
                        lhs: "%p0".to_string(),
                        rhs: "%p1".to_string(),
                    }],
                    term: Term::Ret {
                        value: Some("%v0".to_string()),
                    },
                }],
            },
            minimal_module().functions.remove(0),
        ],
        externs: Vec::new(),
    };
    assert_schema_contains(&module, "ordered comparison");

    module.functions[0].params[1].ty = Type::I64;
    if let Instr::Cmp { op, .. } = &mut module.functions[0].blocks[0].instrs[0] {
        *op = CmpOp::Eq;
    }
    assert_schema_contains(&module, "same type");
}

#[test]
fn returns_and_condbr_types_are_checked() {
    let mut module = minimal_module();
    module.functions[0].blocks[0].term = Term::Ret { value: None };
    assert_schema_contains(&module, "requires a value");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs = vec![
        Instr::Const {
            dst: "%v0".to_string(),
            ty: Type::I64,
            value: ConstValue::I64(0),
        },
        Instr::Const {
            dst: "%v0".to_string(),
            ty: Type::I1,
            value: ConstValue::I1(true),
        },
    ];
    assert_schema_contains(&module, "expected compact value id");

    let mut module = minimal_module();
    module.functions[0].blocks[0].instrs = vec![
        Instr::Const {
            dst: "%v0".to_string(),
            ty: Type::I64,
            value: ConstValue::I64(0),
        },
        Instr::Const {
            dst: "%v1".to_string(),
            ty: Type::I1,
            value: ConstValue::I1(true),
        },
    ];
    module.functions[0].blocks[0].term = Term::Ret {
        value: Some("%v1".to_string()),
    };
    assert_schema_contains(&module, "ret value type");

    let mut module = minimal_module();
    module.functions.push(Function {
        name: "unit_fn".to_string(),
        params: Vec::new(),
        ret: Type::Unit,
        blocks: vec![Block {
            id: "b0".to_string(),
            phis: Vec::new(),
            instrs: Vec::new(),
            term: Term::Ret {
                value: Some("%v0".to_string()),
            },
        }],
    });
    assert_schema_contains(&module, "must omit value");

    let module = Module {
        entry: "main".to_string(),
        functions: vec![Function {
            name: "main".to_string(),
            params: Vec::new(),
            ret: Type::I64,
            blocks: vec![
                Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![Instr::Const {
                        dst: "%v0".to_string(),
                        ty: Type::I64,
                        value: ConstValue::I64(0),
                    }],
                    term: Term::CondBr {
                        cond: "%v0".to_string(),
                        then_label: "b1".to_string(),
                        else_label: "b2".to_string(),
                    },
                },
                Block {
                    id: "b1".to_string(),
                    phis: Vec::new(),
                    instrs: Vec::new(),
                    term: Term::Ret {
                        value: Some("%v0".to_string()),
                    },
                },
                Block {
                    id: "b2".to_string(),
                    phis: Vec::new(),
                    instrs: Vec::new(),
                    term: Term::Ret {
                        value: Some("%v0".to_string()),
                    },
                },
            ],
        }],
        externs: Vec::new(),
    };
    assert_schema_contains(&module, "condbr condition");
}

#[test]
fn calls_are_checked_against_callee_signatures() {
    let mut module = comprehensive_module();
    if let Instr::Call { args, .. } = &mut module.functions[1].blocks[2].instrs[1] {
        args.pop();
    }
    assert_schema_contains(&module, "argument");

    let mut module = comprehensive_module();
    if let Instr::Call { args, .. } = &mut module.functions[1].blocks[2].instrs[1] {
        args[0] = "%v3".to_string();
    }
    assert_schema_contains(&module, "call argument type");

    let mut module = comprehensive_module();
    if let Instr::Call { func, .. } = &mut module.functions[1].blocks[2].instrs[1] {
        *func = "missing".to_string();
    }
    assert_schema_contains(&module, "not a declared function");

    let mut module = comprehensive_module();
    if let Instr::Call { dst, .. } = &mut module.functions[1].blocks[2].instrs[1] {
        *dst = None;
    }
    assert_schema_contains(&module, "requires dst");

    let mut module = comprehensive_module();
    if let Instr::Call { dst, .. } = &mut module.functions[1].blocks[3].instrs[0] {
        *dst = Some("%v9".to_string());
    }
    assert_schema_contains(&module, "must omit dst");
}

#[test]
fn cfg_labels_branches_and_cycles_are_checked() {
    let mut module = comprehensive_module();
    if let Term::CondBr { else_label, .. } = &mut module.functions[1].blocks[0].term {
        *else_label = "b9".to_string();
    }
    assert_schema_contains(&module, "undefined block label");

    let mut module = minimal_module();
    module.functions[0].blocks[0].term = Term::Br {
        label: "b9".to_string(),
    };
    assert_schema_contains(&module, "undefined block label");

    let mut module = minimal_module();
    module.functions[0].blocks.push(Block {
        id: "b1".to_string(),
        phis: Vec::new(),
        instrs: Vec::new(),
        term: Term::Ret {
            value: Some("%v0".to_string()),
        },
    });
    module.functions[0].blocks[0].term = Term::CondBr {
        cond: "%v0".to_string(),
        then_label: "b1".to_string(),
        else_label: "b1".to_string(),
    };
    assert_schema_contains(&module, "different labels");

    let mut module = minimal_module();
    let mut second = module.functions[0].blocks[0].clone();
    second.id = "b1".to_string();
    module.functions[0].blocks[0].term = Term::Br {
        label: "b1".to_string(),
    };
    second.term = Term::Br {
        label: "b0".to_string(),
    };
    module.functions[0].blocks.push(second);
    assert_schema_contains(&module, "predecessors");

    let module = Module {
        entry: "main".to_string(),
        functions: vec![Function {
            name: "main".to_string(),
            params: Vec::new(),
            ret: Type::I64,
            blocks: vec![
                Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![Instr::Const {
                        dst: "%v0".to_string(),
                        ty: Type::I64,
                        value: ConstValue::I64(0),
                    }],
                    term: Term::Br {
                        label: "b1".to_string(),
                    },
                },
                Block {
                    id: "b1".to_string(),
                    phis: Vec::new(),
                    instrs: Vec::new(),
                    term: Term::Br {
                        label: "b2".to_string(),
                    },
                },
                Block {
                    id: "b2".to_string(),
                    phis: Vec::new(),
                    instrs: Vec::new(),
                    term: Term::Br {
                        label: "b1".to_string(),
                    },
                },
            ],
        }],
        externs: Vec::new(),
    };
    assert_schema_contains(&module, "cycle");
}

#[test]
fn phi_predecessors_order_and_types_are_checked() {
    let mut module = comprehensive_module();
    module.functions[1].blocks[3].phis[0].inputs.pop();
    assert_schema_contains(&module, "one input per predecessor");

    let mut module = comprehensive_module();
    module.functions[1].blocks[3].phis[0].inputs.reverse();
    assert_schema_contains(&module, "ascending label order");

    let mut module = comprehensive_module();
    module.functions[1].blocks[3].phis[0].inputs[1].label = "b1".to_string();
    assert_schema_contains(&module, "ascending label order");

    let mut module = comprehensive_module();
    module.functions[1].blocks[3].phis[0].ty = Type::I1;
    assert_schema_contains(&module, "phi input type");

    let mut module = comprehensive_module();
    module.functions[1].blocks[3].phis[0].inputs[0].value = "%v7".to_string();
    assert_schema_contains(&module, "dominate");

    let module = Module {
        entry: "main".to_string(),
        functions: vec![Function {
            name: "main".to_string(),
            params: Vec::new(),
            ret: Type::I64,
            blocks: vec![
                Block {
                    id: "b0".to_string(),
                    phis: Vec::new(),
                    instrs: vec![Instr::Const {
                        dst: "%v0".to_string(),
                        ty: Type::I64,
                        value: ConstValue::I64(7),
                    }],
                    term: Term::Br {
                        label: "b1".to_string(),
                    },
                },
                Block {
                    id: "b1".to_string(),
                    phis: vec![Phi {
                        dst: "%v1".to_string(),
                        ty: Type::I64,
                        inputs: vec![PhiInput {
                            label: "b0".to_string(),
                            value: "%v0".to_string(),
                        }],
                    }],
                    instrs: Vec::new(),
                    term: Term::Ret {
                        value: Some("%v1".to_string()),
                    },
                },
            ],
        }],
        externs: Vec::new(),
    };
    assert_schema_contains(&module, "at least two predecessors");
}

#[test]
fn unreachable_terminator_codec_is_allowed_but_not_decorated() {
    let mut module = minimal_module();
    module.functions[0].blocks[0].term = Term::Unreachable;
    verify(&module).unwrap();
    let encoded = encode(&module).unwrap();
    assert_eq!(decode(encoded.as_bytes()).unwrap(), module);

    let decorated = MINIMAL_JSON.replacen(
        r#"{"op":"ret","value":"%v0"}"#,
        r#"{"op":"unreachable","extra":1}"#,
        1,
    );
    assert_eq!(decode_error(&decorated).stage, ErrorStage::Schema);
}
