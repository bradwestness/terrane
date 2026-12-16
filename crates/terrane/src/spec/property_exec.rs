//! Thin Wasmtime host trampoline for algebraic, round-trip, and differential properties
//! (`Scenario::AlgebraicProperty`), backed by `spec_verify.wasm::generate_fuzz_batch` and
//! `orchestrator.wasm::{eval_prop_step, compare_prop_vals}`.

use crate::ir::{Module, format_sexpr};
use crate::spec::ast::{AlgebraicPropertyScenario, Budget, FuzzGen, SimulateOp};
use crate::spec::scenarios::check_budget_limits;
use crate::spec::verify::VerifyFailure;
use crate::wasm::{
    RunConfig, SelfHostFuzzGen, SelfHostPropStep, TypedVal, compare_prop_vals_self_hosted,
    encode_typed_val_tlv, eval_prop_step_self_hosted, generate_fuzz_batch_self_hosted,
    run_wasm_typed,
};
use std::collections::BTreeMap;

/// Metrics collected from running an [`AlgebraicPropertyScenario`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PropertyRunStats {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

struct PropCtx<'a> {
    module: &'a Module,
    wasm: &'a [u8],
    run_cfg: &'a RunConfig,
    budget: &'a Budget,
    meta_tlv: Vec<u8>,
    stats: PropertyRunStats,
    failures: &'a mut Vec<VerifyFailure>,
}

fn build_fuzz_gens(prop: &AlgebraicPropertyScenario) -> Vec<SelfHostFuzzGen> {
    prop.vars
        .iter()
        .map(|v| match v.generator {
            FuzzGen::IntRange { lo, hi } => SelfHostFuzzGen::IntRange { lo, hi },
            FuzzGen::Bytes { min_len, max_len } => SelfHostFuzzGen::Bytes { min_len, max_len },
            FuzzGen::Ascii { min_len, max_len } => SelfHostFuzzGen::Ascii { min_len, max_len },
            FuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            } => SelfHostFuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            },
        })
        .collect()
}

/// Runs `prop` across `prop.seeds` deterministic corpus + mutated inputs.
pub(crate) fn run_algebraic_property(
    prop: &AlgebraicPropertyScenario,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    property_seed: u64,
    failures: &mut Vec<VerifyFailure>,
) -> PropertyRunStats {
    let gens = build_fuzz_gens(prop);
    let batch = match generate_fuzz_batch_self_hosted(
        &gens,
        prop.seeds,
        property_seed ^ 0xA16E_B4A1_C000_0001,
    ) {
        Ok(b) => b,
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "property".to_owned(),
                message: format!("self-hosted fuzz batch generator failed: {e}"),
                witness: None,
            });
            return PropertyRunStats::default();
        }
    };
    let lhs_src = format_sexpr(&prop.lhs);
    let rhs_src = format_sexpr(&prop.rhs);
    let mut ctx = PropCtx {
        module,
        wasm,
        run_cfg,
        budget,
        meta_tlv: encode_module_meta(module),
        stats: PropertyRunStats::default(),
        failures,
    };

    for (run_idx, row) in batch.into_iter().enumerate() {
        let mut env: BTreeMap<String, TypedVal> = BTreeMap::new();
        for (var, val) in prop.vars.iter().zip(row) {
            env.insert(var.name.clone(), val);
        }
        let env_tlv = match encode_env_tlv(&env) {
            Ok(b) => b,
            Err(msg) => {
                ctx.failures.push(VerifyFailure {
                    stage: "property".to_owned(),
                    message: msg,
                    witness: Some(format_witness(&env, None, None)),
                });
                return ctx.stats;
            }
        };

        let lhs_val = match eval_prop_trampoline(&lhs_src, &env_tlv, &mut ctx) {
            Ok(v) => v,
            Err(msg) => {
                ctx.failures.push(VerifyFailure {
                    stage: "property".to_owned(),
                    message: format!("property LHS evaluation failed: {msg}"),
                    witness: Some(format_witness(&env, None, None)),
                });
                return ctx.stats;
            }
        };
        let rhs_val = match eval_prop_trampoline(&rhs_src, &env_tlv, &mut ctx) {
            Ok(v) => v,
            Err(msg) => {
                ctx.failures.push(VerifyFailure {
                    stage: "property".to_owned(),
                    message: format!("property RHS evaluation failed: {msg}"),
                    witness: Some(format_witness(&env, Some(&lhs_val), None)),
                });
                return ctx.stats;
            }
        };

        let mut lhs_tlv = Vec::new();
        let mut rhs_tlv = Vec::new();
        let cmp_ok = encode_typed_val_tlv(&lhs_val, &mut lhs_tlv)
            .and_then(|()| encode_typed_val_tlv(&rhs_val, &mut rhs_tlv))
            .and_then(|()| {
                compare_prop_vals_self_hosted(op_code(prop.op), &lhs_tlv, &rhs_tlv, &ctx.meta_tlv)
            })
            .unwrap_or(false);
        if !cmp_ok {
            ctx.failures.push(VerifyFailure {
                stage: "property".to_owned(),
                message: format!(
                    "property falsified on run #{run_idx}: {lhs_val} {} {rhs_val} was false",
                    op_symbol(prop.op)
                ),
                witness: Some(format_witness(&env, Some(&lhs_val), Some(&rhs_val))),
            });
            return ctx.stats;
        }
        ctx.stats.passed += 1;
    }

    ctx.stats
}

