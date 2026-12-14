//! Verifiers for executable Mermaid `sequenceDiagram` traces and `flowchart` Plate topologies.

use crate::ast::{Budget, SequenceScenario, Spec, TopologyDiagram};
use crate::markdown_cases::{resolve_case_stdout, resolve_case_value};
use crate::scenarios::{check_budget_limits, typed_vals_match};
use crate::verify::VerifyFailure;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use terrane_ir::{Module, Type};
use terrane_wasm::{RunConfig, run_wasm_typed};

pub(crate) struct ExtraMermaidStats {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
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
) -> ExtraMermaidStats {
    let mut stats = ExtraMermaidStats {
        passed: 0,
        peak_fuel: 0,
        peak_arena_bytes: 0,
    };
    let mut cfg = base_cfg.clone();
    if let Some(seed) = seq.seed {
        cfg.seed = seed;
    }
    let seq_name = seq.label.as_deref().unwrap_or("unnamed");

    for (idx, step) in seq.steps.iter().enumerate() {
        let label = format!("sequence '{seq_name}' step {} ({})", idx + 1, step.callee);
        let Some((resolved_args, expected_ret, expected_out)) =
            resolve_sequence_step(step, &label, fixture_roots, failures)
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
        stats.peak_fuel = stats.peak_fuel.max(res.fuel_consumed);
        stats.peak_arena_bytes = stats.peak_arena_bytes.max(res.arena_bytes_used);

        let mut ok = true;
        if let Some(exp_ret) = &expected_ret {
            let ret_ty = module
                .functions
                .iter()
                .find(|f| f.name == step.callee)
                .map_or(&Type::I64, |f| &f.ret);
            if !typed_vals_match(&res.return_val, exp_ret, ret_ty, module) {
                push_err(
                    failures,
                    "scenario",
                    format!("{label} returned {}, expected {exp_ret}", res.return_val),
                );
                ok = false;
            }
        }
        if let Some(exp_stdout) = &expected_out
            && res.stdout != *exp_stdout
        {
            push_err(
                failures,
                "scenario",
                format!(
                    "{label} stdout was {:?}, expected {:?}",
                    res.stdout, exp_stdout
                ),
            );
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

fn resolve_sequence_step(
    step: &crate::ast::SequenceStep,
    label: &str,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> Option<(
    Vec<terrane_wasm::TypedVal>,
    Option<terrane_wasm::TypedVal>,
    Option<String>,
)> {
    let mut resolved_args = Vec::with_capacity(step.args.len());
    for arg in &step.args {
        match resolve_case_value(arg, fixture_roots) {
            Ok(v) => resolved_args.push(v),
            Err(msg) => {
                push_err(
                    failures,
                    "scenario",
                    format!("{label} fixture load failed: {msg}"),
                );
                return None;
            }
        }
    }
    let expected_ret = match &step.expected_return {
        Some(cv) => match resolve_case_value(cv, fixture_roots) {
            Ok(v) => Some(v),
            Err(msg) => {
                push_err(
                    failures,
                    "scenario",
                    format!("{label} expected fixture failed: {msg}"),
                );
                return None;
            }
        },
        None => None,
    };
    let expected_out = match &step.expected_stdout {
        Some(cv) => match resolve_case_stdout(cv, fixture_roots) {
            Ok(s) => Some(s),
            Err(msg) => {
                push_err(
                    failures,
                    "scenario",
                    format!("{label} stdout fixture failed: {msg}"),
                );
                return None;
            }
        },
        None => None,
    };
    Some((resolved_args, expected_ret, expected_out))
}

/// Verifies a closed-world Mermaid `flowchart` (`## Topology`) against `spec.deps` and `spec.capabilities`.
pub(crate) fn verify_topology_diagram(
    topo: &TopologyDiagram,
    spec: &Spec,
    failures: &mut Vec<VerifyFailure>,
) -> usize {
    let mut ok = true;
    let dep_map: BTreeMap<&str, Option<&BTreeSet<terrane_ir::Effect>>> = spec
        .deps
        .iter()
        .map(|d| (d.plate.as_str(), d.allow.as_ref()))
        .collect();
    let spec_basename = spec.name.rsplit('/').next().unwrap_or(&spec.name);
    let mut drawn_deps: BTreeSet<&str> = BTreeSet::new();

    for edge in &topo.edges {
        if let Some(edge_caps) = &edge.allow {
            for eff in edge_caps {
                if spec.capabilities.deny.contains(eff)
                    || (spec.capabilities.has_allowlist && !spec.capabilities.allow.contains(eff))
                {
                    push_err(
                        failures,
                        "topology",
                        format!(
                            "topology edge '{} --> {}' grants capability '{eff}' forbidden by spec permissions",
                            edge.from, edge.to
                        ),
                    );
                    ok = false;
                }
            }
        }
        if edge.from == spec.name || edge.from == spec_basename {
            if let Some(declared_allow) = dep_map.get(edge.to.as_str()) {
                drawn_deps.insert(edge.to.as_str());
                if edge.allow.as_ref() != *declared_allow {
                    push_err(
                        failures,
                        "topology",
                        format!(
                            "topology edge '{} --> {}' capability label ({:?}) does not match declared '## Dependencies' allow ({:?})",
                            edge.from, edge.to, edge.allow, declared_allow
                        ),
                    );
                    ok = false;
                }
            } else {
                push_err(
                    failures,
                    "topology",
                    format!(
                        "topology edge '{} --> {}' references undeclared dependency '{}'",
                        edge.from, edge.to, edge.to
                    ),
                );
                ok = false;
            }
        }
    }

    for dep in &spec.deps {
        if !drawn_deps.contains(dep.plate.as_str()) {
            push_err(
                failures,
                "topology",
                format!(
                    "declared dependency '{}' is missing from '## Topology' flowchart",
                    dep.plate
                ),
            );
            ok = false;
        }
    }

    if has_topology_cycle(topo) {
        push_err(
            failures,
            "topology",
            "cyclic dependency graph detected in '## Topology' flowchart".to_owned(),
        );
        ok = false;
    }

    usize::from(ok)
}

fn has_topology_cycle(topo: &TopologyDiagram) -> bool {
    let mut nodes: BTreeSet<&str> = BTreeSet::new();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut indeg: BTreeMap<&str, usize> = BTreeMap::new();
    for edge in &topo.edges {
        nodes.insert(edge.from.as_str());
        nodes.insert(edge.to.as_str());
        adj.entry(edge.from.as_str())
            .or_default()
            .push(edge.to.as_str());
        *indeg.entry(edge.to.as_str()).or_insert(0) += 1;
        indeg.entry(edge.from.as_str()).or_insert(0);
    }
    let mut q: VecDeque<&str> = indeg
        .iter()
        .filter_map(|(&n, &d)| (d == 0).then_some(n))
        .collect();
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        if let Some(neighbors) = adj.get(u) {
            for &v in neighbors {
                if let Some(deg) = indeg.get_mut(v) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        q.push_back(v);
                    }
                }
            }
        }
    }
    visited < nodes.len()
}

fn push_err(failures: &mut Vec<VerifyFailure>, stage: &str, message: String) {
    failures.push(VerifyFailure {
        stage: stage.to_owned(),
        message,
        witness: None,
    });
}
