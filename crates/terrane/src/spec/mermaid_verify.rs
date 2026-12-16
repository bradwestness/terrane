//! Executable Mermaid `stateDiagram-v2`, `sequenceDiagram`, and `flowchart` verifiers.
//!
//! FSM enum/signature validation & transition-grid planning (`plan_fsm_verification`) and
//! closed-world topology & cycle verification (`verify_topology_edges`) run in Terrane's
//! self-hosted `plate_linker.wasm`; this module is a thin Wasmtime execution harness.

use crate::ir::{EnumDef, Function, Module, Type};
use crate::spec::ast::{Budget, SequenceScenario, Spec, StateMachineScenario, TopologyDiagram};
use crate::spec::markdown_cases::{resolve_case_stdout, resolve_case_value};
use crate::spec::policy::{effects_to_mask, pack_cap_flags};
use crate::spec::scenarios::{check_budget_limits, typed_vals_match};
use crate::spec::verify::VerifyFailure;
use crate::wasm::{
    RunConfig, SelfHostFsmRetMode, TypedVal, plan_fsm_verification_self_hosted, run_wasm_typed,
    verify_topology_edges_self_hosted,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct MermaidRunStats {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

impl MermaidRunStats {
    fn record(&mut self, fuel: u64, arena: u32) {
        self.peak_fuel = self.peak_fuel.max(fuel);
        self.peak_arena_bytes = self.peak_arena_bytes.max(arena);
    }
}

fn push_opt_effects(out: &mut Vec<u8>, opt: Option<&BTreeSet<crate::ir::Effect>>) {
    out.push(u8::from(opt.is_some()));
    out.extend_from_slice(&opt.map_or(0, effects_to_mask).to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, v: usize) {
    out.extend_from_slice(&u32::try_from(v).unwrap_or(0).to_le_bytes());
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    push_u32(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

fn push_str_list(out: &mut Vec<u8>, list: &[String]) {
    push_u32(out, list.len());
    for s in list {
        push_len_str(out, s);
    }
}

fn push_opt_str(out: &mut Vec<u8>, opt: Option<&str>) {
    out.push(u8::from(opt.is_some()));
    push_len_str(out, opt.unwrap_or(""));
}

fn push_err(failures: &mut Vec<VerifyFailure>, stage: &str, message: String) {
    failures.push(VerifyFailure {
        stage: stage.to_owned(),
        message,
        witness: None,
    });
}

fn unit_enum(name: &str) -> TypedVal {
    TypedVal::Enum {
        variant: name.to_owned(),
        fields: Vec::new(),
    }
}

fn push_type_tag(out: &mut Vec<u8>, ty: &Type) {
    match ty {
        Type::Named(n) => {
            out.push(1);
            push_len_str(out, n);
        }
        other => {
            out.push(0);
            push_len_str(out, &other.to_string());
        }
    }
}

fn encode_fsm_plan_input(fsm: &StateMachineScenario, func: &Function, module: &Module) -> Vec<u8> {
    let mut buf = Vec::with_capacity(512);
    push_len_str(&mut buf, &fsm.callee);
    push_u32(&mut buf, func.params.len());
    for p in &func.params {
        push_type_tag(&mut buf, &p.ty);
    }
    let (ret_kind, ret_name) = match &func.ret {
        Type::I64 => (0u8, "i64".to_owned()),
        Type::Named(n) => (1u8, n.clone()),
        other => (2u8, other.to_string()),
    };
    buf.push(ret_kind);
    push_len_str(&mut buf, &ret_name);
    push_u32(&mut buf, module.enums.len());
    for en in &module.enums {
        push_len_str(&mut buf, &en.name);
        push_u32(&mut buf, en.variants.len());
        for v in &en.variants {
            push_len_str(&mut buf, &v.name);
            push_u32(&mut buf, v.fields.len());
            for fty in &v.fields {
                push_type_tag(&mut buf, fty);
            }
        }
    }
    push_str_list(&mut buf, &fsm.initial_states);
    push_str_list(&mut buf, &fsm.terminal_states);
    push_u32(&mut buf, fsm.transitions.len());
    for tr in &fsm.transitions {
        push_len_str(&mut buf, &tr.from);
        push_len_str(&mut buf, &tr.event);
        push_len_str(&mut buf, &tr.to);
    }
    push_opt_str(&mut buf, fsm.accepted_variant.as_deref());
    push_opt_str(&mut buf, fsm.rejected_variant.as_deref());
    buf
}

pub(crate) fn verify_state_machine(
    fsm: &StateMachineScenario,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    failures: &mut Vec<VerifyFailure>,
) -> MermaidRunStats {
    let mut stats = MermaidRunStats::default();
    let Some(func) = module.functions.iter().find(|f| f.name == fsm.callee) else {
        push_err(
            failures,
            "scenario",
            format!("mermaid FSM '{}': function not found", fsm.callee),
        );
        return stats;
    };
    let input = encode_fsm_plan_input(fsm, func, module);
    let plan = match plan_fsm_verification_self_hosted(&input) {
        Ok(Ok(p)) => p,
        Ok(Err(errs)) => {
            for msg in errs {
                push_err(failures, "scenario", msg);
            }
            return stats;
        }
        Err(e) => {
            push_err(
                failures,
                "scenario",
                format!("self-hosted plate_linker.wasm FSM planner failed: {e}"),
            );
            return stats;
        }
    };
    let state_enum = &module.enums[plan.state_enum_idx];
    let event_enum = &module.enums[plan.event_enum_idx];
    let ev_cnt = event_enum.variants.len();

    for (si, st) in state_enum.variants.iter().enumerate() {
        for (ei, ev) in event_enum.variants.iter().enumerate() {
            let args = vec![unit_enum(&st.name), unit_enum(&ev.name)];
            let label = format!("{}({}, {})", fsm.callee, st.name, ev.name);
            let res = match run_wasm_typed(wasm, module, &fsm.callee, &args, run_cfg) {
                Ok(r) => r,
                Err(e) => {
                    push_err(
                        failures,
                        "scenario",
                        format!("mermaid FSM {label} trapped/failed: {e}"),
                    );
                    continue;
                }
            };
            stats.record(res.fuel_consumed, res.arena_bytes_used);
            let expected_to = plan.expected_to.get(si * ev_cnt + ei).copied().flatten();
            let mut ok = match check_transition_outcome(
                &fsm.callee,
                &st.name,
                &ev.name,
                expected_to,
                state_enum,
                &res.return_val,
                &plan.ret_mode,
            ) {
                Ok(()) => true,
                Err(msg) => {
                    push_err(failures, "scenario", msg);
                    false
                }
            };
            ok &= check_budget_limits(
                &label,
                res.fuel_consumed,
                res.arena_bytes_used,
                budget,
                failures,
            );
            if ok {
                stats.passed += 1;
            }
        }
    }

    if let Some(term_fn) = &fsm.terminal_check {
        verify_terminal_predicate(
            fsm, term_fn, state_enum, module, wasm, run_cfg, budget, &mut stats, failures,
        );
    }
    stats
}

fn check_transition_outcome(
    callee: &str,
    from: &str,
    event: &str,
    expected_to_idx: Option<usize>,
    state_enum: &EnumDef,
    actual: &TypedVal,
    mode: &SelfHostFsmRetMode,
) -> Result<(), String> {
    let to_name = expected_to_idx.map(|i| state_enum.variants[i].name.as_str());
    match (to_name, mode) {
        (Some(to), SelfHostFsmRetMode::TaggedResult { accepted, .. }) => {
            let exp = TypedVal::Enum {
                variant: accepted.clone(),
                fields: vec![unit_enum(to)],
            };
            (actual == &exp).then_some(()).ok_or_else(|| {
                format!("mermaid FSM '{callee}': transition {from} --({event})--> {to} returned {actual}, expected {exp}")
            })
        }
        (None, SelfHostFsmRetMode::TaggedResult { accepted, rejected }) => {
            let ok = matches!(
                actual,
                TypedVal::Enum { variant, .. }
                    if variant != accepted && rejected.as_deref().is_none_or(|r| r == variant.as_str())
            );
            ok.then_some(()).ok_or_else(|| {
                format!("mermaid FSM '{callee}': forbidden transition ({from}, {event}) was not rejected (returned {actual})")
            })
        }
        (Some(to), SelfHostFsmRetMode::DirectState) => (actual == &unit_enum(to))
            .then_some(())
            .ok_or_else(|| {
                format!("mermaid FSM '{callee}': transition {from} --({event})--> {to} returned {actual}, expected {to}")
            }),
        (None, SelfHostFsmRetMode::DirectState) => (actual == &unit_enum(from))
            .then_some(())
            .ok_or_else(|| {
                format!("mermaid FSM '{callee}': undrawn transition ({from}, {event}) moved to {actual} instead of staying in {from}")
            }),
        (Some(to), SelfHostFsmRetMode::IntCode) => {
            let tag = expected_to_idx.and_then(|i| i64::try_from(i).ok()).unwrap_or(-1);
            (actual == &TypedVal::I64(tag)).then_some(()).ok_or_else(|| {
                format!("mermaid FSM '{callee}': transition {from} --({event})--> {to} returned {actual}, expected state tag {tag}")
            })
        }
        (None, SelfHostFsmRetMode::IntCode) => matches!(actual, TypedVal::I64(c) if *c < 0)
            .then_some(())
            .ok_or_else(|| {
                format!("mermaid FSM '{callee}': forbidden transition ({from}, {event}) returned {actual}, expected negative code")
            }),
    }
}

fn expect_eq(
    actual: &TypedVal,
    expected: &TypedVal,
    msg: String,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    if actual == expected {
        true
    } else {
        push_err(failures, "scenario", msg);
        false
    }
}

#[allow(clippy::too_many_arguments)]
fn verify_terminal_predicate(
    fsm: &StateMachineScenario,
    term_fn: &str,
    state_enum: &EnumDef,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    stats: &mut MermaidRunStats,
    failures: &mut Vec<VerifyFailure>,
) {
    let term_set: BTreeSet<&str> = fsm.terminal_states.iter().map(String::as_str).collect();
    for st in &state_enum.variants {
        let args = vec![unit_enum(&st.name)];
        let label = format!("{term_fn}({})", st.name);
        let res = match run_wasm_typed(wasm, module, term_fn, &args, run_cfg) {
            Ok(r) => r,
            Err(e) => {
                push_err(
                    failures,
                    "scenario",
                    format!("mermaid FSM terminal check {label} failed: {e}"),
                );
                continue;
            }
        };
        stats.peak_fuel = stats.peak_fuel.max(res.fuel_consumed);
        stats.peak_arena_bytes = stats.peak_arena_bytes.max(res.arena_bytes_used);
        let expected = term_set.contains(st.name.as_str());
        let mut ok = expect_eq(
            &res.return_val,
            &TypedVal::Bool(expected),
            format!(
                "mermaid FSM terminal check {label} returned {}, expected {expected}",
                res.return_val
            ),
            failures,
        );
        ok &= check_budget_limits(
            &label,
            res.fuel_consumed,
            res.arena_bytes_used,
            budget,
            failures,
        );
        if ok {
            stats.passed += 1;
        }
    }
}

/// Executes every call/response step of an executable Mermaid `sequenceDiagram` in order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn verify_sequence_scenario(
    seq: &SequenceScenario,
    module: &Module,
    wasm: &[u8],
    base_cfg: &RunConfig,
    budget: &Budget,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> MermaidRunStats {
    let mut stats = MermaidRunStats::default();
    let mut cfg = base_cfg.clone();
    if let Some(seed) = seq.seed {
        cfg.seed = seed;
    }
    let seq_name = seq.label.as_deref().unwrap_or("unnamed");
    for (idx, step) in seq.steps.iter().enumerate() {
        let label = format!("sequence '{seq_name}' step {} ({})", idx + 1, step.callee);
        let Some((resolved_args, expected_ret, expected_out)) =
            resolve_step(step, &label, fixture_roots, failures)
        else {
            continue;
        };
        let res = match run_wasm_typed(wasm, module, &step.callee, &resolved_args, &cfg) {
            Ok(r) => r,
            Err(e) => {
                push_err(failures, "scenario", format!("{label} trapped/failed: {e}"));
                continue;
            }
        };
        stats.record(res.fuel_consumed, res.arena_bytes_used);
        let mut ok = true;
        if let Some(exp_ret) = &expected_ret {
            let ret_ty = module
                .functions
                .iter()
                .find(|f| f.name == step.callee)
                .map_or(&Type::I64, |f| &f.ret);
            if !typed_vals_match(&res.return_val, exp_ret, ret_ty, module) {
                let msg = format!("{label} returned {}, expected {exp_ret}", res.return_val);
                push_err(failures, "scenario", msg);
                ok = false;
            }
        }
        if let Some(exp_stdout) = &expected_out
            && res.stdout != *exp_stdout
        {
            let msg = format!(
                "{label} stdout was {:?}, expected {exp_stdout:?}",
                res.stdout
            );
            push_err(failures, "scenario", msg);
            ok = false;
        }
        ok &= check_budget_limits(
            &label,
            res.fuel_consumed,
            res.arena_bytes_used,
            budget,
            failures,
        );
        if ok {
            stats.passed += 1;
        }
    }
    stats
}

fn resolve_step(
    step: &crate::spec::ast::SequenceStep,
    label: &str,
    roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> Option<(Vec<TypedVal>, Option<TypedVal>, Option<String>)> {
    let args = step
        .args
        .iter()
        .map(|a| resolve_case_value(a, roots))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|m| push_err(failures, "scenario", format!("{label} fixture failed: {m}")))
        .ok()?;
    let ret = step
        .expected_return
        .as_ref()
        .map(|cv| resolve_case_value(cv, roots))
        .transpose()
        .map_err(|m| {
            push_err(
                failures,
                "scenario",
                format!("{label} expected failed: {m}"),
            );
        })
        .ok()?;
    let out = step
        .expected_stdout
        .as_ref()
        .map(|cv| resolve_case_stdout(cv, roots))
        .transpose()
        .map_err(|m| push_err(failures, "scenario", format!("{label} stdout failed: {m}")))
        .ok()?;
    Some((args, ret, out))
}

/// Verifies a closed-world Mermaid `flowchart` (`## Topology`) via `plate_linker.wasm::verify_topology_edges`.
pub(crate) fn verify_topology_diagram(
    topo: &TopologyDiagram,
    spec: &Spec,
    failures: &mut Vec<VerifyFailure>,
) -> usize {
    let mut input = Vec::with_capacity(256);
    input.extend_from_slice(&pack_cap_flags(&spec.capabilities).to_le_bytes());
    push_len_str(&mut input, &spec.name);
    push_u32(&mut input, spec.deps.len());
    for dep in &spec.deps {
        push_len_str(&mut input, &dep.plate);
        push_opt_effects(&mut input, dep.allow.as_ref());
    }
    push_u32(&mut input, topo.edges.len());
    for edge in &topo.edges {
        push_len_str(&mut input, &edge.from);
        push_len_str(&mut input, &edge.to);
        push_opt_effects(&mut input, edge.allow.as_ref());
    }
    match verify_topology_edges_self_hosted(&input) {
        Ok(errs) if errs.is_empty() => 1,
        Ok(errs) => {
            for msg in errs {
                push_err(failures, "topology", msg);
            }
            0
        }
        Err(e) => {
            push_err(
                failures,
                "topology",
                format!("plate_linker topology failed: {e}"),
            );
            0
        }
    }
}