fn eval_prop_trampoline(
    expr_src: &str,
    env_tlv: &[u8],
    ctx: &mut PropCtx<'_>,
) -> Result<TypedVal, String> {
    let mut cache_tlv = vec![0u8; 4];
    let mut call_count: u32 = 0;
    loop {
        match eval_prop_step_self_hosted(expr_src, env_tlv, &cache_tlv, &ctx.meta_tlv)
            .map_err(|e| format!("self-hosted property evaluator failed: {e}"))?
        {
            SelfHostPropStep::Done(val) => return Ok(val),
            SelfHostPropStep::Error(msg) => return Err(msg),
            SelfHostPropStep::NeedCall { callee, args } => {
                let res = run_wasm_typed(ctx.wasm, ctx.module, &callee, &args, ctx.run_cfg)
                    .map_err(|e| format!("{callee} trapped/failed: {e}"))?;
                ctx.stats.peak_fuel = ctx.stats.peak_fuel.max(res.fuel_consumed);
                ctx.stats.peak_arena_bytes = ctx.stats.peak_arena_bytes.max(res.arena_bytes_used);
                if !check_budget_limits(
                    &callee,
                    res.fuel_consumed,
                    res.arena_bytes_used,
                    ctx.budget,
                    ctx.failures,
                ) {
                    return Err(format!("{callee} exceeded resource budget"));
                }
                encode_typed_val_tlv(&res.return_val, &mut cache_tlv)
                    .map_err(|e| format!("failed to encode call return value: {e}"))?;
                call_count = call_count
                    .checked_add(1)
                    .ok_or_else(|| "property call count overflow".to_owned())?;
                cache_tlv[0..4].copy_from_slice(&call_count.to_le_bytes());
            }
        }
    }
}

fn encode_env_tlv(env: &BTreeMap<String, TypedVal>) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(64);
    let cnt = u32::try_from(env.len()).map_err(|_| "env size overflow".to_owned())?;
    out.extend_from_slice(&cnt.to_le_bytes());
    for (k, v) in env {
        let kl = u32::try_from(k.len()).map_err(|_| "env key overflow".to_owned())?;
        out.extend_from_slice(&kl.to_le_bytes());
        out.extend_from_slice(k.as_bytes());
        encode_typed_val_tlv(v, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn encode_module_meta(module: &Module) -> Vec<u8> {
    let mut out = Vec::with_capacity(128);
    let nf = u32::try_from(module.functions.len()).unwrap_or(0);
    out.extend_from_slice(&nf.to_le_bytes());
    for f in &module.functions {
        let l = u32::try_from(f.name.len()).unwrap_or(0);
        out.extend_from_slice(&l.to_le_bytes());
        out.extend_from_slice(f.name.as_bytes());
    }
    let ne = u32::try_from(module.enums.len()).unwrap_or(0);
    out.extend_from_slice(&ne.to_le_bytes());
    for e in &module.enums {
        let nv = u32::try_from(e.variants.len()).unwrap_or(0);
        out.extend_from_slice(&nv.to_le_bytes());
        for v in &e.variants {
            let l = u32::try_from(v.name.len()).unwrap_or(0);
            out.extend_from_slice(&l.to_le_bytes());
            out.extend_from_slice(v.name.as_bytes());
            let ar = u32::try_from(v.fields.len()).unwrap_or(0);
            out.extend_from_slice(&ar.to_le_bytes());
        }
    }
    out
}

const fn op_code(op: SimulateOp) -> i64 {
    match op {
        SimulateOp::Eq => 0,
        SimulateOp::Ne => 1,
        SimulateOp::Lt => 2,
        SimulateOp::Le => 3,
        SimulateOp::Gt => 4,
        SimulateOp::Ge => 5,
    }
}

const fn op_symbol(op: SimulateOp) -> &'static str {
    match op {
        SimulateOp::Eq => "==",
        SimulateOp::Ne => "!=",
        SimulateOp::Lt => "<",
        SimulateOp::Le => "<=",
        SimulateOp::Gt => ">",
        SimulateOp::Ge => ">=",
    }
}

fn format_witness(
    env: &BTreeMap<String, TypedVal>,
    lhs: Option<&TypedVal>,
    rhs: Option<&TypedVal>,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (k, v) in env {
        map.insert(k.clone(), v.to_string());
    }
    if let Some(l) = lhs {
        map.insert("lhs".to_owned(), l.to_string());
    }
    if let Some(r) = rhs {
        map.insert("rhs".to_owned(), r.to_string());
    }
    map
}
