//! Five-stage decoding from bytes to a verified `zyqssa/0` module.

use std::collections::HashMap;

use super::error::SsaError;
use super::json::{self, JsonValue};
use super::model::{
    BinOp, Block, CmpOp, ConstValue, Extern, Function, Instr, Module, Param, Phi, PhiInput, Term,
    Type,
};
use super::verify::verify;
use super::{FORMAT, TARGET};

/// Decode, validate, and canonicalize-check a `zyqssa/0` JSON document.
///
/// Stages: UTF-8/BOM, lexical scan, decoded-key duplicates, closed schema and
/// structural verification, then byte-for-byte canonical round trip.
pub fn decode(input: &[u8]) -> Result<Module, SsaError> {
    let text = std::str::from_utf8(input).map_err(|error| {
        SsaError::utf8(format!("invalid UTF-8 at byte {}", error.valid_up_to()))
    })?;
    if input.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(SsaError::utf8("UTF-8 BOM is forbidden"));
    }

    let value = json::parse(text)?;
    json::check_duplicate_keys(&value)?;
    let module = parse_module(&value)?;
    verify(&module)?;

    let canonical = json::encode_unchecked(&module);
    if canonical.as_bytes() != input {
        let offset = input
            .iter()
            .zip(canonical.as_bytes())
            .position(|(left, right)| left != right)
            .unwrap_or_else(|| input.len().min(canonical.len()));
        return Err(SsaError::canonical(offset));
    }
    Ok(module)
}

type Fields<'a> = HashMap<&'a str, &'a JsonValue>;

fn expect_object<'a>(
    value: &'a JsonValue,
    path: &str,
) -> Result<&'a [(String, JsonValue)], SsaError> {
    match value {
        JsonValue::Object(members) => Ok(members),
        _ => Err(SsaError::schema(path, "expected object")),
    }
}

fn fields<'a>(
    value: &'a JsonValue,
    path: &str,
    required: &[&str],
    optional: &[&str],
) -> Result<Fields<'a>, SsaError> {
    let members = expect_object(value, path)?;
    let mut result = HashMap::new();
    for (key, child) in members {
        if !required.contains(&key.as_str()) && !optional.contains(&key.as_str()) {
            return Err(SsaError::schema(
                format!("{path}.{key}"),
                format!("unknown field `{key}`"),
            ));
        }
        result.insert(key.as_str(), child);
    }
    for name in required {
        if !result.contains_key(name) {
            return Err(SsaError::schema(
                path,
                format!("missing required field `{name}`"),
            ));
        }
    }
    Ok(result)
}

fn get<'a>(fields: &Fields<'a>, key: &str) -> &'a JsonValue {
    fields
        .get(key)
        .copied()
        .expect("required field checked by fields()")
}

fn expect_str<'a>(value: &'a JsonValue, path: &str) -> Result<&'a str, SsaError> {
    match value {
        JsonValue::String(text) => Ok(text),
        _ => Err(SsaError::schema(path, "expected string")),
    }
}

fn expect_array<'a>(value: &'a JsonValue, path: &str) -> Result<&'a [JsonValue], SsaError> {
    match value {
        JsonValue::Array(items) => Ok(items),
        _ => Err(SsaError::schema(path, "expected array")),
    }
}

fn parse_type(value: &JsonValue, path: &str) -> Result<Type, SsaError> {
    match expect_str(value, path)? {
        "i64" => Ok(Type::I64),
        "i1" => Ok(Type::I1),
        "unit" => Ok(Type::Unit),
        _ => Err(SsaError::schema(path, "type must be one of i64, i1, unit")),
    }
}

fn parse_symbolic_string(value: &JsonValue, path: &str) -> Result<String, SsaError> {
    Ok(expect_str(value, path)?.to_string())
}

fn node_path(path: &str, key: &str) -> String {
    format!("{path}.{key}")
}

fn index_path(path: &str, index: usize) -> String {
    format!("{path}[{index}]")
}

