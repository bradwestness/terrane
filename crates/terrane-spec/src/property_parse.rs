//! Parser for structured `### Fuzz (...)` and algebraic/round-trip `### Property (...)` sections.
//!
//! Supports:
//! - Integer ranges: `` `x` in `lo..=hi` `` or `` `x` from lo to hi ``
//! - Byte slices: `` `s`: bytes len `0..=64` `` or `` `s`: ascii len `0..=64` ``
//! - Buffers: `` `xs`: buf len `0..=32` `` (with optional `elem -100..=100`)
//! - Multi-variable headings: `Property (50 runs, s: ascii len 0..=32, k in 0..=25)`
//! - Algebraic/differential rules: `decrypt(encrypt(s, k), k) == s`

use crate::ast::{
    AlgebraicPropertyScenario, FuzzGen, FuzzVar, PropertyScenario, Scenario, SimulateOp,
};
use crate::expr_parser::parse_inline_expr;
use crate::markdown::is_valid_ident;
use crate::markdown_helpers::{extract_code_or_rest, md_err, parse_u64_num};
use crate::markdown_values::parse_int_or_const;
use crate::parser::SpecParseError;
use std::collections::BTreeMap;
use terrane_ir::Expr;
use terrane_wasm::{TypedVal, split_top_level_self_hosted};

/// Maximum synthesized `bytes`/`ascii`/`buf` length per fuzz run.
const MAX_FUZZ_SLICE_LEN: usize = 4_096;

/// Parsed `### Fuzz (...)` or `### Property (...)` heading.
#[derive(Debug, Clone)]
pub(crate) struct PropertyHeader {
    pub(crate) seeds: u32,
    pub(crate) vars: Vec<FuzzVar>,
    pub(crate) is_property_heading: bool,
}

