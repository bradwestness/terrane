//! Automatic extremal boundary budget stress testing.
//!
//! Whenever a `.trn.md` spec declares `Fuel` or `Memory` budgets, this module synthesizes
//! worst-case boundary tuples from each exported function's `Given` (`requires`) bounds and
//! executes them in Wasmtime to ensure `Fuel` and `Memory` ceilings hold at maximum scale.

use crate::ast::{ExportSpec, Spec};
use crate::req_bounds::{
    BoundKey, Domain, eval_all_requires, extract_bounds, propagate_relational_bounds,
};
use crate::verify::VerifyFailure;
use std::collections::BTreeMap;
use terrane_ir::{Module, Type};
use terrane_wasm::{RunConfig, TypedVal, run_wasm_typed};

/// Maximum number of extremal corner tuples executed per export.
const MAX_CORNERS_PER_EXPORT: usize = 16;

/// Maximum synthesized `bytes` / `buf` length during automatic extremal stress probing.
const MAX_SYNTH_BUFFER_LEN: i64 = 65_536;

/// Telemetry collected from automatic extremal boundary budget probes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StressMetrics {
    pub(crate) probes_passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

struct StressCtx<'a> {
    spec: &'a Spec,
    module: &'a Module,
    wasm: &'a [u8],
    run_cfg: RunConfig,
}

/// Runs extremal boundary budget stress probes across every bounded export in `spec`.
pub(crate) fn run_extremal_budget_stress(
    spec: &Spec,
    module: &Module,
    wasm: &[u8],
    failures: &mut Vec<VerifyFailure>,
) -> StressMetrics {
    if spec.budget.max_fuel.is_none() && spec.budget.max_arena_bytes.is_none() {
        return StressMetrics::default();
    }
    let exec_fuel_limit = spec
        .budget
        .max_fuel
        .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000));
    let ctx = StressCtx {
        spec,
        module,
        wasm,
        run_cfg: RunConfig {
            fuel_limit: exec_fuel_limit,
            ..RunConfig::default()
        },
    };

    let mut metrics = StressMetrics::default();
    for exp in &spec.exports {
        let Some(corners) = synthesize_extremal_corners(exp) else {
            continue;
        };
        for corner in corners {
            execute_extremal_probe(&ctx, exp, &corner, &mut metrics, failures);
        }
    }
    metrics
}

fn synthesize_extremal_corners(exp: &ExportSpec) -> Option<Vec<Vec<TypedVal>>> {
    if exp.params.is_empty() || exp.requires.is_empty() {
        return None;
    }
    let mut domains: BTreeMap<BoundKey, Domain> = BTreeMap::new();
    for p in &exp.params {
        match p.ty {
            Type::I64 | Type::I32 => {
                domains.insert(BoundKey::Var(p.name.clone()), Domain::default());
            }
            Type::Bytes | Type::Buf => {
                let mut d = Domain::default();
                d.tighten_lo(0);
                domains.insert(BoundKey::Len(p.name.clone()), d);
            }
            Type::Bool => {}
            _ => return None,
        }
    }

    let mut rels = Vec::new();
    for req in &exp.requires {
        extract_bounds(req, &mut domains, &mut rels);
    }
    propagate_relational_bounds(&mut domains, &rels);

    let mut per_param: Vec<Vec<TypedVal>> = Vec::with_capacity(exp.params.len());
    for p in &exp.params {
        per_param.push(candidates_for_param(&p.name, &p.ty, &domains)?);
    }

    let raw_corners = combine_corners(&per_param);
    let mut valid = Vec::new();
    for tuple in raw_corners {
        match eval_all_requires(exp, &tuple) {
            Some(true) => valid.push(tuple),
            Some(false) => {}
            None => return None,
        }
    }
    (!valid.is_empty()).then_some(valid)
}

fn candidates_for_param(
    name: &str,
    ty: &Type,
    domains: &BTreeMap<BoundKey, Domain>,
) -> Option<Vec<TypedVal>> {
    match ty {
        Type::Bool => Some(vec![TypedVal::Bool(false), TypedVal::Bool(true)]),
        Type::I64 => {
            let d = domains.get(&BoundKey::Var(name.to_owned()))?;
            let (lo, hi) = (d.lo?, d.hi?);
            if lo > hi {
                return None;
            }
            Some(if lo == hi {
                vec![TypedVal::I64(lo)]
            } else {
                vec![TypedVal::I64(lo), TypedVal::I64(hi)]
            })
        }
        Type::I32 => {
            let d = domains.get(&BoundKey::Var(name.to_owned()))?;
            let lo = d.lo?.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
            let hi = d.hi?.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
            if lo > hi {
                return None;
            }
            let (lo32, hi32) = (i32::try_from(lo).ok()?, i32::try_from(hi).ok()?);
            Some(if lo32 == hi32 {
                vec![TypedVal::I32(lo32)]
            } else {
                vec![TypedVal::I32(lo32), TypedVal::I32(hi32)]
            })
        }
        Type::Bytes | Type::Buf => {
            let d = domains.get(&BoundKey::Len(name.to_owned()))?;
            let lo = d.lo?.max(0);
            let hi = d.hi?;
            if lo > hi || hi > MAX_SYNTH_BUFFER_LEN {
                return None;
            }
            let (lo_len, hi_len) = (usize::try_from(lo).ok()?, usize::try_from(hi).ok()?);
            let mk = |n| match ty {
                Type::Bytes => TypedVal::Bytes(vec![0u8; n]),
                _ => TypedVal::Buf(vec![0i64; n]),
            };
            Some(if lo_len == hi_len {
                vec![mk(lo_len)]
            } else {
                vec![mk(lo_len), mk(hi_len)]
            })
        }
        _ => None,
    }
}

