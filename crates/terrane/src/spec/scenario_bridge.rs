//! Thin Wasmtime host bridge over Terrane's self-hosted scenario runners inside
//! `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/scenarios`), executing target exports via
//! capability-confined `wasm.exec` protocol v2.

use crate::ir::{Module, Type, format_expr, format_sexpr};
use crate::spec::ast::{
    AlgebraicPropertyScenario, Budget, FuzzGen, SimulateOp, SimulateScenario, Spec,
    StateMachineScenario, TopologyDiagram,
};
use crate::spec::markdown_values::resolve_case_value;
use crate::spec::policy::{effects_to_mask, pack_cap_flags};
use crate::spec::scenario_exec::apply_scenario_givens;
use crate::spec::scenarios::ScenarioMetrics;
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, encode_typed_val_tlv, run_wasm_args,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const SCENARIO_CLI_FUEL: u64 = 10_000_000_000;
const CLI_SCENARIO_CAP_MASK: u16 = 2047;

fn invoke_runner(
    fn_name: &str,
    wasm: Option<&[u8]>,
    req_tlv: &[u8],
    module: Option<&Module>,
    stage: &str,
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let cfg = RunConfig {
        fuel_limit: SCENARIO_CLI_FUEL,
        allowed_effects_mask: Some(CLI_SCENARIO_CAP_MASK),
        wasm_exec_typed_module: module.map(|m| Arc::new(m.clone())),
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

fn push_module_meta(w: &mut TlvWriter, module: &Module) {
    let mut mw = TlvWriter::with_capacity(128);
    mw.push_u32(module.functions.len());
    for f in &module.functions {
        mw.push_u32_str(&f.name);
    }
    mw.push_u32(module.enums.len());
    for e in &module.enums {
        mw.push_u32(e.variants.len());
        for v in &e.variants {
            mw.push_u32_str(&v.name);
            mw.push_u32(v.fields.len());
        }
    }
    w.push_u32_bytes(&mw.into_vec());
}

const fn op_code(op: SimulateOp) -> u8 {
    match op {
        SimulateOp::Eq => 0,
        SimulateOp::Ne => 1,
        SimulateOp::Lt => 2,
        SimulateOp::Le => 3,
        SimulateOp::Gt => 4,
        SimulateOp::Ge => 5,
    }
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
            format_expr(&exp.requires[0])
        } else {
            let parts: Vec<String> = exp.requires.iter().map(format_expr).collect();
            format!("(and {})", parts.join(" "))
        };
        w.push_u32_str(&req_src);
    }
    invoke_runner(
        "run_budget_stress",
        Some(wasm),
        &w.into_vec(),
        Some(module),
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

/// Verifies a closed-world Mermaid `flowchart` (`## Topology`) via `cli.wasm::run_mermaid_topology`.
pub(crate) fn verify_topology_diagram(
    topo: &TopologyDiagram,
    spec: &Spec,
    failures: &mut Vec<VerifyFailure>,
) -> usize {
    let mut w = TlvWriter::with_capacity(256);
    w.push_i64(pack_cap_flags(&spec.capabilities));
    w.push_u32_str(&spec.name);
    w.push_u32(spec.deps.len());
    for dep in &spec.deps {
        w.push_u32_str(&dep.plate);
        w.push_u8(u8::from(dep.allow.is_some()));
        w.push_u16_raw(dep.allow.as_ref().map_or(0, effects_to_mask));
    }
    w.push_u32(topo.edges.len());
    for edge in &topo.edges {
        w.push_u32_str(&edge.from);
        w.push_u32_str(&edge.to);
        w.push_u8(u8::from(edge.allow.is_some()));
        w.push_u16_raw(edge.allow.as_ref().map_or(0, effects_to_mask));
    }
    invoke_runner(
        "run_mermaid_topology",
        None,
        &w.into_vec(),
        None,
        "topology",
        failures,
    )
    .passed
}

/// Verifies a Mermaid `stateDiagram-v2` transition grid via `cli.wasm::run_mermaid_fsm`.
pub(crate) fn verify_state_machine(
    fsm: &StateMachineScenario,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let Some(func) = module.functions.iter().find(|f| f.name == fsm.callee) else {
        failures.push(VerifyFailure::new(
            "scenario",
            format!("mermaid FSM '{}': function not found", fsm.callee),
        ));
        return ScenarioMetrics::default();
    };
    let mut pw = TlvWriter::with_capacity(512);
    pw.push_u32_str(&fsm.callee);
    pw.push_u32(func.params.len());
    for p in &func.params {
        push_type_tag(&mut pw, &p.ty);
    }
    let (rk, rn) = match &func.ret {
        Type::I64 => (0u8, "i64".to_owned()),
        Type::Named(n) => (1u8, n.clone()),
        other => (2u8, other.to_string()),
    };
    pw.push_u8(rk);
    pw.push_u32_str(&rn);
    pw.push_u32(module.enums.len());
    for en in &module.enums {
        pw.push_u32_str(&en.name);
        pw.push_u32(en.variants.len());
        for v in &en.variants {
            pw.push_u32_str(&v.name);
            pw.push_u32(v.fields.len());
            for fty in &v.fields {
                push_type_tag(&mut pw, fty);
            }
        }
    }
    push_str_list(&mut pw, &fsm.initial_states);
    push_str_list(&mut pw, &fsm.terminal_states);
    pw.push_u32(fsm.transitions.len());
    for tr in &fsm.transitions {
        pw.push_u32_str(&tr.from);
        pw.push_u32_str(&tr.event);
        pw.push_u32_str(&tr.to);
    }
    push_opt_str(&mut pw, fsm.accepted_variant.as_deref());
    push_opt_str(&mut pw, fsm.rejected_variant.as_deref());

    let mut w = TlvWriter::with_capacity(512);
    push_budget_hdr(&mut w, run_cfg.fuel_limit, budget);
    w.push_u32_str(&fsm.callee);
    push_opt_str(&mut w, fsm.terminal_check.as_deref());
    push_str_list(&mut w, &fsm.terminal_states);
    w.push_u32_bytes(&pw.into_vec());
    invoke_runner(
        "run_mermaid_fsm",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        "scenario",
        failures,
    )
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

fn push_str_list(w: &mut TlvWriter, list: &[String]) {
    w.push_u32(list.len());
    for s in list {
        w.push_u32_str(s);
    }
}

fn push_opt_str(w: &mut TlvWriter, opt: Option<&str>) {
    w.push_u8(u8::from(opt.is_some()));
    w.push_u32_str(opt.unwrap_or(""));
}

/// Runs an algebraic/round-trip property via `cli.wasm::run_algebraic_property`.
pub(crate) fn run_algebraic_property(
    prop: &AlgebraicPropertyScenario,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    property_seed: u64,
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let mut vw = TlvWriter::with_capacity(4 + prop.vars.len() * 25);
    vw.push_u32(prop.vars.len());
    for v in &prop.vars {
        match v.generator {
            FuzzGen::IntRange { lo, hi } => {
                vw.push_u8(1);
                vw.push_i64(lo);
                vw.push_i64(hi);
            }
            FuzzGen::Bytes { min_len, max_len } => {
                vw.push_u8(2);
                vw.push_u32(min_len);
                vw.push_u32(max_len);
            }
            FuzzGen::Ascii { min_len, max_len } => {
                vw.push_u8(3);
                vw.push_u32(min_len);
                vw.push_u32(max_len);
            }
            FuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            } => {
                vw.push_u8(4);
                vw.push_u32(min_len);
                vw.push_u32(max_len);
                vw.push_i64(elem_lo);
                vw.push_i64(elem_hi);
            }
        }
    }
    let mut w = TlvWriter::with_capacity(256);
    push_budget_hdr(&mut w, run_cfg.fuel_limit, budget);
    w.push_u32(prop.seeds as usize);
    let seed = property_seed ^ 0xA16E_B4A1_C000_0001;
    w.push_i64(i64::from_ne_bytes(seed.to_ne_bytes()));
    w.push_u8(op_code(prop.op));
    w.push_u32(prop.vars.len());
    for v in &prop.vars {
        w.push_u32_str(&v.name);
    }
    w.push_u32_bytes(&vw.into_vec());
    w.push_u32_str(&format_sexpr(&prop.lhs));
    w.push_u32_str(&format_sexpr(&prop.rhs));
    push_module_meta(&mut w, module);
    invoke_runner(
        "run_algebraic_property",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        "property",
        failures,
    )
}

/// Runs a multi-seed deterministic chaos simulation via `cli.wasm::run_simulate_scenario`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_simulate_scenario(
    sim: &SimulateScenario,
    module: &Module,
    wasm: &[u8],
    base_cfg: &RunConfig,
    budget: &Budget,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let mut args_raw = Vec::new();
    args_raw.extend_from_slice(&(u32::try_from(sim.args.len()).unwrap_or(0)).to_le_bytes());
    for a in &sim.args {
        let Ok(v) = resolve_case_value(a, fixture_roots) else {
            failures.push(VerifyFailure::new(
                "simulate",
                format!("{} fixture load failed", sim.callee),
            ));
            return ScenarioMetrics::default();
        };
        if encode_typed_val_tlv(&v, &mut args_raw).is_err() {
            return ScenarioMetrics::default();
        }
    }
    let mut exp_raw = Vec::new();
    let Ok(ev) = resolve_case_value(&sim.expected, fixture_roots) else {
        failures.push(VerifyFailure::new(
            "simulate",
            format!("{} expected fixture load failed", sim.callee),
        ));
        return ScenarioMetrics::default();
    };
    if encode_typed_val_tlv(&ev, &mut exp_raw).is_err() {
        return ScenarioMetrics::default();
    }
    let mut vh = base_cfg.clone();
    apply_scenario_givens(&sim.givens, &mut vh);
    let mut hw = TlvWriter::with_capacity(64);
    hw.push_u32(vh.http_routes.len());
    for (k, r) in &vh.http_routes {
        hw.push_u32_str(k);
        hw.push_u16_raw(r.status);
        hw.push_u32_bytes(&r.body);
    }
    let mut w = TlvWriter::with_capacity(256);
    push_budget_hdr(&mut w, base_cfg.fuel_limit, budget);
    w.push_u32_str(&sim.callee);
    w.push_u32(sim.seeds as usize);
    w.push_i64(i64::from_ne_bytes(sim.seed_start.to_ne_bytes()));
    w.push_u8(op_code(sim.op));
    w.push_u8(if vh.clock_step == 0 { 2 } else { 0 });
    w.push_i64(vh.start_clock);
    w.push_u32_bytes(&encode_kv_map(&vh.db_entries));
    w.push_u32_bytes(&encode_kv_map(&vh.fs_files));
    w.push_u32_bytes(&hw.into_vec());
    w.push_u32_bytes(&args_raw);
    w.push_u32_bytes(&exp_raw);
    push_module_meta(&mut w, module);
    invoke_runner(
        "run_simulate_scenario",
        Some(wasm),
        &w.into_vec(),
        Some(module),
        "simulate",
        failures,
    )
}

fn encode_kv_map(map: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(64);
    w.push_u32(map.len());
    for (k, v) in map {
        w.push_u32_str(k);
        w.push_u32_bytes(v);
    }
    w.into_vec()
}
