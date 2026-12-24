//! Structural verification for the closed acyclic `zyqssa/0` subset.

use std::collections::{BTreeSet, HashMap, VecDeque};

use super::error::SsaError;
use super::model::{ConstValue, Function, Instr, Module, Term, Type};

/// Verify the closed schema, references, types, dominance, and acyclicity.
pub fn verify(module: &Module) -> Result<(), SsaError> {
    if module.functions.is_empty() {
        return Err(SsaError::schema(
            "$.functions",
            "at least one function is required",
        ));
    }
    if !module.externs.is_empty() {
        return Err(SsaError::schema(
            "$.externs",
            "externs must be empty in the M1 profile",
        ));
    }

    let mut previous: Option<&str> = None;
    for (function_index, function) in module.functions.iter().enumerate() {
        let path = function_path(function_index);
        check_symbol(&function.name, &format!("{path}.name"))?;
        if let Some(last) = previous {
            if function.name.as_str() <= last {
                return Err(SsaError::schema(
                    format!("{path}.name"),
                    "functions must have unique names in bytewise ascending order",
                ));
            }
        }
        previous = Some(function.name.as_str());
    }

    // Validate signatures and block numbering for every function before any
    // body, so call signatures are known regardless of function order.
    for (function_index, function) in module.functions.iter().enumerate() {
        let path = function_path(function_index);
        for (param_index, param) in function.params.iter().enumerate() {
            let param_path = format!("{path}.params[{param_index}]");
            if !param.ty.is_value() {
                return Err(SsaError::schema(
                    format!("{param_path}.type"),
                    "parameter type must be i64 or i1",
                ));
            }
            let expected = format!("%p{param_index}");
            if param.name != expected {
                return Err(SsaError::schema(
                    format!("{param_path}.name"),
                    format!("parameter name must be `{expected}`"),
                ));
            }
        }
        if function.blocks.is_empty() {
            return Err(SsaError::schema(
                format!("{path}.blocks"),
                "at least one block is required",
            ));
        }
        for (block_index, block) in function.blocks.iter().enumerate() {
            let expected = format!("b{block_index}");
            if block.id != expected {
                return Err(SsaError::schema(
                    format!("{path}.blocks[{block_index}].id"),
                    format!("block id must be `{expected}` (compact numeric order)"),
                ));
            }
        }
    }

    let functions_by_name: HashMap<&str, &Function> = module
        .functions
        .iter()
        .map(|function| (function.name.as_str(), function))
        .collect();

    let entry = functions_by_name
        .get(module.entry.as_str())
        .ok_or_else(|| SsaError::schema("$.entry", "entry function is not defined"))?;
    if !entry.params.is_empty() {
        return Err(SsaError::schema(
            "$.entry",
            "entry function must have no parameters",
        ));
    }
    if entry.ret != Type::I64 {
        return Err(SsaError::schema(
            "$.entry",
            "entry function must return i64",
        ));
    }

    for (function_index, function) in module.functions.iter().enumerate() {
        verify_function(function_index, function, &functions_by_name)?;
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Def {
    ty: Type,
    block: usize,
    pos: usize,
}

fn verify_function(
    function_index: usize,
    function: &Function,
    functions_by_name: &HashMap<&str, &Function>,
) -> Result<(), SsaError> {
    let function_path = function_path(function_index);
    let block_count = function.blocks.len();
    let param_types: Vec<Type> = function.params.iter().map(|param| param.ty).collect();

    let mut successors: Vec<Vec<usize>> = vec![Vec::new(); block_count];
    for (block_index, block) in function.blocks.iter().enumerate() {
        let path = format!("{function_path}.blocks[{block_index}].term");
        match &block.term {
            Term::Ret { .. } | Term::Unreachable => {}
            Term::Br { label } => {
                let target = resolve_label(label, block_count, &format!("{path}.label"))?;
                successors[block_index].push(target);
            }
            Term::CondBr {
                cond: _,
                then_label,
                else_label,
            } => {
                let then_target = resolve_label(then_label, block_count, &format!("{path}.then"))?;
                let else_target = resolve_label(else_label, block_count, &format!("{path}.else"))?;
                if then_target == else_target {
                    return Err(SsaError::schema(
                        path,
                        "condbr targets must be different labels",
                    ));
                }
                successors[block_index].push(then_target);
                successors[block_index].push(else_target);
            }
        }
    }

    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); block_count];
    for (source, targets) in successors.iter().enumerate() {
        for &target in targets {
            predecessors[target].push(source);
        }
    }
    for list in &mut predecessors {
        list.sort_unstable();
    }
    if !predecessors[0].is_empty() {
        return Err(SsaError::schema(
            format!("{function_path}.blocks[0]"),
            "entry block b0 must not have predecessors",
        ));
    }

    // Kahn topological order detects every cycle, including unreachable cycles.
    let mut indegree: Vec<usize> = predecessors.iter().map(Vec::len).collect();
    let mut queue: VecDeque<usize> = (0..block_count)
        .filter(|&block| indegree[block] == 0)
        .collect();
    let mut topo = Vec::with_capacity(block_count);
    while let Some(block) = queue.pop_front() {
        topo.push(block);
        for &target in &successors[block] {
            indegree[target] -= 1;
            if indegree[target] == 0 {
                queue.push_back(target);
            }
        }
    }
    if topo.len() != block_count {
        return Err(SsaError::schema(
            format!("{function_path}.blocks"),
            "control-flow cycle is outside the L1 acyclic subset",
        ));
    }

    // Dominance is defined even for unreachable acyclic blocks by treating
    // zero-predecessor blocks as roots. This avoids imposing the unratified
    // OD-4 dead-block policy.
    let mut dominators: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); block_count];
    for &block in &topo {
        if predecessors[block].is_empty() {
            dominators[block].insert(block);
        } else {
            let mut pred_iter = predecessors[block].iter();
            let first = *pred_iter.next().expect("non-empty predecessor list");
            let mut intersection = dominators[first].clone();
            for &pred in pred_iter {
                intersection = intersection
                    .intersection(&dominators[pred])
                    .copied()
                    .collect();
            }
            intersection.insert(block);
            dominators[block] = intersection;
        }
    }

    // Collect all value definitions and check compact final `%vN` numbering.
    let mut defs: Vec<Def> = Vec::new();
    let mut next_value = 0usize;
    for (block_index, block) in function.blocks.iter().enumerate() {
        let block_path = format!("{function_path}.blocks[{block_index}]");
        for (phi_index, phi) in block.phis.iter().enumerate() {
            let path = format!("{block_path}.phis[{phi_index}]");
            if !phi.ty.is_value() {
                return Err(SsaError::schema(
                    format!("{path}.type"),
                    "phi type must be i64 or i1",
                ));
            }
            let expected = format!("%v{next_value}");
            if phi.dst != expected {
                return Err(SsaError::schema(
                    format!("{path}.dst"),
                    format!("expected compact value id `{expected}`"),
                ));
            }
            defs.push(Def {
                ty: phi.ty,
                block: block_index,
                pos: phi_index,
            });
            next_value += 1;
        }

        let phi_base = block.phis.len();
        for (instr_index, instr) in block.instrs.iter().enumerate() {
            let path = format!("{block_path}.instrs[{instr_index}]");
            let (dst, ty) = match instr {
                Instr::Const { dst, ty, value } => {
                    let actual = match (ty, value) {
                        (Type::I64, ConstValue::I64(_)) => Type::I64,
                        (Type::I1, ConstValue::I1(_)) => Type::I1,
                        _ => {
                            return Err(SsaError::schema(
                                format!("{path}.value"),
                                "constant type and value must agree on i64 or i1",
                            ));
                        }
                    };
                    (Some(dst.as_str()), actual)
                }
                Instr::Neg { dst, .. } => (Some(dst.as_str()), Type::I64),
                Instr::Binop { dst, .. } => (Some(dst.as_str()), Type::I64),
                Instr::Cmp { dst, .. } => (Some(dst.as_str()), Type::I1),
                Instr::Call { dst, func, .. } => {
                    if !is_symbol(func) {
                        return Err(SsaError::schema(
                            format!("{path}.func"),
                            "call target must be a valid symbol",
                        ));
                    }
                    let callee = functions_by_name.get(func.as_str()).ok_or_else(|| {
                        SsaError::schema(
                            format!("{path}.func"),
                            format!("call target `{func}` is not a declared function"),
                        )
                    })?;
                    match (dst.as_deref(), callee.ret) {
                        (Some(_), Type::Unit) => {
                            return Err(SsaError::schema(
                                format!("{path}.dst"),
                                "call to a unit-returning function must omit dst",
                            ));
                        }
                        (None, Type::I64 | Type::I1) => {
                            return Err(SsaError::schema(
                                path,
                                "call to a non-unit function requires dst",
                            ));
                        }
                        (None, Type::Unit) => (None, Type::Unit),
                        (Some(dst), _) => (Some(dst), callee.ret),
                    }
                }
            };

            if let Some(dst) = dst {
                let expected = format!("%v{next_value}");
                if dst != expected {
                    return Err(SsaError::schema(
                        format!("{path}.dst"),
                        format!("expected compact value id `{expected}`"),
                    ));
                }
                defs.push(Def {
                    ty,
                    block: block_index,
                    pos: phi_base + instr_index,
                });
                next_value += 1;
            }
        }
    }

    for (block_index, block) in function.blocks.iter().enumerate() {
        let block_path = format!("{function_path}.blocks[{block_index}]");

        if !block.phis.is_empty() {
            let block_preds = &predecessors[block_index];
            if block_preds.len() < 2 {
                return Err(SsaError::schema(
                    format!("{block_path}.phis"),
                    "phi requires at least two predecessors",
                ));
            }
            for (phi_index, phi) in block.phis.iter().enumerate() {
                let path = format!("{block_path}.phis[{phi_index}]");
                if phi.inputs.len() != block_preds.len() {
                    return Err(SsaError::schema(
                        format!("{path}.inputs"),
                        "phi must have exactly one input per predecessor",
                    ));
                }
                for (input_index, input) in phi.inputs.iter().enumerate() {
                    let input_path = format!("{path}.inputs[{input_index}]");
                    let label_index = parse_block_id(&input.label).ok_or_else(|| {
                        SsaError::schema(format!("{input_path}[0]"), "invalid block label")
                    })?;
                    if label_index >= block_count {
                        return Err(SsaError::schema(
                            format!("{input_path}[0]"),
                            format!("undefined block label `{}`", input.label),
                        ));
                    }
                    if label_index != block_preds[input_index] {
                        return Err(SsaError::schema(
                            &input_path,
                            "phi inputs must list each predecessor once in ascending label order",
                        ));
                    }
                    let value_type = resolve_operand(
                        &input.value,
                        label_index,
                        usize::MAX,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{input_path}[1]"),
                    )?;
                    if value_type != phi.ty {
                        return Err(SsaError::schema(
                            format!("{input_path}[1]"),
                            format!(
                                "phi input type is {}, expected {}",
                                value_type.as_str(),
                                phi.ty.as_str()
                            ),
                        ));
                    }
                }
            }
        }

        let phi_base = block.phis.len();
        for (instr_index, instr) in block.instrs.iter().enumerate() {
            let path = format!("{block_path}.instrs[{instr_index}]");
            let use_pos = phi_base + instr_index;
            match instr {
                Instr::Const { .. } => {}
                Instr::Neg { arg, .. } => {
                    let arg_type = resolve_operand(
                        arg,
                        block_index,
                        use_pos,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{path}.arg"),
                    )?;
                    if arg_type != Type::I64 {
                        return Err(SsaError::schema(
                            format!("{path}.arg"),
                            "neg operand must be i64",
                        ));
                    }
                }
                Instr::Binop { lhs, rhs, .. } => {
                    let left_type = resolve_operand(
                        lhs,
                        block_index,
                        use_pos,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{path}.lhs"),
                    )?;
                    let right_type = resolve_operand(
                        rhs,
                        block_index,
                        use_pos,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{path}.rhs"),
                    )?;
                    if left_type != Type::I64 || right_type != Type::I64 {
                        return Err(SsaError::schema(path, "binop operands must be i64"));
                    }
                }
                Instr::Cmp { op, lhs, rhs, .. } => {
                    let left_type = resolve_operand(
                        lhs,
                        block_index,
                        use_pos,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{path}.lhs"),
                    )?;
                    let right_type = resolve_operand(
                        rhs,
                        block_index,
                        use_pos,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{path}.rhs"),
                    )?;
                    if op.is_ordering() {
                        if left_type != Type::I64 || right_type != Type::I64 {
                            return Err(SsaError::schema(
                                path,
                                "ordered comparison operands must be i64",
                            ));
                        }
                    } else if left_type != right_type {
                        return Err(SsaError::schema(
                            path,
                            "equality comparison operands must have the same type",
                        ));
                    }
                }
                Instr::Call { func, args, .. } => {
                    let callee = functions_by_name
                        .get(func.as_str())
                        .expect("call target validated during definition collection");
                    if args.len() != callee.params.len() {
                        return Err(SsaError::schema(
                            format!("{path}.args"),
                            format!(
                                "call expects {} argument(s), got {}",
                                callee.params.len(),
                                args.len()
                            ),
                        ));
                    }
                    for (arg_index, arg) in args.iter().enumerate() {
                        let arg_path = format!("{path}.args[{arg_index}]");
                        let arg_type = resolve_operand(
                            arg,
                            block_index,
                            use_pos,
                            &param_types,
                            &defs,
                            &dominators,
                            &arg_path,
                        )?;
                        let expected = callee.params[arg_index].ty;
                        if arg_type != expected {
                            return Err(SsaError::schema(
                                arg_path,
                                format!(
                                    "call argument type is {}, expected {}",
                                    arg_type.as_str(),
                                    expected.as_str()
                                ),
                            ));
                        }
                    }
                }
            }
        }

        let term_path = format!("{block_path}.term");
        let term_pos = phi_base + block.instrs.len();
        match &block.term {
            Term::Ret { value } => match (function.ret, value) {
                (Type::Unit, None) => {}
                (Type::Unit, Some(_)) => {
                    return Err(SsaError::schema(
                        term_path,
                        "ret in a unit-returning function must omit value",
                    ));
                }
                (_, None) => {
                    return Err(SsaError::schema(
                        term_path,
                        "ret requires a value for a non-unit function",
                    ));
                }
                (ret, Some(value)) => {
                    let value_type = resolve_operand(
                        value,
                        block_index,
                        term_pos,
                        &param_types,
                        &defs,
                        &dominators,
                        &format!("{term_path}.value"),
                    )?;
                    if value_type != ret {
                        return Err(SsaError::schema(
                            format!("{term_path}.value"),
                            format!(
                                "ret value type is {}, expected {}",
                                value_type.as_str(),
                                ret.as_str()
                            ),
                        ));
                    }
                }
            },
            Term::Br { .. } => {}
            Term::CondBr { cond, .. } => {
                let cond_type = resolve_operand(
                    cond,
                    block_index,
                    term_pos,
                    &param_types,
                    &defs,
                    &dominators,
                    &format!("{term_path}.cond"),
                )?;
                if cond_type != Type::I1 {
                    return Err(SsaError::schema(
                        format!("{term_path}.cond"),
                        "condbr condition must be i1",
                    ));
                }
            }
            Term::Unreachable => {}
        }
    }

    Ok(())
}