fn parse_module(value: &JsonValue) -> Result<Module, SsaError> {
    let path = "$";
    let map = fields(
        value,
        path,
        &["format", "target", "entry", "functions", "externs"],
        &[],
    )?;

    let format = expect_str(get(&map, "format"), &node_path(path, "format"))?;
    if format != FORMAT {
        return Err(SsaError::schema(
            node_path(path, "format"),
            format!("format must be `{FORMAT}`"),
        ));
    }
    let target = expect_str(get(&map, "target"), &node_path(path, "target"))?;
    if target != TARGET {
        return Err(SsaError::schema(
            node_path(path, "target"),
            format!("target must be `{TARGET}`"),
        ));
    }
    let entry = parse_symbolic_string(get(&map, "entry"), &node_path(path, "entry"))?;

    let functions_path = node_path(path, "functions");
    let functions_json = expect_array(get(&map, "functions"), &functions_path)?;
    let mut functions = Vec::with_capacity(functions_json.len());
    for (index, item) in functions_json.iter().enumerate() {
        functions.push(parse_function(item, &index_path(&functions_path, index))?);
    }

    let externs_path = node_path(path, "externs");
    let externs_json = expect_array(get(&map, "externs"), &externs_path)?;
    let mut externs = Vec::with_capacity(externs_json.len());
    for (index, item) in externs_json.iter().enumerate() {
        externs.push(parse_extern(item, &index_path(&externs_path, index))?);
    }

    Ok(Module {
        entry,
        functions,
        externs,
    })
}

fn parse_function(value: &JsonValue, path: &str) -> Result<Function, SsaError> {
    let map = fields(
        value,
        path,
        &["name", "params", "ret", "entry", "blocks"],
        &[],
    )?;
    let name = parse_symbolic_string(get(&map, "name"), &node_path(path, "name"))?;

    let params_path = node_path(path, "params");
    let params_json = expect_array(get(&map, "params"), &params_path)?;
    let mut params = Vec::with_capacity(params_json.len());
    for (index, item) in params_json.iter().enumerate() {
        params.push(parse_param(item, &index_path(&params_path, index))?);
    }

    let ret = parse_type(get(&map, "ret"), &node_path(path, "ret"))?;
    let entry = expect_str(get(&map, "entry"), &node_path(path, "entry"))?;
    if entry != "b0" {
        return Err(SsaError::schema(
            node_path(path, "entry"),
            "function entry must be `b0`",
        ));
    }

    let blocks_path = node_path(path, "blocks");
    let blocks_json = expect_array(get(&map, "blocks"), &blocks_path)?;
    let mut blocks = Vec::with_capacity(blocks_json.len());
    for (index, item) in blocks_json.iter().enumerate() {
        blocks.push(parse_block(item, &index_path(&blocks_path, index))?);
    }

    Ok(Function {
        name,
        params,
        ret,
        blocks,
    })
}

fn parse_param(value: &JsonValue, path: &str) -> Result<Param, SsaError> {
    let map = fields(value, path, &["name", "type"], &[])?;
    Ok(Param {
        name: parse_symbolic_string(get(&map, "name"), &node_path(path, "name"))?,
        ty: parse_type(get(&map, "type"), &node_path(path, "type"))?,
    })
}

fn parse_extern(value: &JsonValue, path: &str) -> Result<Extern, SsaError> {
    let map = fields(value, path, &["name", "params", "ret"], &[])?;
    let name = parse_symbolic_string(get(&map, "name"), &node_path(path, "name"))?;
    let params_path = node_path(path, "params");
    let params_json = expect_array(get(&map, "params"), &params_path)?;
    let mut params = Vec::with_capacity(params_json.len());
    for (index, item) in params_json.iter().enumerate() {
        params.push(parse_type(item, &index_path(&params_path, index))?);
    }
    let ret = parse_type(get(&map, "ret"), &node_path(path, "ret"))?;
    Ok(Extern { name, params, ret })
}

fn parse_block(value: &JsonValue, path: &str) -> Result<Block, SsaError> {
    let map = fields(value, path, &["id", "phis", "instrs", "term"], &[])?;
    let id = parse_symbolic_string(get(&map, "id"), &node_path(path, "id"))?;

    let phis_path = node_path(path, "phis");
    let phis_json = expect_array(get(&map, "phis"), &phis_path)?;
    let mut phis = Vec::with_capacity(phis_json.len());
    for (index, item) in phis_json.iter().enumerate() {
        phis.push(parse_phi(item, &index_path(&phis_path, index))?);
    }

    let instrs_path = node_path(path, "instrs");
    let instrs_json = expect_array(get(&map, "instrs"), &instrs_path)?;
    let mut instrs = Vec::with_capacity(instrs_json.len());
    for (index, item) in instrs_json.iter().enumerate() {
        instrs.push(parse_instr(item, &index_path(&instrs_path, index))?);
    }

    let term = parse_term(get(&map, "term"), &node_path(path, "term"))?;
    Ok(Block {
        id,
        phis,
        instrs,
        term,
    })
}

