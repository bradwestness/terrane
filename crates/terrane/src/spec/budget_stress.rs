//! Automatic extremal boundary budget stress testing.
//!
//! Domain extraction, transitive relational bound propagation, corner combination, and checked
//! predicate filtering run inside `compiler/bootstrap/spec_verify.wasm`; this thin host harness
//! executes the returned extremal tuples in Wasmtime to enforce `Fuel` and `Memory` budgets.

use crate::ir::{Module, Type, format_expr};
use crate::spec::ast::{ExportSpec, Spec};
use crate::spec::verify::VerifyFailure;
use crate::wasm::{RunConfig, TypedVal, run_wasm_typed, synthesize_extremal_corners_self_hosted};
use std::collections::BTreeMap;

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

fn type_tag(ty: &Type) -> u8 {
    match ty {
        Type::I64 => 1,
        Type::I32 => 2,
        Type::Bool => 3,
        Type::Bytes => 4,
        Type::Buf => 5,
        _ => 0,
    }
}

fn synthesize_extremal_corners(exp: &ExportSpec) -> Option<Vec<Vec<TypedVal>>> {
    if exp.params.is_empty() || exp.requires.is_empty() {
        return None;
    }
    let params: Vec<(&str, u8)> = exp
        .params
        .iter()
        .map(|p| (p.name.as_str(), type_tag(&p.ty)))
        .collect();
    if params.iter().any(|(_, t)| *t == 0) {
        return None;
    }
    let req_sexpr = if exp.requires.len() == 1 {
        format_expr(&exp.requires[0])
    } else {
        let mut s = String::from("(and");
        for req in &exp.requires {
            s.push(' ');
            s.push_str(&format_expr(req));
        }
        s.push(')');
        s
    };
    let rows = synthesize_extremal_corners_self_hosted(&params, &req_sexpr).ok()?;
    if rows.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut vals = Vec::with_capacity(exp.params.len());
        for (p, &v) in exp.params.iter().zip(row.iter()) {
            let tv = match p.ty {
                Type::I64 => TypedVal::I64(v),
                Type::I32 => TypedVal::I32(i32::try_from(v).ok()?),
                Type::Bool => TypedVal::Bool(v != 0),
                Type::Bytes => TypedVal::Bytes(vec![0u8; usize::try_from(v).ok()?]),
                Type::Buf => TypedVal::Buf(vec![0i64; usize::try_from(v).ok()?]),
                _ => return None,
            };
            vals.push(tv);
        }
        out.push(vals);
    }
    Some(out)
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
