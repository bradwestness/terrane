//! Thin host adapter for structured `#### Fuzz (...)` and `#### Property (...)` parsing,
//! backed by `compiler/bootstrap/spec_verify.wasm::{parse_property_heading, split_property_bullet}`.

use crate::ir::{SExpr, Span};
use crate::spec::ast::{
    AlgebraicPropertyScenario, FuzzGen, FuzzVar, PropertyScenario, Scenario, SimulateOp,
    SpecParseError,
};
use crate::spec::markdown_helpers::{extract_code_or_rest, md_err, parse_inline_expr};
use crate::wasm::{
    TypedVal, parse_property_heading_self_hosted, split_property_bullet_self_hosted,
};
use std::collections::BTreeMap;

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
    Ok(PropertyHeader {
        seeds: parsed.seeds,
        vars: parsed.vars,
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
    let (op, lhs, rhs) = if split.op_tag == 7 {
        let expr_raw = bullet
            .get(split.lhs_start..split.lhs_end)
            .ok_or_else(|| md_err(line_no, "invalid boolean rule slice from spec_verify.wasm"))?;
        let lhs = parse_inline_expr(extract_code_or_rest(expr_raw), line_no)?;
        let rhs = SExpr::Atom(
            "true".to_owned(),
            Span {
                line: line_no,
                col: 1,
            },
        );
        (SimulateOp::Eq, lhs, rhs)
    } else {
        let op = SimulateOp::from_tag(split.op_tag)
            .ok_or_else(|| md_err(line_no, format!("unknown relop tag {}", split.op_tag)))?;
        let lhs_raw = bullet
            .get(split.lhs_start..split.lhs_end)
            .ok_or_else(|| md_err(line_no, "invalid LHS slice from spec_verify.wasm"))?;
        let rhs_raw = bullet
            .get(split.rhs_start..split.rhs_end)
            .ok_or_else(|| md_err(line_no, "invalid RHS slice from spec_verify.wasm"))?;
        (
            op,
            parse_inline_expr(extract_code_or_rest(lhs_raw), line_no)?,
            parse_inline_expr(extract_code_or_rest(rhs_raw), line_no)?,
        )
    };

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
        && let SExpr::List(items, _) = &lhs
        && items.len() >= 2
        && items[0].as_atom() == Some("call")
        && items[1].as_atom() == Some(expected_callee)
        && !expr_has_call(&rhs, None)
    {
        return Ok(Scenario::Property(PropertyScenario {
            seeds: hdr.seeds,
            var: hdr.vars[0].name.clone(),
            lo,
            hi,
            callee: expected_callee.to_owned(),
            args: items[2..].to_vec(),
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

fn expr_has_call(expr: &SExpr, target: Option<&str>) -> bool {
    let SExpr::List(items, _) = expr else {
        return false;
    };
    let Some(head) = items.first().and_then(SExpr::as_atom) else {
        return false;
    };
    if head == "call" && items.len() >= 2 {
        let callee_matches = items[1]
            .as_atom()
            .is_some_and(|c| target.is_none_or(|t| c == t));
        return callee_matches || items[2..].iter().any(|a| expr_has_call(a, target));
    }
    items[1..].iter().any(|a| expr_has_call(a, target))
}