fn resolve_operand(
    operand: &str,
    use_block: usize,
    use_pos: usize,
    params: &[Type],
    defs: &[Def],
    dominators: &[BTreeSet<usize>],
    path: &str,
) -> Result<Type, SsaError> {
    if let Some(digits) = operand.strip_prefix("%p") {
        let index = parse_decimal_id(digits)
            .ok_or_else(|| SsaError::schema(path, "invalid parameter id"))?;
        let ty = params.get(index).copied().ok_or_else(|| {
            SsaError::schema(path, format!("undefined parameter operand `{operand}`"))
        })?;
        return Ok(ty);
    }
    if let Some(digits) = operand.strip_prefix("%v") {
        let index =
            parse_decimal_id(digits).ok_or_else(|| SsaError::schema(path, "invalid value id"))?;
        let def = defs.get(index).ok_or_else(|| {
            SsaError::schema(path, format!("undefined value operand `{operand}`"))
        })?;
        if use_block == def.block {
            if def.pos >= use_pos {
                return Err(SsaError::schema(
                    path,
                    "definition does not precede its use in the same block",
                ));
            }
        } else if !dominators[use_block].contains(&def.block) {
            return Err(SsaError::schema(
                path,
                format!(
                    "definition in block b{} does not dominate use in block b{use_block}",
                    def.block
                ),
            ));
        }
        return Ok(def.ty);
    }
    Err(SsaError::schema(
        path,
        format!("invalid operand `{operand}`"),
    ))
}

fn resolve_label(label: &str, block_count: usize, path: &str) -> Result<usize, SsaError> {
    let index = parse_block_id(label)
        .ok_or_else(|| SsaError::schema(path, format!("invalid block label `{label}`")))?;
    if index >= block_count {
        return Err(SsaError::schema(
            path,
            format!("undefined block label `{label}`"),
        ));
    }
    Ok(index)
}

fn parse_block_id(text: &str) -> Option<usize> {
    parse_decimal_id(text.strip_prefix('b')?)
}

fn parse_decimal_id(digits: &str) -> Option<usize> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    digits.parse::<usize>().ok()
}

fn check_symbol(text: &str, path: &str) -> Result<(), SsaError> {
    if !is_symbol(text) {
        return Err(SsaError::schema(
            path,
            "symbol must match ^[A-Za-z_][A-Za-z0-9_]*$",
        ));
    }
    Ok(())
}

fn is_symbol(text: &str) -> bool {
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(byte) if byte.is_ascii_alphabetic() || byte == b'_' => {}
        _ => return false,
    }
    bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn function_path(index: usize) -> String {
    format!("$.functions[{index}]")
}
