//! Multi-seed deterministic chaos simulation (`### Simulate (N seeds)`) parser and verifier.

use crate::ast::{Budget, ExportSpec, SimulateOp, SimulateScenario};
use crate::markdown_cases::{parse_seed_or_const, resolve_case_value};
use crate::markdown_helpers::md_err;
use crate::markdown_values::parse_case_value;
use crate::parser::SpecParseError;
use crate::scenarios::{check_budget_limits, typed_vals_match};
use crate::verify::VerifyFailure;
use std::collections::BTreeMap;
use std::path::PathBuf;
use terrane_ir::{Module, Type};
use terrane_wasm::{RunConfig, TypedVal, run_wasm_typed};

const MAX_SIMULATE_SEEDS: u32 = 10_000;

#[derive(Debug, Clone, Copy)]
pub(crate) struct SimulateHeader {
    pub(crate) seeds: u32,
    pub(crate) seed_start: u64,
}

pub(crate) struct SimulateRunStats {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

pub(crate) fn parse_simulate_heading(
    heading: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<SimulateHeader, SpecParseError> {
    let Some(open) = heading.find('(') else {
        return Err(md_err(
            line_no,
            "Simulate heading must be '### Simulate (<N> seeds)' or '### Simulate (<N> seeds, seed_start: <S>)'",
        ));
    };
    let Some(close) = heading.rfind(')') else {
        return Err(md_err(line_no, "unclosed '(' in Simulate heading"));
    };
    if close < open {
        return Err(md_err(line_no, "malformed parentheses in Simulate heading"));
    }
    let inner = heading[open + 1..close].trim();
    let mut parts = inner.split(',');
    let seeds_part = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| md_err(line_no, "missing seed count in Simulate heading"))?;
    let count_tok = seeds_part
        .split_whitespace()
        .next()
        .ok_or_else(|| md_err(line_no, "missing seed count in Simulate heading"))?;
    let seeds_u64 = parse_seed_or_const(count_tok, line_no, consts)?;
    let seeds = u32::try_from(seeds_u64)
        .ok()
        .filter(|&n| (1..=MAX_SIMULATE_SEEDS).contains(&n))
        .ok_or_else(|| {
            md_err(
                line_no,
                format!("Simulate seed count must be in 1..={MAX_SIMULATE_SEEDS}, got {seeds_u64}"),
            )
        })?;

    let mut seed_start = 1u64;
    for opt in parts {
        let opt = opt.trim();
        if opt.is_empty() {
            continue;
        }
        let Some((k, v)) = opt.split_once(':').or_else(|| opt.split_once('=')) else {
            return Err(md_err(
                line_no,
                format!("unrecognized Simulate option '{opt}'; expected 'seed_start: <N>'"),
            ));
        };
        let key = k.trim().to_ascii_lowercase();
        if key == "seed_start" || key == "start" || key == "seed" {
            seed_start = parse_seed_or_const(v, line_no, consts)?;
        } else {
            return Err(md_err(
                line_no,
                format!("unknown Simulate option '{key}'; expected 'seed_start'"),
            ));
        }
    }

    Ok(SimulateHeader { seeds, seed_start })
}

pub(crate) fn parse_simulate_bullet(
    bullet: &str,
    line_no: usize,
    hdr: SimulateHeader,
    exp: &ExportSpec,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<SimulateScenario, SpecParseError> {
    let Some((lhs_raw, op, rhs_raw)) = split_top_level_cmp(bullet) else {
        return Err(md_err(
            line_no,
            "Simulate rule must be '`fn(args...)` <op> `expected`' where <op> is ==, !=, <, <=, >, or >=",
        ));
    };
    let lhs = lhs_raw.trim().trim_matches('`').trim();
    let Some(open) = lhs.find('(') else {
        return Err(md_err(
            line_no,
            format!(
                "left side of Simulate rule must be a function call `fn(args...)`, got '{lhs}'"
            ),
        ));
    };
    if !lhs.ends_with(')') {
        return Err(md_err(
            line_no,
            format!("unclosed '(' in Simulate call '{lhs}'"),
        ));
    }
    let callee = lhs[..open].trim();
    if callee != exp.name {
        return Err(md_err(
            line_no,
            format!(
                "Simulate rule calls '{callee}', which does not match enclosing function '{}'",
                exp.name
            ),
        ));
    }
    let args_inner = lhs[open + 1..lhs.len() - 1].trim();
    let raw_args = if args_inner.is_empty() {
        Vec::new()
    } else {
        split_top_level_commas(args_inner, line_no)?
    };
    if raw_args.len() != exp.params.len() {
        return Err(md_err(
            line_no,
            format!(
                "Simulate call '{callee}' passed {} arg(s), expected {}",
                raw_args.len(),
                exp.params.len()
            ),
        ));
    }
    let mut args = Vec::with_capacity(raw_args.len());
    for raw in &raw_args {
        args.push(parse_case_value(raw, line_no, consts)?);
    }
    let expected = parse_case_value(rhs_raw.trim(), line_no, consts)?;
    Ok(SimulateScenario {
        callee: exp.name.clone(),
        seeds: hdr.seeds,
        seed_start: hdr.seed_start,
        args,
        op,
        expected,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_simulate_scenario(
    sim: &SimulateScenario,
    module: &Module,
    wasm: &[u8],
    base_cfg: &RunConfig,
    budget: &Budget,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> SimulateRunStats {
    let mut stats = SimulateRunStats {
        passed: 0,
        peak_fuel: 0,
        peak_arena_bytes: 0,
    };
    let Some((resolved_args, expected_val)) = resolve_sim_inputs(sim, fixture_roots, failures)
    else {
        return stats;
    };
    let ret_ty = module
        .functions
        .iter()
        .find(|f| f.name == sim.callee)
        .map_or(&Type::I64, |f| &f.ret);

    for offset in 0..u64::from(sim.seeds) {
        let seed = sim.seed_start.wrapping_add(offset);
        let mut cfg = base_cfg.clone();
        cfg.seed = seed;
        let label = format!("{} [seed {seed}]", sim.callee);
        let res = match run_wasm_typed(wasm, module, &sim.callee, &resolved_args, &cfg) {
            Ok(r) => r,
            Err(e) => {
                failures.push(VerifyFailure {
                    stage: "simulate".to_owned(),
                    message: format!("{label} trapped/failed: {e}"),
                    witness: Some(BTreeMap::from([("seed".to_owned(), seed.to_string())])),
                });
                return stats;
            }
        };
        if offset == 0
            && !verify_replay_determinism(
                module,
                wasm,
                &sim.callee,
                &resolved_args,
                &cfg,
                &res,
                failures,
            )
        {
            return stats;
        }
        stats.peak_fuel = stats.peak_fuel.max(res.fuel_consumed);
        stats.peak_arena_bytes = stats.peak_arena_bytes.max(res.arena_bytes_used);

        let cmp_ok = check_sim_comparison(&res.return_val, sim.op, &expected_val, ret_ty, module);
        if !cmp_ok {
            failures.push(VerifyFailure {
                stage: "simulate".to_owned(),
                message: format!(
                    "{label} returned {}, violating invariant {:?} {expected_val}",
                    res.return_val, sim.op
                ),
                witness: Some(BTreeMap::from([("seed".to_owned(), seed.to_string())])),
            });
            return stats;
        }
        if !check_budget_limits(
            &label,
            res.fuel_consumed,
            res.arena_bytes_used,
            budget,
            failures,
        ) {
            return stats;
        }
        stats.passed += 1;
    }
    stats
}

fn resolve_sim_inputs(
    sim: &SimulateScenario,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> Option<(Vec<TypedVal>, TypedVal)> {
    let mut args = Vec::with_capacity(sim.args.len());
    for a in &sim.args {
        match resolve_case_value(a, fixture_roots) {
            Ok(v) => args.push(v),
            Err(msg) => {
                failures.push(VerifyFailure {
                    stage: "simulate".to_owned(),
                    message: format!("{} fixture load failed: {msg}", sim.callee),
                    witness: None,
                });
                return None;
            }
        }
    }
    let expected = match resolve_case_value(&sim.expected, fixture_roots) {
        Ok(v) => v,
        Err(msg) => {
            failures.push(VerifyFailure {
                stage: "simulate".to_owned(),
                message: format!("{} expected fixture load failed: {msg}", sim.callee),
                witness: None,
            });
            return None;
        }
    };
    Some((args, expected))
}

fn verify_replay_determinism(
    module: &Module,
    wasm: &[u8],
    callee: &str,
    args: &[TypedVal],
    cfg: &RunConfig,
    first: &terrane_wasm::TypedRunResult,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let Ok(second) = run_wasm_typed(wasm, module, callee, args, cfg) else {
        failures.push(VerifyFailure {
            stage: "simulate".to_owned(),
            message: format!("{callee} [seed {}] failed on determinism replay", cfg.seed),
            witness: Some(BTreeMap::from([("seed".to_owned(), cfg.seed.to_string())])),
        });
        return false;
    };
    if second.return_val != first.return_val
        || second.stdout != first.stdout
        || second.fuel_consumed != first.fuel_consumed
        || second.arena_bytes_used != first.arena_bytes_used
    {
        failures.push(VerifyFailure {
            stage: "simulate".to_owned(),
            message: format!(
                "{callee} [seed {}] is non-deterministic across replays",
                cfg.seed
            ),
            witness: Some(BTreeMap::from([("seed".to_owned(), cfg.seed.to_string())])),
        });
        return false;
    }
    true
}

fn check_sim_comparison(
    actual: &TypedVal,
    op: SimulateOp,
    expected: &TypedVal,
    ret_ty: &Type,
    module: &Module,
) -> bool {
    match op {
        SimulateOp::Eq => typed_vals_match(actual, expected, ret_ty, module),
        SimulateOp::Ne => !typed_vals_match(actual, expected, ret_ty, module),
        SimulateOp::Lt | SimulateOp::Le | SimulateOp::Gt | SimulateOp::Ge => {
            let (Some(a), Some(b)) = (as_i64(actual), as_i64(expected)) else {
                return false;
            };
            match op {
                SimulateOp::Lt => a < b,
                SimulateOp::Le => a <= b,
                SimulateOp::Gt => a > b,
                SimulateOp::Ge => a >= b,
                SimulateOp::Eq | SimulateOp::Ne => unreachable!(),
            }
        }
    }
}

const fn as_i64(v: &TypedVal) -> Option<i64> {
    match v {
        TypedVal::I64(n) => Some(*n),
        TypedVal::I32(n) => Some(*n as i64),
        _ => None,
    }
}

fn split_top_level_cmp(s: &str) -> Option<(&str, SimulateOp, &str)> {
    split_cmp_pass(s, true).or_else(|| split_cmp_pass(s, false))
}

fn split_cmp_pass(s: &str, respect_ticks: bool) -> Option<(&str, SimulateOp, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_ticks = false;
    let mut in_str = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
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
                    if let Some((op, len)) = match_cmp_op(&bytes[i..]) {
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

fn match_cmp_op(rest: &[u8]) -> Option<(SimulateOp, usize)> {
    match rest {
        [b'=', b'=', ..] => Some((SimulateOp::Eq, 2)),
        [b'!', b'=', ..] => Some((SimulateOp::Ne, 2)),
        [b'<', b'=', ..] => Some((SimulateOp::Le, 2)),
        [b'>', b'=', ..] => Some((SimulateOp::Ge, 2)),
        [b'<', ..] => Some((SimulateOp::Lt, 1)),
        [b'>', ..] => Some((SimulateOp::Gt, 1)),
        _ => None,
    }
}

pub(crate) fn split_top_level_commas(
    s: &str,
    line_no: usize,
) -> Result<Vec<String>, SpecParseError> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut in_str = false;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(s[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if in_str || depth != 0 {
        return Err(md_err(
            line_no,
            format!("unclosed delimiter in Simulate args '{s}'"),
        ));
    }
    out.push(s[start..].trim().to_owned());
    Ok(out)
}