/// Parses a `### Fuzz (...)` or `### Property (...)` heading into a [`PropertyHeader`].
pub(crate) fn parse_property_heading(
    heading: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<PropertyHeader, SpecParseError> {
    let is_property_heading = heading.to_ascii_lowercase().starts_with("property");
    let Some(open) = heading.find('(') else {
        return Err(md_err(
            line_no,
            "Fuzz/Property heading must include '(<N> runs, <var spec>, ...)'",
        ));
    };
    let Some(close) = heading.rfind(')') else {
        return Err(md_err(line_no, "unclosed '(' in Fuzz/Property heading"));
    };
    if close < open {
        return Err(md_err(
            line_no,
            "malformed parentheses in Fuzz/Property heading",
        ));
    }
    let inner = heading[open + 1..close].trim();
    let parts = split_top_level_self_hosted(inner, b',', false)
        .map_err(|e| {
            md_err(
                line_no,
                format!("failed to split Fuzz/Property heading: {e}"),
            )
        })?
        .map_err(|e| {
            md_err(
                line_no,
                format!("failed to split Fuzz/Property heading: {e}"),
            )
        })?;
    if parts.len() < 2 {
        return Err(md_err(
            line_no,
            "Fuzz/Property heading must separate run count and variable generator(s) with ','",
        ));
    }

    let runs_num = parts[0]
        .split_whitespace()
        .next()
        .ok_or_else(|| md_err(line_no, "missing run count in Fuzz/Property heading"))?;
    let seeds_u64 = parse_u64_num(runs_num, line_no)?;
    let seeds = u32::try_from(seeds_u64)
        .ok()
        .filter(|&n| n <= 100_000)
        .ok_or_else(|| md_err(line_no, "Fuzz/Property run count must be <= 100000"))?;

    let mut vars: Vec<FuzzVar> = Vec::new();
    let mut i = 1usize;
    while i < parts.len() {
        let seg = parts[i].trim();
        // Optional `elem <lo..=hi>` clause attaches to the immediately preceding `buf` var.
        if seg.to_ascii_lowercase().starts_with("elem ")
            && let Some(prev) = vars.last_mut()
            && let FuzzGen::Buf {
                elem_lo, elem_hi, ..
            } = &mut prev.generator
        {
            let range_tok = seg[5..].trim().trim_matches('`');
            let (lo, hi) = parse_range_token(range_tok, line_no, consts)?;
            if lo > hi {
                return Err(md_err(line_no, format!("empty buf elem range {lo}..={hi}")));
            }
            *elem_lo = lo;
            *elem_hi = hi;
            i += 1;
            continue;
        }
        vars.push(parse_var_binding(seg, line_no, consts)?);
        i += 1;
    }

    if vars.is_empty() {
        return Err(md_err(
            line_no,
            "Fuzz/Property heading must declare at least one variable generator",
        ));
    }

    Ok(PropertyHeader {
        seeds,
        vars,
        is_property_heading,
    })
}

fn parse_var_binding(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<FuzzVar, SpecParseError> {
    if let Some((lhs, rhs)) = raw.split_once(':') {
        let var = lhs.trim().trim_matches('`');
        if !is_valid_ident(var) {
            return Err(md_err(line_no, format!("invalid variable name '{var}'")));
        }
        let generator = parse_typed_gen(rhs.trim(), line_no, consts)?;
        return Ok(FuzzVar {
            name: var.to_owned(),
            generator,
        });
    }

    let tokens: Vec<&str> = raw.split_whitespace().collect();
    if tokens.len() < 3 {
        return Err(md_err(
            line_no,
            "variable generator must be '`<var>` in `<lo>..=<hi>`', '`<var>` from <lo> to <hi>', or '`<var>`: bytes|ascii|buf len `<lo>..=<hi>`'",
        ));
    }
    let var = tokens[0].trim_matches('`');
    if !is_valid_ident(var) {
        return Err(md_err(line_no, format!("invalid fuzz variable '{var}'")));
    }
    let (lo, hi) = if tokens.len() == 3 && tokens[1].eq_ignore_ascii_case("in") {
        parse_range_token(tokens[2].trim_matches('`'), line_no, consts)?
    } else if tokens.len() == 5
        && tokens[1].eq_ignore_ascii_case("from")
        && tokens[3].eq_ignore_ascii_case("to")
    {
        let lo = parse_i64_or_err(tokens[2], line_no, consts)?;
        let hi = parse_i64_or_err(tokens[4], line_no, consts)?;
        (lo, hi)
    } else {
        return Err(md_err(line_no, format!("unrecognized fuzz range '{raw}'")));
    };
    if lo > hi {
        return Err(md_err(line_no, format!("empty fuzz range {lo}..={hi}")));
    }
    Ok(FuzzVar {
        name: var.to_owned(),
        generator: FuzzGen::IntRange { lo, hi },
    })
}

fn parse_typed_gen(
    spec: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<FuzzGen, SpecParseError> {
    let tokens: Vec<&str> = spec.split_whitespace().collect();
    if tokens.is_empty() {
        return Err(md_err(line_no, "missing generator type after ':'"));
    }
    let kind = tokens[0].trim_matches('`').to_ascii_lowercase();
    let range_raw = if tokens.len() == 3 && tokens[1].eq_ignore_ascii_case("len") {
        tokens[2].trim_matches('`')
    } else if tokens.len() == 2 {
        tokens[1].trim_matches('`')
    } else {
        return Err(md_err(
            line_no,
            format!("expected '{kind} len `<lo>..=<hi>`', got '{spec}'"),
        ));
    };
    let (lo, hi) = parse_range_token(range_raw, line_no, consts)?;
    if lo < 0 || lo > hi {
        return Err(md_err(
            line_no,
            format!("invalid slice length range {lo}..={hi}"),
        ));
    }
    let min_len = usize::try_from(lo).map_err(|_| md_err(line_no, "length range underflow"))?;
    let max_len = usize::try_from(hi)
        .ok()
        .filter(|&n| n <= MAX_FUZZ_SLICE_LEN)
        .ok_or_else(|| {
            md_err(
                line_no,
                format!("fuzz slice max length {hi} exceeds cap {MAX_FUZZ_SLICE_LEN}"),
            )
        })?;
    match kind.as_str() {
        "bytes" => Ok(FuzzGen::Bytes { min_len, max_len }),
        "ascii" => Ok(FuzzGen::Ascii { min_len, max_len }),
        "buf" => Ok(FuzzGen::Buf {
            min_len,
            max_len,
            elem_lo: -1_000,
            elem_hi: 1_000,
        }),
        other => Err(md_err(
            line_no,
            format!("unknown fuzz generator type '{other}'; expected bytes, ascii, or buf"),
        )),
    }
}

/// Parses one bullet under `### Fuzz` or `### Property`.
/// Preserves legacy `Scenario::Property` for single-`i64` `Fuzz` rules of the form `callee(args) == expr`,
/// and produces `Scenario::AlgebraicProperty` for `Property` headings, structured `bytes`/`ascii`/`buf`/multi-var
/// generators, or general algebraic/differential rules.
pub(crate) fn parse_property_bullet(
    bullet: &str,
    line_no: usize,
    hdr: &PropertyHeader,
    expected_callee: &str,
) -> Result<Scenario, SpecParseError> {
    let Some((lhs_raw, op, rhs_raw)) = split_top_level_relop(bullet) else {
        return Err(md_err(
            line_no,
            "Fuzz/Property rule must be '`<lhs>` ==|!=|<|<=|>|>= `<rhs>`'",
        ));
    };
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

fn split_top_level_relop(s: &str) -> Option<(&str, SimulateOp, &str)> {
    split_relop_pass(s, true).or_else(|| split_relop_pass(s, false))
}

fn split_relop_pass(s: &str, respect_ticks: bool) -> Option<(&str, SimulateOp, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_ticks = false;
    let mut in_str = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if respect_ticks && b == b'`' {
            in_ticks = !in_ticks;
            i += 1;
            continue;
        }
        if !in_ticks {
            match b {
                b'"' => in_str = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                _ if depth == 0 => {
                    if let Some((op, len)) = match_relop(bytes, i) {
                        return Some((&s[..i], op, &s[i + len..]));
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn match_relop(bytes: &[u8], i: usize) -> Option<(SimulateOp, usize)> {
    let next = bytes.get(i + 1).copied();
    match (bytes[i], next) {
        (b'=', Some(b'=')) => Some((SimulateOp::Eq, 2)),
        (b'!', Some(b'=')) => Some((SimulateOp::Ne, 2)),
        (b'<', Some(b'=')) => Some((SimulateOp::Le, 2)),
        (b'>', Some(b'=')) => Some((SimulateOp::Ge, 2)),
        (b'<', _) => Some((SimulateOp::Lt, 1)),
        (b'>', _) => Some((SimulateOp::Gt, 1)),
        _ => None,
    }
}

fn parse_i64_or_err(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<i64, SpecParseError> {
    parse_int_or_const(raw, consts).ok_or_else(|| {
        md_err(
            line_no,
            format!("invalid integer '{raw}' in Fuzz/Property heading"),
        )
    })
}

fn parse_range_token(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<(i64, i64), SpecParseError> {
    if let Some((a, b)) = raw.split_once("..=") {
        let lo = parse_i64_or_err(a, line_no, consts)?;
        let hi = parse_i64_or_err(b, line_no, consts)?;
        Ok((lo, hi))
    } else if let Some((a, b)) = raw.split_once("..") {
        let lo = parse_i64_or_err(a, line_no, consts)?;
        let hi_excl = parse_i64_or_err(b, line_no, consts)?;
        let hi = hi_excl
            .checked_sub(1)
            .ok_or_else(|| md_err(line_no, "range upper bound underflow"))?;
        Ok((lo, hi))
    } else {
        Err(md_err(
            line_no,
            format!("expected '<lo>..=<hi>' or '<lo>..<hi>', got '{raw}'"),
        ))
    }
}
