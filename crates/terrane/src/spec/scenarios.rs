//! Thin Wasmtime host bridge over Terrane's self-hosted scenario, budget-stress, and
//! `## Expect Failure` runners inside `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/scenarios`).

use crate::ir::{Module, Type};
use crate::spec::ast::{Budget, ExpectFailure, Spec};
use crate::spec::policy::{effects_to_mask, pack_cap_flags};
use crate::spec::verify::{VerifyFailure, VerifyReport};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, run_wasm_args};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const SCENARIO_CLI_FUEL: u64 = 10_000_000_000;
const CLI_SCENARIO_CAP_MASK: u16 = 2047;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ScenarioMetrics {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

fn invoke_runner(
    fn_name: &str,
    wasm: Option<&[u8]>,
    req_tlv: &[u8],
    module: Option<&Module>,
    fixture_roots: &[PathBuf],
    stage: &str,
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let mut fs_host_mounts = BTreeMap::new();
    for (idx, root) in fixture_roots.iter().take(64).enumerate() {
        fs_host_mounts.insert(format!("fix{idx}"), root.clone());
    }
    let cfg = RunConfig {
        fuel_limit: SCENARIO_CLI_FUEL,
        allowed_effects_mask: Some(CLI_SCENARIO_CAP_MASK),
        wasm_exec_typed_module: module.map(|m| Arc::new(m.clone())),
        fs_host_mounts,
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        ..RunConfig::default()
    };
    let mut args = Vec::with_capacity(2);
    if let Some(w) = wasm {
        args.push(WasmArg::Bytes(w));
    }
    args.push(WasmArg::Bytes(req_tlv));
    let raw = match run_wasm_args(BOOTSTRAP_CLI_WASM, fn_name, &args, OutputKind::Bytes, &cfg) {
        Ok(r) if r.output_bytes.is_some() => r.output_bytes.unwrap_or_default(),
        Ok(_) => {
            failures.push(VerifyFailure::new(
                stage,
                format!("{fn_name} returned empty"),
            ));
            return ScenarioMetrics::default();
        }
        Err(e) => {
            failures.push(VerifyFailure::new(stage, format!("{fn_name} failed: {e}")));
            return ScenarioMetrics::default();
        }
    };
    decode_env(&raw, fn_name, stage, failures)
}

fn decode_env(
    raw: &[u8],
    fn_name: &str,
    stage: &str,
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let mut r = TlvReader::new(raw, fn_name);
    let Ok(status) = r.read_u8() else {
        failures.push(VerifyFailure::new(
            stage,
            format!("{fn_name}: empty envelope"),
        ));
        return ScenarioMetrics::default();
    };
    if status != 0 {
        let msg = r
            .read_str()
            .unwrap_or_else(|_| "unknown runner error".to_owned());
        failures.push(VerifyFailure::new(stage, format!("{fn_name}: {msg}")));
        return ScenarioMetrics::default();
    }
    let Ok(passed) = r.read_u32() else {
        return ScenarioMetrics::default();
    };
    let peak_fuel = u64::from_ne_bytes(r.read_i64().unwrap_or(0).to_ne_bytes());
    let peak_arena_bytes = u32::try_from(r.read_u32().unwrap_or(0)).unwrap_or(u32::MAX);
    let fcnt = r.read_u32().unwrap_or(0);
    for _ in 0..fcnt {
        let (Ok(st), Ok(msg), Ok(wcnt)) = (r.read_str(), r.read_str(), r.read_u32()) else {
            break;
        };
        let witness = if wcnt == 0 {
            None
        } else {
            let mut map = BTreeMap::new();
            for _ in 0..wcnt {
                if let (Ok(k), Ok(v)) = (r.read_str(), r.read_str()) {
                    map.insert(k, v);
                }
            }
            Some(map)
        };
        failures.push(VerifyFailure {
            stage: st,
            message: msg,
            witness,
        });
    }
    ScenarioMetrics {
        passed,
        peak_fuel,
        peak_arena_bytes,
    }
}

fn push_budget_hdr(w: &mut TlvWriter, exec_fuel: u64, budget: &Budget) {
    w.push_i64(i64::from_ne_bytes(exec_fuel.to_ne_bytes()));
    w.push_i64(
        budget
            .max_fuel
            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
    );
    w.push_i64(budget.max_arena_bytes.map_or(-1, i64::from));
}

fn push_type_tag(w: &mut TlvWriter, ty: &Type) {
    match ty {
        Type::Named(n) => {
            w.push_u8(1);
            w.push_u32_str(n);
        }
        other => {
            w.push_u8(0);
            w.push_u32_str(&other.to_string());
        }
    }
}

fn encode_full_module_meta(module: &Module) -> Vec<u8> {
    let mut mw = TlvWriter::with_capacity(256);
    mw.push_u32(module.functions.len());
    for f in &module.functions {
        mw.push_u32_str(&f.name);
        mw.push_u32(f.params.len());
        for p in &f.params {
            push_type_tag(&mut mw, &p.ty);
        }
        let (rk, rn) = match &f.ret {
            Type::I64 => (0u8, "i64".to_owned()),
            Type::Named(n) => (1u8, n.clone()),
            other => (2u8, other.to_string()),
        };
        mw.push_u8(rk);
        mw.push_u32_str(&rn);
    }
    mw.push_u32(module.enums.len());
    for en in &module.enums {
        mw.push_u32_str(&en.name);
        mw.push_u32(en.variants.len());
        for v in &en.variants {
            mw.push_u32_str(&v.name);
            mw.push_u32(v.fields.len());
            for fty in &v.fields {
                push_type_tag(&mut mw, fty);
            }
        }
    }
    mw.into_vec()
}

/// Runs all hydrated scenarios (plus optional `## Tests` zero-arg `() -> bool` exports) in one
/// self-hosted `cli.wasm::run_all_spec_scenarios` invocation.
pub(crate) fn run_all_scenarios(
    spec: &Spec,
    module: &Module,
    wasm: &[u8],
    property_seed: u64,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    if spec.scenario_count == 0 && spec.auto_test_exports.is_empty() {
        return ScenarioMetrics::default();
    }
    let default_roots = [PathBuf::from(".")];
    let roots = if fixture_roots.is_empty() {
        &default_roots[..]
    } else {
        fixture_roots
    };
    let exec_fuel = spec
        .budget
        .max_fuel
        .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000));
    let mut deps_w = TlvWriter::with_capacity(64);
    deps_w.push_u32(spec.deps.len());
    for dep in &spec.deps {
        deps_w.push_u32_str(&dep.plate);
        deps_w.push_u8(u8::from(dep.allow.is_some()));
        deps_w.push_u16_raw(dep.allow.as_ref().map_or(0, effects_to_mask));
    }
    let mut auto_w = TlvWriter::with_capacity(32);
    auto_w.push_u32(spec.auto_test_exports.len());
    for name in &spec.auto_test_exports {
        auto_w.push_u32_str(name);
    }
    let sc_tlv = if spec.scenarios_tlv.is_empty() {
        [0u8; 4].as_slice()
    } else {
        &spec.scenarios_tlv
    };
    let mut w = TlvWriter::with_capacity(512 + sc_tlv.len());
    push_budget_hdr(&mut w, exec_fuel, &spec.budget);
    w.push_i64(i64::from_ne_bytes(property_seed.to_ne_bytes()));
    w.push_i64(pack_cap_flags(&spec.capabilities));
    w.push_u32_str(&spec.name);
    w.push_u32_bytes(&deps_w.into_vec());
    w.push_u32_bytes(&encode_full_module_meta(module));
    w.push_u32_bytes(&auto_w.into_vec());
    w.push_u32(roots.len().min(64));
    w.push_u32_bytes(sc_tlv);
    invoke_runner(
        "run_all_spec_scenarios",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        roots,
        "scenario",
        failures,
    )
}

