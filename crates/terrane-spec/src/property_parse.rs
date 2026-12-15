//! Thin host adapter for structured `#### Fuzz (...)` and `#### Property (...)` parsing,
//! backed by `compiler/bootstrap/spec_verify.wasm::{parse_property_heading, split_property_bullet}`.

use crate::ast::{
    AlgebraicPropertyScenario, FuzzGen, FuzzVar, PropertyScenario, Scenario, SimulateOp,
};
use crate::expr_parser::parse_inline_expr;
use crate::markdown_helpers::{extract_code_or_rest, md_err};
use crate::parser::SpecParseError;
use std::collections::BTreeMap;
use terrane_ir::Expr;
use terrane_wasm::{
    SelfHostFuzzGen, TypedVal, parse_property_heading_self_hosted,
    split_property_bullet_self_hosted,
};

/// Parsed `### Fuzz (...)` or `### Property (...)` heading.
#[derive(Debug, Clone)]
pub(crate) struct PropertyHeader {
    pub(crate) seeds: u32,
    pub(crate) vars: Vec<FuzzVar>,
    pub(crate) is_property_heading: bool,
}

/// Parses a `### Fuzz (...)` or `### Property (...)` heading via `spec_verify.wasm`.
pub(crate) fn parse_property_heading(
    heading: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<PropertyHeader, SpecParseError> {
    let int_consts: Vec<(&str, i64)> = consts
        .iter()
        .filter_map(|(k, v)| match v {
            TypedVal::I64(n) => Some((k.as_str(), *n)),
            TypedVal::I32(n) => Some((k.as_str(), i64::from(*n))),
            _ => None,
        })
        .collect();
    let parsed = parse_property_heading_self_hosted(heading, &int_consts)
        .map_err(|e| md_err(line_no, format!("self-hosted property heading failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))?;
    let vars = parsed
        .vars
        .into_iter()
        .map(|v| FuzzVar {
            name: v.name,
            generator: match v.generator {
                SelfHostFuzzGen::IntRange { lo, hi } => FuzzGen::IntRange { lo, hi },
                SelfHostFuzzGen::Bytes { min_len, max_len } => FuzzGen::Bytes { min_len, max_len },
                SelfHostFuzzGen::Ascii { min_len, max_len } => FuzzGen::Ascii { min_len, max_len },
                SelfHostFuzzGen::Buf {
                    min_len,
                    max_len,
                    elem_lo,
                    elem_hi,
                } => FuzzGen::Buf {
                    min_len,
                    max_len,
                    elem_lo,
                    elem_hi,
                },
            },
        })
        .collect();
    Ok(PropertyHeader {
        seeds: parsed.seeds,
        vars,
        is_property_heading: parsed.is_property_heading,
    })
}

/// Parses one bullet under `### Fuzz` or `### Property` via `spec_verify.wasm` + `orchestrator.wasm`.
pub(crate) fn parse_property_bullet(
    bullet: &str,
    line_no: usize,
    hdr: &PropertyHeader,
    expected_callee: &str,
) -> Result<Scenario, SpecParseError> {
    let split = split_property_bullet_self_hosted(bullet)
        .map_err(|e| md_err(line_no, format!("self-hosted bullet split failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))?;
    let op = match split.op_tag {
        1 => SimulateOp::Eq,
        2 => SimulateOp::Ne,
        3 => SimulateOp::Lt,
        4 => SimulateOp::Le,
        5 => SimulateOp::Gt,
        6 => SimulateOp::Ge,
        other => return Err(md_err(line_no, format!("unknown relop tag {other}"))),
    };
    let lhs_raw = bullet
        .get(split.lhs_start..split.lhs_end)
        .ok_or_else(|| md_err(line_no, "invalid LHS slice from spec_verify.wasm"))?;
    let rhs_raw = bullet
        .get(split.rhs_start..split.rhs_end)
        .ok_or_else(|| md_err(line_no, "invalid RHS slice from spec_verify.wasm"))?;
    let lhs = parse_inline_expr(extract_code_or_rest(lhs_raw), line_no)?;
    let rhs = parse_inline_expr(extract_code_or_rest(rhs_raw), line_no)?;

    if !expr_has_call(&lhs, Some(expected_callee)) && !expr_has_call(&rhs, Some(expected_callee)) {
        return Err(md_err(
            line_no,
            format!(
                "Fuzz/Property rule must call enclosing function '{expected_callee}' on at least one side"
            ),
        ));
    }

    if !hdr.is_property_heading
        && hdr.vars.len() == 1
        && let FuzzGen::IntRange { lo, hi } = hdr.vars[0].generator
        && op == SimulateOp::Eq
        && let Expr::Call { callee, args } = &lhs
        && callee == expected_callee
        && !expr_has_call(&rhs, None)
    {
        return Ok(Scenario::Property(PropertyScenario {
            seeds: hdr.seeds,
            var: hdr.vars[0].name.clone(),
            lo,
            hi,
            callee: callee.clone(),
            args: args.clone(),
            expected: rhs,
        }));
    }

    Ok(Scenario::AlgebraicProperty(AlgebraicPropertyScenario {
        seeds: hdr.seeds,
        vars: hdr.vars.clone(),
        lhs,
        op,
        rhs,
    }))
}

fn expr_has_call(expr: &Expr, target: Option<&str>) -> bool {
    match expr {
        Expr::Call { callee, args } => {
            target.is_none_or(|t| callee == t) || args.iter().any(|a| expr_has_call(a, target))
        }
        Expr::Unary { arg, .. }
        | Expr::BufLen { buf: arg }
        | Expr::GetField { target: arg, .. }
        | Expr::IsVariant { target: arg, .. }
        | Expr::EnumTag { target: arg } => expr_has_call(arg, target),
        Expr::Binary { lhs, rhs, .. }
        | Expr::Load {
            buf: lhs,
            index: rhs,
        }
        | Expr::LoadU8 {
            buf: lhs,
            index: rhs,
        } => expr_has_call(lhs, target) || expr_has_call(rhs, target),
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => {
            expr_has_call(cond, target)
                || expr_has_call(then_val, target)
                || expr_has_call(else_val, target)
        }
        _ => false,
    }
}
