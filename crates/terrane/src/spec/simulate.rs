//! Multi-seed deterministic chaos simulation (`### Simulate (N seeds)`) parser and verifier.

use crate::ir::{Module, Type};
use crate::spec::ast::{Budget, ExportSpec, SimulateOp, SimulateScenario};
use crate::spec::markdown_cases::resolve_case_value;
use crate::spec::markdown_helpers::md_err;
use crate::spec::markdown_values::parse_case_value;
use crate::spec::parser::SpecParseError;
use crate::spec::scenarios::{check_budget_limits, typed_vals_match};
use crate::spec::verify::VerifyFailure;
use crate::wasm::{
    RunConfig, TypedVal, parse_simulate_bullet_self_hosted, parse_simulate_heading_self_hosted,
    run_wasm_typed,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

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
    let int_consts: Vec<(&str, i64)> = consts
        .iter()
        .filter_map(|(k, v)| match v {
            TypedVal::I64(n) => Some((k.as_str(), *n)),
            TypedVal::I32(n) => Some((k.as_str(), i64::from(*n))),
            _ => None,
        })
        .collect();
    let (seeds, seed_start) = parse_simulate_heading_self_hosted(heading, &int_consts)
        .map_err(|e| md_err(line_no, format!("self-hosted Simulate heading failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))?;
    Ok(SimulateHeader { seeds, seed_start })
}

pub(crate) fn parse_simulate_bullet(
    bullet: &str,
    line_no: usize,
    hdr: SimulateHeader,
    exp: &ExportSpec,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<SimulateScenario, SpecParseError> {
    let parsed = parse_simulate_bullet_self_hosted(bullet, &exp.name)
        .map_err(|e| md_err(line_no, format!("self-hosted Simulate bullet failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))?;
    let op = match parsed.op_tag {
        1 => SimulateOp::Eq,
        2 => SimulateOp::Ne,
        3 => SimulateOp::Lt,
        4 => SimulateOp::Le,
        5 => SimulateOp::Gt,
        6 => SimulateOp::Ge,
        t => return Err(md_err(line_no, format!("unknown Simulate op tag {t}"))),
    };
    if parsed.args.len() != exp.params.len() {
        return Err(md_err(
            line_no,
            format!(
                "Simulate call '{}' passed {} arg(s), expected {}",
                exp.name,
                parsed.args.len(),
                exp.params.len()
            ),
        ));
    }
    let mut args = Vec::with_capacity(parsed.args.len());
    for raw in &parsed.args {
        args.push(parse_case_value(raw, line_no, consts)?);
    }
    let expected = parse_case_value(&parsed.rhs, line_no, consts)?;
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
    first: &crate::wasm::TypedRunResult,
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