/// Runs automatic extremal boundary budget stress probes via `cli.wasm::run_budget_stress`.
pub(crate) fn run_extremal_budget_stress(
    spec: &Spec,
    module: &Module,
    wasm: &[u8],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    if spec.budget.max_fuel.is_none() && spec.budget.max_arena_bytes.is_none() {
        return ScenarioMetrics::default();
    }
    let exec_fuel = spec
        .budget
        .max_fuel
        .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000));
    let mut w = TlvWriter::with_capacity(256);
    push_budget_hdr(&mut w, exec_fuel, &spec.budget);
    let eligible: Vec<_> = spec
        .exports
        .iter()
        .filter(|e| {
            !e.params.is_empty()
                && !e.requires.is_empty()
                && e.params.iter().all(|p| stress_tag(&p.ty) != 0)
        })
        .collect();
    w.push_u32(eligible.len());
    for exp in eligible {
        w.push_u32_str(&exp.name);
        w.push_u32(exp.params.len());
        for p in &exp.params {
            w.push_u16_str(&p.name);
            w.push_u8(stress_tag(&p.ty));
        }
        let req_src = if exp.requires.len() == 1 {
            exp.requires[0].clone()
        } else {
            format!("(and {})", exp.requires.join(" "))
        };
        w.push_u32_str(&req_src);
    }
    invoke_runner(
        "run_budget_stress",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        &[],
        "budget",
        failures,
    )
}

const fn stress_tag(ty: &Type) -> u8 {
    match ty {
        Type::I64 => 1,
        Type::I32 => 2,
        Type::Bool => 3,
        Type::Bytes => 4,
        Type::Buf => 5,
        _ => 0,
    }
}

pub(crate) fn eval_expect_failure(
    exp: &ExpectFailure,
    rep: &VerifyReport,
) -> (bool, Vec<VerifyFailure>) {
    let mut w = TlvWriter::with_capacity(128);
    w.push_u8(u8::from(rep.passed));
    w.push_u32_str(&exp.stage);
    w.push_u8(u8::from(exp.contains.is_some()));
    if let Some(sub) = &exp.contains {
        w.push_u32_str(sub);
    }
    w.push_u32(rep.failures.len());
    for f in &rep.failures {
        w.push_u32_str(&f.stage);
        w.push_u32_str(&f.message);
    }
    let mut fails = Vec::new();
    let m = invoke_runner(
        "eval_expect_failure",
        None,
        &w.into_vec(),
        None,
        &[],
        "test",
        &mut fails,
    );
    (m.passed > 0 && fails.is_empty(), fails)
}