fn parse_phi(value: &JsonValue, path: &str) -> Result<Phi, SsaError> {
    let map = fields(value, path, &["dst", "type", "inputs"], &[])?;
    let dst = parse_symbolic_string(get(&map, "dst"), &node_path(path, "dst"))?;
    let ty = parse_type(get(&map, "type"), &node_path(path, "type"))?;
    let inputs_path = node_path(path, "inputs");
    let inputs_json = expect_array(get(&map, "inputs"), &inputs_path)?;
    let mut inputs = Vec::with_capacity(inputs_json.len());
    for (index, item) in inputs_json.iter().enumerate() {
        let item_path = index_path(&inputs_path, index);
        let pair = expect_array(item, &item_path)?;
        if pair.len() != 2 {
            return Err(SsaError::schema(
                item_path,
                "phi input must be a two-element [label, operand] array",
            ));
        }
        inputs.push(PhiInput {
            label: parse_symbolic_string(&pair[0], &index_path(&item_path, 0))?,
            value: parse_symbolic_string(&pair[1], &index_path(&item_path, 1))?,
        });
    }
    Ok(Phi { dst, ty, inputs })
}

fn opcode<'a>(value: &'a JsonValue, path: &str) -> Result<&'a str, SsaError> {
    let members = expect_object(value, path)?;
    let op_path = node_path(path, "op");
    let mut found = None;
    for (key, child) in members {
        if key == "op" {
            found = Some(child);
            break;
        }
    }
    let child = found.ok_or_else(|| SsaError::schema(path, "missing required field `op`"))?;
    expect_str(child, &op_path)
}

fn parse_binop(text: &str, path: &str) -> Result<BinOp, SsaError> {
    match text {
        "add" => Ok(BinOp::Add),
        "sub" => Ok(BinOp::Sub),
        "mul" => Ok(BinOp::Mul),
        "floordiv" => Ok(BinOp::FloorDiv),
        "mod" => Ok(BinOp::Mod),
        _ => Err(SsaError::schema(path, "unknown binary operator")),
    }
}

fn parse_cmpop(text: &str, path: &str) -> Result<CmpOp, SsaError> {
    match text {
        "lt" => Ok(CmpOp::Lt),
        "le" => Ok(CmpOp::Le),
        "gt" => Ok(CmpOp::Gt),
        "ge" => Ok(CmpOp::Ge),
        "eq" => Ok(CmpOp::Eq),
        "ne" => Ok(CmpOp::Ne),
        _ => Err(SsaError::schema(path, "unknown comparison operator")),
    }
}