fn combine_corners(per_param: &[Vec<TypedVal>]) -> Vec<Vec<TypedVal>> {
    let total: usize = per_param
        .iter()
        .try_fold(1usize, |acc, v| acc.checked_mul(v.len()))
        .unwrap_or(usize::MAX);
    if total <= MAX_CORNERS_PER_EXPORT {
        let mut acc = vec![Vec::with_capacity(per_param.len())];
        for vals in per_param {
            let mut next = Vec::with_capacity(acc.len() * vals.len());
            for prefix in &acc {
                for v in vals {
                    let mut row = prefix.clone();
                    row.push(v.clone());
                    next.push(row);
                }
            }
            acc = next;
        }
        return acc;
    }

    let mins: Vec<TypedVal> = per_param.iter().map(|v| v[0].clone()).collect();
    let maxs: Vec<TypedVal> = per_param.iter().map(|v| v[v.len() - 1].clone()).collect();
    let mut out = vec![mins.clone(), maxs.clone()];
    for (idx, vals) in per_param.iter().enumerate() {
        if out.len() >= MAX_CORNERS_PER_EXPORT {
            break;
        }
        if vals.len() > 1 {
            let mut flip_hi = mins.clone();
            flip_hi[idx] = vals[vals.len() - 1].clone();
            if !out.contains(&flip_hi) {
                out.push(flip_hi);
            }
            if out.len() < MAX_CORNERS_PER_EXPORT {
                let mut flip_lo = maxs.clone();
                flip_lo[idx] = vals[0].clone();
                if !out.contains(&flip_lo) {
                    out.push(flip_lo);
                }
            }
        }
    }
    out
}

fn execute_extremal_probe(
    ctx: &StressCtx<'_>,
    exp: &ExportSpec,
    args: &[TypedVal],
    metrics: &mut StressMetrics,
    failures: &mut Vec<VerifyFailure>,
) {
    let witness = build_witness(exp, args);
    let res = match run_wasm_typed(ctx.wasm, ctx.module, &exp.name, args, &ctx.run_cfg) {
        Ok(r) => r,
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "budget".to_owned(),
                message: format!(
                    "extremal budget stress on '{}' failed/trapped: {e}",
                    exp.name
                ),
                witness: Some(witness),
            });
            return;
        }
    };

    metrics.peak_fuel = metrics.peak_fuel.max(res.fuel_consumed);
    metrics.peak_arena_bytes = metrics.peak_arena_bytes.max(res.arena_bytes_used);

    let mut ok = true;
    if let Some(max_fuel) = ctx.spec.budget.max_fuel
        && res.fuel_consumed > max_fuel
    {
        failures.push(VerifyFailure {
            stage: "budget".to_owned(),
            message: format!(
                "extremal input on '{}' consumed {} fuel, exceeding budget max_fuel {max_fuel}",
                exp.name, res.fuel_consumed
            ),
            witness: Some(witness.clone()),
        });
        ok = false;
    }
    if let Some(max_arena) = ctx.spec.budget.max_arena_bytes
        && res.arena_bytes_used > max_arena
    {
        failures.push(VerifyFailure {
            stage: "budget".to_owned(),
            message: format!(
                "extremal input on '{}' used {} arena bytes, exceeding budget max_arena_bytes {max_arena}",
                exp.name, res.arena_bytes_used
            ),
            witness: Some(witness),
        });
        ok = false;
    }
    if ok {
        metrics.probes_passed += 1;
    }
}

fn build_witness(exp: &ExportSpec, args: &[TypedVal]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (p, v) in exp.params.iter().zip(args.iter()) {
        let repr = match v {
            TypedVal::I64(n) => n.to_string(),
            TypedVal::I32(n) => n.to_string(),
            TypedVal::Bool(b) => b.to_string(),
            TypedVal::Bytes(b) => format!("bytes(len={})", b.len()),
            TypedVal::Buf(b) => format!("buf(len={})", b.len()),
            other => format!("{other:?}"),
        };
        map.insert(p.name.clone(), repr);
    }
    map
}
