//! Exhaustive closed-world Mermaid `stateDiagram-v2` verifier over `|State| x |Event|`.

use crate::ast::{Budget, StateMachineScenario};
use crate::scenarios::check_budget_limits;
use crate::verify::VerifyFailure;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{EnumDef, Module, Type};
use terrane_wasm::{RunConfig, TypedVal, run_wasm_typed};

#[derive(Debug, Clone)]
enum FsmRetMode {
    TaggedResult {
        accepted: String,
        rejected: Option<String>,
    },
    DirectState,
    IntCode,
}

pub(crate) struct FsmRunStats {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

pub(crate) fn verify_state_machine(
    fsm: &StateMachineScenario,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    failures: &mut Vec<VerifyFailure>,
) -> FsmRunStats {
    let mut stats = FsmRunStats {
        passed: 0,
        peak_fuel: 0,
        peak_arena_bytes: 0,
    };
    let Some(func) = module.functions.iter().find(|f| f.name == fsm.callee) else {
        push_err(
            failures,
            format!("mermaid FSM '{}': function not found", fsm.callee),
        );
        return stats;
    };
    let Some((state_enum, event_enum)) = resolve_fsm_enums(fsm, func, module, failures) else {
        return stats;
    };
    if !validate_diagram_names(fsm, state_enum, event_enum, failures) {
        return stats;
    }
    let Some(ret_mode) = resolve_ret_mode(fsm, &func.ret, &state_enum.name, module, failures)
    else {
        return stats;
    };

    let state_tags: BTreeMap<&str, i64> = state_enum
        .variants
        .iter()
        .enumerate()
        .filter_map(|(i, v)| i64::try_from(i).ok().map(|t| (v.name.as_str(), t)))
        .collect();
    let edges: BTreeMap<(&str, &str), &str> = fsm
        .transitions
        .iter()
        .map(|tr| ((tr.from.as_str(), tr.event.as_str()), tr.to.as_str()))
        .collect();

    for st in &state_enum.variants {
        for ev in &event_enum.variants {
            let args = vec![unit_enum(&st.name), unit_enum(&ev.name)];
            let label = format!("{}({}, {})", fsm.callee, st.name, ev.name);
            let res = match run_wasm_typed(wasm, module, &fsm.callee, &args, run_cfg) {
                Ok(r) => r,
                Err(e) => {
                    push_err(failures, format!("mermaid FSM {label} trapped/failed: {e}"));
                    continue;
                }
            };
            stats.peak_fuel = stats.peak_fuel.max(res.fuel_consumed);
            stats.peak_arena_bytes = stats.peak_arena_bytes.max(res.arena_bytes_used);

            let expected_to = edges.get(&(st.name.as_str(), ev.name.as_str())).copied();
            let mut ok = check_transition_outcome(
                &fsm.callee,
                &st.name,
                &ev.name,
                expected_to,
                &res.return_val,
                &ret_mode,
                &state_tags,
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

    if let Some(term_fn) = &fsm.terminal_check {
        verify_terminal_predicate(
            fsm, term_fn, state_enum, module, wasm, run_cfg, budget, &mut stats, failures,
        );
    }
    stats
}

fn unit_enum(name: &str) -> TypedVal {
    TypedVal::Enum {
        variant: name.to_owned(),
        fields: Vec::new(),
    }
}

fn resolve_fsm_enums<'a>(
    fsm: &StateMachineScenario,
    func: &terrane_ir::Function,
    module: &'a Module,
    failures: &mut Vec<VerifyFailure>,
) -> Option<(&'a EnumDef, &'a EnumDef)> {
    if func.params.len() != 2 {
        push_err(
            failures,
            format!(
                "mermaid FSM '{}': expected 2 params (state, event), found {}",
                fsm.callee,
                func.params.len()
            ),
        );
        return None;
    }
    let state_enum = lookup_unit_enum(&func.params[0].ty, module, &fsm.callee, "state", failures)?;
    let event_enum = lookup_unit_enum(&func.params[1].ty, module, &fsm.callee, "event", failures)?;
    Some((state_enum, event_enum))
}

fn lookup_unit_enum<'a>(
    ty: &Type,
    module: &'a Module,
    callee: &str,
    role: &str,
    failures: &mut Vec<VerifyFailure>,
) -> Option<&'a EnumDef> {
    let Type::Named(name) = ty else {
        push_err(
            failures,
            format!("mermaid FSM '{callee}': {role} parameter must be a unit enum, got {ty}"),
        );
        return None;
    };
    let Some(en) = module.enums.iter().find(|e| e.name == *name) else {
        push_err(
            failures,
            format!("mermaid FSM '{callee}': {role} type '{name}' is not an enum"),
        );
        return None;
    };
    if en.variants.iter().any(|v| !v.fields.is_empty()) {
        push_err(
            failures,
            format!("mermaid FSM '{callee}': {role} enum '{name}' must be a unit-only enum"),
        );
        return None;
    }
    Some(en)
}

fn validate_diagram_names(
    fsm: &StateMachineScenario,
    state_enum: &EnumDef,
    event_enum: &EnumDef,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let states: BTreeSet<&str> = state_enum
        .variants
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    let events: BTreeSet<&str> = event_enum
        .variants
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    let mut ok = true;
    let mut check = |kind: &str, name: &str, valid: &BTreeSet<&str>, ename: &str| {
        if !valid.contains(name) {
            push_err(
                failures,
                format!(
                    "mermaid FSM '{}': {kind} '{name}' is not a variant of enum '{ename}'",
                    fsm.callee
                ),
            );
            ok = false;
        }
    };
    for s in &fsm.initial_states {
        check("initial state", s, &states, &state_enum.name);
    }
    for s in &fsm.terminal_states {
        check("terminal state", s, &states, &state_enum.name);
    }
    for tr in &fsm.transitions {
        check("source state", &tr.from, &states, &state_enum.name);
        check("target state", &tr.to, &states, &state_enum.name);
        check("event", &tr.event, &events, &event_enum.name);
    }
    ok
}

fn resolve_ret_mode(
    fsm: &StateMachineScenario,
    ret_ty: &Type,
    state_enum_name: &str,
    module: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> Option<FsmRetMode> {
    match ret_ty {
        Type::I64 => Some(FsmRetMode::IntCode),
        Type::Named(rname) if rname == state_enum_name => Some(FsmRetMode::DirectState),
        Type::Named(rname) => {
            resolve_tagged_result_mode(fsm, rname, state_enum_name, module, failures)
        }
        other => {
            push_err(
                failures,
                format!(
                    "mermaid FSM '{}': unsupported return type '{other}'",
                    fsm.callee
                ),
            );
            None
        }
    }
}

fn resolve_tagged_result_mode(
    fsm: &StateMachineScenario,
    rname: &str,
    state_enum_name: &str,
    module: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> Option<FsmRetMode> {
    let Some(ret_enum) = module.enums.iter().find(|e| e.name == rname) else {
        push_err(
            failures,
            format!(
                "mermaid FSM '{}': return type '{rname}' is not an enum or int",
                fsm.callee
            ),
        );
        return None;
    };
    let expected_payload = [Type::Named(state_enum_name.to_owned())];
    let accepted = if let Some(explicit) = &fsm.accepted_variant {
        let Some((_, v)) = ret_enum.variant_index(explicit) else {
            push_err(
                failures,
                format!(
                    "mermaid FSM '{}': accepted variant '{explicit}' not in '{rname}'",
                    fsm.callee
                ),
            );
            return None;
        };
        if v.fields.as_slice() != expected_payload {
            push_err(
                failures,
                format!(
                    "mermaid FSM '{}': accepted variant '{explicit}' must carry a single '{state_enum_name}' payload",
                    fsm.callee
                ),
            );
            return None;
        }
        explicit.clone()
    } else {
        let matches: Vec<&str> = ret_enum
            .variants
            .iter()
            .filter(|v| v.fields.as_slice() == expected_payload)
            .map(|v| v.name.as_str())
            .collect();
        if matches.len() != 1 {
            push_err(
                failures,
                format!(
                    "mermaid FSM '{}': cannot auto-detect accepted variant in '{rname}'; specify '- Accepted: <Variant>'",
                    fsm.callee
                ),
            );
            return None;
        }
        matches[0].to_owned()
    };
    if let Some(rej) = &fsm.rejected_variant
        && ret_enum.variant_index(rej).is_none()
    {
        push_err(
            failures,
            format!(
                "mermaid FSM '{}': rejected variant '{rej}' not in '{rname}'",
                fsm.callee
            ),
        );
        return None;
    }
    Some(FsmRetMode::TaggedResult {
        accepted,
        rejected: fsm.rejected_variant.clone(),
    })
}

#[allow(clippy::too_many_arguments)]
fn check_transition_outcome(
    callee: &str,
    from: &str,
    event: &str,
    expected_to: Option<&str>,
    actual: &TypedVal,
    mode: &FsmRetMode,
    state_tags: &BTreeMap<&str, i64>,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match (expected_to, mode) {
        (Some(to), FsmRetMode::TaggedResult { accepted, .. }) => {
            let expected = TypedVal::Enum {
                variant: accepted.clone(),
                fields: vec![unit_enum(to)],
            };
            expect_eq_or_fail(
                actual,
                &expected,
                format!(
                    "mermaid FSM '{callee}': transition {from} --({event})--> {to} returned {actual}, expected {expected}"
                ),
                failures,
            )
        }
        (None, FsmRetMode::TaggedResult { accepted, rejected }) => {
            let ok = matches!(
                actual,
                TypedVal::Enum { variant, .. }
                    if variant != accepted
                        && rejected.as_deref().is_none_or(|r| r == variant.as_str())
            );
            if !ok {
                push_err(
                    failures,
                    format!(
                        "mermaid FSM '{callee}': forbidden transition ({from}, {event}) was not rejected (returned {actual})"
                    ),
                );
            }
            ok
        }
        (Some(to), FsmRetMode::DirectState) => expect_eq_or_fail(
            actual,
            &unit_enum(to),
            format!(
                "mermaid FSM '{callee}': transition {from} --({event})--> {to} returned {actual}, expected {to}"
            ),
            failures,
        ),
        (None, FsmRetMode::DirectState) => expect_eq_or_fail(
            actual,
            &unit_enum(from),
            format!(
                "mermaid FSM '{callee}': undrawn transition ({from}, {event}) moved to {actual} instead of staying in {from}"
            ),
            failures,
        ),
        (Some(to), FsmRetMode::IntCode) => {
            let tag = state_tags.get(to).copied().unwrap_or(-1);
            expect_eq_or_fail(
                actual,
                &TypedVal::I64(tag),
                format!(
                    "mermaid FSM '{callee}': transition {from} --({event})--> {to} returned {actual}, expected state tag {tag}"
                ),
                failures,
            )
        }
        (None, FsmRetMode::IntCode) => {
            let ok = matches!(actual, TypedVal::I64(code) if *code < 0);
            if !ok {
                push_err(
                    failures,
                    format!(
                        "mermaid FSM '{callee}': forbidden transition ({from}, {event}) returned {actual}, expected negative code"
                    ),
                );
            }
            ok
        }
    }
}

fn expect_eq_or_fail(
    actual: &TypedVal,
    expected: &TypedVal,
    msg: String,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    if actual == expected {
        true
    } else {
        push_err(failures, msg);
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
    stats: &mut FsmRunStats,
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
                    format!("mermaid FSM terminal check {label} failed: {e}"),
                );
                continue;
            }
        };
        stats.peak_fuel = stats.peak_fuel.max(res.fuel_consumed);
        stats.peak_arena_bytes = stats.peak_arena_bytes.max(res.arena_bytes_used);
        let expected = term_set.contains(st.name.as_str());
        let mut ok = expect_eq_or_fail(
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

fn push_err(failures: &mut Vec<VerifyFailure>, message: String) {
    failures.push(VerifyFailure {
        stage: "scenario".to_owned(),
        message,
        witness: None,
    });
}