fn parse_instr(value: &JsonValue, path: &str) -> Result<Instr, SsaError> {
    let op = opcode(value, path)?;
    match op {
        "const" => {
            let map = fields(value, path, &["op", "dst", "type", "value"], &[])?;
            let dst = parse_symbolic_string(get(&map, "dst"), &node_path(path, "dst"))?;
            let type_path = node_path(path, "type");
            let ty = parse_type(get(&map, "type"), &type_path)?;
            let value_path = node_path(path, "value");
            let value = match ty {
                Type::I64 => {
                    let text = expect_str(get(&map, "value"), &value_path)?;
                    let number = parse_canonical_i64(text).ok_or_else(|| {
                        SsaError::schema(
                            &value_path,
                            "i64 constant must be a canonical decimal string in range",
                        )
                    })?;
                    ConstValue::I64(number)
                }
                Type::I1 => match get(&map, "value") {
                    JsonValue::Number(text) if text == "0" => ConstValue::I1(false),
                    JsonValue::Number(text) if text == "1" => ConstValue::I1(true),
                    _ => {
                        return Err(SsaError::schema(
                            value_path,
                            "i1 constant must be the JSON number 0 or 1",
                        ));
                    }
                },
                Type::Unit => {
                    return Err(SsaError::schema(
                        type_path,
                        "`const` type must be i64 or i1",
                    ));
                }
            };
            Ok(Instr::Const { dst, ty, value })
        }
        "neg" => {
            let map = fields(value, path, &["op", "dst", "type", "arg"], &[])?;
            let dst = parse_symbolic_string(get(&map, "dst"), &node_path(path, "dst"))?;
            let ty = parse_type(get(&map, "type"), &node_path(path, "type"))?;
            if ty != Type::I64 {
                return Err(SsaError::schema(
                    node_path(path, "type"),
                    "`neg` type must be i64",
                ));
            }
            let arg = parse_symbolic_string(get(&map, "arg"), &node_path(path, "arg"))?;
            Ok(Instr::Neg { dst, arg })
        }
        "binop" => {
            let map = fields(
                value,
                path,
                &["op", "dst", "type", "binop", "lhs", "rhs"],
                &[],
            )?;
            let dst = parse_symbolic_string(get(&map, "dst"), &node_path(path, "dst"))?;
            let ty = parse_type(get(&map, "type"), &node_path(path, "type"))?;
            if ty != Type::I64 {
                return Err(SsaError::schema(
                    node_path(path, "type"),
                    "`binop` type must be i64",
                ));
            }
            let binop_path = node_path(path, "binop");
            let operation = parse_binop(expect_str(get(&map, "binop"), &binop_path)?, &binop_path)?;
            let lhs = parse_symbolic_string(get(&map, "lhs"), &node_path(path, "lhs"))?;
            let rhs = parse_symbolic_string(get(&map, "rhs"), &node_path(path, "rhs"))?;
            Ok(Instr::Binop {
                dst,
                op: operation,
                lhs,
                rhs,
            })
        }
        "cmp" => {
            let map = fields(
                value,
                path,
                &["op", "dst", "type", "cmp", "lhs", "rhs"],
                &[],
            )?;
            let dst = parse_symbolic_string(get(&map, "dst"), &node_path(path, "dst"))?;
            let ty = parse_type(get(&map, "type"), &node_path(path, "type"))?;
            if ty != Type::I1 {
                return Err(SsaError::schema(
                    node_path(path, "type"),
                    "`cmp` type must be i1",
                ));
            }
            let cmp_path = node_path(path, "cmp");
            let operation = parse_cmpop(expect_str(get(&map, "cmp"), &cmp_path)?, &cmp_path)?;
            let lhs = parse_symbolic_string(get(&map, "lhs"), &node_path(path, "lhs"))?;
            let rhs = parse_symbolic_string(get(&map, "rhs"), &node_path(path, "rhs"))?;
            Ok(Instr::Cmp {
                dst,
                op: operation,
                lhs,
                rhs,
            })
        }
        "call" => {
            let map = fields(value, path, &["op", "func", "args"], &["dst"])?;
            let dst = match map.get("dst") {
                Some(item) => Some(parse_symbolic_string(item, &node_path(path, "dst"))?),
                None => None,
            };
            let func = parse_symbolic_string(get(&map, "func"), &node_path(path, "func"))?;
            let args_path = node_path(path, "args");
            let args_json = expect_array(get(&map, "args"), &args_path)?;
            let mut args = Vec::with_capacity(args_json.len());
            for (index, item) in args_json.iter().enumerate() {
                args.push(parse_symbolic_string(item, &index_path(&args_path, index))?);
            }
            Ok(Instr::Call { dst, func, args })
        }
        _ => Err(SsaError::schema(
            node_path(path, "op"),
            format!("unknown instruction opcode `{op}`"),
        )),
    }
}

fn parse_term(value: &JsonValue, path: &str) -> Result<Term, SsaError> {
    let op = opcode(value, path)?;
    match op {
        "ret" => {
            let map = fields(value, path, &["op"], &["value"])?;
            let value = match map.get("value") {
                Some(item) => Some(parse_symbolic_string(item, &node_path(path, "value"))?),
                None => None,
            };
            Ok(Term::Ret { value })
        }
        "br" => {
            let map = fields(value, path, &["op", "label"], &[])?;
            Ok(Term::Br {
                label: parse_symbolic_string(get(&map, "label"), &node_path(path, "label"))?,
            })
        }
        "condbr" => {
            let map = fields(value, path, &["op", "cond", "then", "else"], &[])?;
            Ok(Term::CondBr {
                cond: parse_symbolic_string(get(&map, "cond"), &node_path(path, "cond"))?,
                then_label: parse_symbolic_string(get(&map, "then"), &node_path(path, "then"))?,
                else_label: parse_symbolic_string(get(&map, "else"), &node_path(path, "else"))?,
            })
        }
        "unreachable" => {
            fields(value, path, &["op"], &[])?;
            Ok(Term::Unreachable)
        }
        _ => Err(SsaError::schema(
            node_path(path, "op"),
            format!("unknown terminator opcode `{op}`"),
        )),
    }
}

fn parse_canonical_i64(text: &str) -> Option<i64> {
    if text.is_empty() || text == "-0" {
        return None;
    }
    let bytes = text.as_bytes();
    let digits = if bytes[0] == b'-' { &bytes[1..] } else { bytes };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    if digits.len() > 1 && digits[0] == b'0' {
        return None;
    }
    text.parse::<i64>().ok()
}
