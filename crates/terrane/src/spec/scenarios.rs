//! Deterministic scenario and seeded property execution with Wasmtime fuel/arena budgets.

use crate::ir::{Module, SExpr, Type, format_expr};
use crate::spec::ast::{
    Budget, CaseValue, PropertyScenario, Scenario, SequenceScenario, Spec, TypedCallScenario,
};
use crate::spec::markdown_values::{resolve_case_stdout, resolve_case_value, typed_vals_match};
use crate::spec::scenario_bridge::{
    run_algebraic_property, run_simulate_scenario, verify_state_machine, verify_topology_diagram,
};
use crate::spec::scenario_exec::run_stateful_scenario;
use crate::spec::verify::VerifyFailure;
use crate::wasm::{
    RunConfig, TypedVal, eval_oracle_sexpr_self_hosted, run_wasm, run_wasm_typed,
    sample_range_self_hosted,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ScenarioMetrics {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

impl ScenarioMetrics {
    pub(crate) fn record(&mut self, fuel: u64, arena: u32) {
        self.peak_fuel = self.peak_fuel.max(fuel);
        self.peak_arena_bytes = self.peak_arena_bytes.max(arena);
    }

    fn merge(&mut self, other: Self) {
        self.passed += other.passed;
        self.record(other.peak_fuel, other.peak_arena_bytes);
    }
}

fn push_fail(
    failures: &mut Vec<VerifyFailure>,
    stage: &str,
    message: String,
    witness: Option<BTreeMap<String, String>>,
) {
    failures.push(VerifyFailure {
        stage: stage.to_owned(),
        message,
        witness,
    });
}

fn verify_sequence_scenario(
    seq: &SequenceScenario,
    module: &Module,
    wasm: &[u8],
    base_cfg: &RunConfig,
    budget: &Budget,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let mut stats = ScenarioMetrics::default();
    let mut cfg = base_cfg.clone();
    if let Some(seed) = seq.seed {
        cfg.seed = seed;
    }
    let name = seq.label.as_deref().unwrap_or("unnamed");
    for (idx, step) in seq.steps.iter().enumerate() {
        let lbl = format!("sequence '{name}' step {} ({})", idx + 1, step.callee);
        let ts = TypedStepSpec {
            callee: &step.callee,
            label: Some(&lbl),
            args: &step.args,
            expected_return: step.expected_return.as_ref(),
            expected_stdout: step.expected_stdout.as_ref(),
        };
        if execute_typed_step(
            &ts,
            module,
            wasm,
            &cfg,
            budget,
            fixture_roots,
            &mut stats,
            failures,
        ) {
            stats.passed += 1;
        }
    }
    stats
}

fn eval_i64(expr: &SExpr, var: Option<(&str, i64)>) -> Result<i64, String> {
    let (var_name, var_val) = var.unwrap_or(("", 0));
    eval_oracle_sexpr_self_hosted(&format_expr(expr), var_name, var_val)
        .map_err(|e| format!("self-hosted property oracle failed: {e}"))?
}

pub(crate) fn run_all_scenarios(
    spec: &Spec,
    module: &Module,
    wasm: &[u8],
    property_seed: u64,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let exec_fuel_limit = spec
        .budget
        .max_fuel
        .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000));
    let mut runner = ScenarioRunner {
        spec,
        module,
        wasm,
        run_cfg: RunConfig {
            fuel_limit: exec_fuel_limit,
            ..RunConfig::default()
        },
        property_seed,
        fixture_roots,
        metrics: ScenarioMetrics::default(),
        failures,
    };

    for scenario in &spec.scenarios {
        match scenario {
            Scenario::AssertEq {
                callee,
                args,
                expected,
            } => {
                runner.metrics.passed +=
                    usize::from(runner.execute_and_check(callee, args, *expected, None));
            }
            Scenario::TypedCall(call) => {
                runner.metrics.passed += usize::from(runner.execute_typed_call(call));
            }
            Scenario::Stateful(sc) => runner.metrics.merge(run_stateful_scenario(
                sc,
                runner.module,
                runner.wasm,
                &runner.run_cfg,
                &runner.spec.budget,
                runner.fixture_roots,
                runner.failures,
            )),
            Scenario::StateMachine(fsm) => runner.metrics.merge(verify_state_machine(
                fsm,
                runner.module,
                runner.wasm,
                &runner.run_cfg,
                &runner.spec.budget,
                runner.failures,
            )),
            Scenario::Sequence(seq) => runner.metrics.merge(verify_sequence_scenario(
                seq,
                runner.module,
                runner.wasm,
                &runner.run_cfg,
                &runner.spec.budget,
                runner.fixture_roots,
                runner.failures,
            )),
            Scenario::Topology(topo) => {
                runner.metrics.passed +=
                    verify_topology_diagram(topo, runner.spec, runner.failures);
            }
            Scenario::Simulate(sim) => runner.metrics.merge(run_simulate_scenario(
                sim,
                runner.module,
                runner.wasm,
                &runner.run_cfg,
                &runner.spec.budget,
                runner.fixture_roots,
                runner.failures,
            )),
            Scenario::Property(prop) => runner.run_property(prop),
            Scenario::AlgebraicProperty(prop) => runner.metrics.merge(run_algebraic_property(
                prop,
                runner.module,
                runner.wasm,
                &runner.run_cfg,
                &runner.spec.budget,
                runner.property_seed,
                runner.failures,
            )),
        }
    }

    runner.metrics
}

struct ScenarioRunner<'a> {
    spec: &'a Spec,
    module: &'a Module,
    wasm: &'a [u8],
    run_cfg: RunConfig,
    property_seed: u64,
    fixture_roots: &'a [PathBuf],
    metrics: ScenarioMetrics,
    failures: &'a mut Vec<VerifyFailure>,
}

impl ScenarioRunner<'_> {
    fn run_property(&mut self, prop: &PropertyScenario) {
        let samples =
            match sample_range_self_hosted(prop.lo, prop.hi, prop.seeds, self.property_seed) {
                Ok(s) => s,
                Err(e) => {
                    push_fail(
                        self.failures,
                        "scenario",
                        format!("property range sampling failed: {e}"),
                        None,
                    );
                    return;
                }
            };
        for val in samples {
            let binding = Some((prop.var.as_str(), val));
            let witness = || Some(BTreeMap::from([(prop.var.clone(), val.to_string())]));
            let mut evaluated_args = Vec::with_capacity(prop.args.len());
            for arg_expr in &prop.args {
                match eval_i64(arg_expr, binding) {
                    Ok(v) => evaluated_args.push(v),
                    Err(e) => {
                        push_fail(
                            self.failures,
                            "scenario",
                            format!("property arg evaluation failed: {e}"),
                            witness(),
                        );
                        return;
                    }
                }
            }
            let expected = match eval_i64(&prop.expected, binding) {
                Ok(v) => v,
                Err(e) => {
                    push_fail(
                        self.failures,
                        "scenario",
                        format!("property oracle evaluation failed: {e}"),
                        witness(),
                    );
                    return;
                }
            };
            if !self.execute_and_check(&prop.callee, &evaluated_args, expected, witness()) {
                return;
            }
            self.metrics.passed += 1;
        }
    }

    fn execute_and_check(
        &mut self,
        callee: &str,
        args: &[i64],
        expected: i64,
        witness: Option<BTreeMap<String, String>>,
    ) -> bool {
        let res = match run_wasm(self.wasm, callee, args, &self.run_cfg) {
            Ok(r) => r,
            Err(e) => {
                push_fail(
                    self.failures,
                    "scenario",
                    format!("{callee}({args:?}) trapped/failed: {e}"),
                    witness,
                );
                return false;
            }
        };

        self.metrics.record(res.fuel_consumed, res.arena_bytes_used);

        let mut ok = true;
        let actual_str = res.return_value.as_deref().unwrap_or("unit");
        if actual_str != expected.to_string() {
            push_fail(
                self.failures,
                "scenario",
                format!("{callee}({args:?}) returned {actual_str}, expected {expected}"),
                witness.clone(),
            );
            ok = false;
        }

        let label = format!("{callee}({args:?})");
        ok &= check_budget_limits_with_witness(
            &label,
            res.fuel_consumed,
            res.arena_bytes_used,
            &self.spec.budget,
            witness,
            self.failures,
        );
        ok
    }

    fn execute_typed_call(&mut self, call: &TypedCallScenario) -> bool {
        let mut cfg = self.run_cfg.clone();
        if let Some(seed) = call.seed {
            cfg.seed = seed;
        }
        let step = TypedStepSpec {
            callee: &call.callee,
            label: call.label.as_deref(),
            args: &call.args,
            expected_return: call.expected_return.as_ref(),
            expected_stdout: call.expected_stdout.as_ref(),
        };
        execute_typed_step(
            &step,
            self.module,
            self.wasm,
            &cfg,
            &self.spec.budget,
            self.fixture_roots,
            &mut self.metrics,
            self.failures,
        )
    }
}

/// Parameters for executing and checking a single typed Wasm scenario step.
pub(crate) struct TypedStepSpec<'a> {
    pub(crate) callee: &'a str,
    pub(crate) label: Option<&'a str>,
    pub(crate) args: &'a [CaseValue],
    pub(crate) expected_return: Option<&'a CaseValue>,
    pub(crate) expected_stdout: Option<&'a CaseValue>,
}

/// Resolves fixtures, invokes `step.callee` via `run_wasm_typed`, checks return/stdout assertions,
/// enforces fuel/arena budgets, and records telemetry into `metrics`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_typed_step(
    step: &TypedStepSpec<'_>,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    fixture_roots: &[PathBuf],
    metrics: &mut ScenarioMetrics,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let err_prefix = step.label.unwrap_or(step.callee);
    let Some((args, expected_return, expected_stdout)) =
        resolve_step_values(step, err_prefix, fixture_roots, failures)
    else {
        return false;
    };
    let call_label = match step.label {
        Some(lbl) if lbl.starts_with("sequence '") => lbl.to_owned(),
        Some(lbl) => format!("{} [case '{lbl}']", step.callee),
        None => format_call_label(step.callee, &args),
    };
    let res = match run_wasm_typed(wasm, module, step.callee, &args, run_cfg) {
        Ok(r) => r,
        Err(e) => {
            push_fail(
                failures,
                "scenario",
                format!("{call_label} trapped/failed: {e}"),
                None,
            );
            return false;
        }
    };

    metrics.record(res.fuel_consumed, res.arena_bytes_used);

    let mut ok = true;
    if let Some(expected_ret) = &expected_return {
        let ret_ty = module
            .functions
            .iter()
            .find(|f| f.name == step.callee)
            .map_or(&Type::I64, |f| &f.ret);
        if !typed_vals_match(&res.return_val, expected_ret, ret_ty, module) {
            let msg = format!(
                "{call_label} returned {}, expected {expected_ret}",
                res.return_val
            );
            push_fail(failures, "scenario", msg, None);
            ok = false;
        }
    }
    if let Some(expected_out) = &expected_stdout
        && res.stdout != *expected_out
    {
        let msg = format!(
            "{call_label} stdout was {:?}, expected {expected_out:?}",
            res.stdout
        );
        push_fail(failures, "scenario", msg, None);
        ok = false;
    }
    ok &= check_budget_limits(
        &call_label,
        res.fuel_consumed,
        res.arena_bytes_used,
        budget,
        failures,
    );
    ok
}

fn resolve_step_values(
    step: &TypedStepSpec<'_>,
    prefix: &str,
    roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> Option<(Vec<TypedVal>, Option<TypedVal>, Option<String>)> {
    fn rec<T>(f: &mut Vec<VerifyFailure>, p: &str, k: &str, r: Result<T, String>) -> Option<T> {
        r.map_err(|m| push_fail(f, "scenario", format!("{p} {k} load failed: {m}"), None))
            .ok()
    }
    let args = rec(
        failures,
        prefix,
        "fixture",
        step.args
            .iter()
            .map(|a| resolve_case_value(a, roots))
            .collect(),
    )?;
    let ret = rec(
        failures,
        prefix,
        "expected fixture",
        step.expected_return
            .map(|cv| resolve_case_value(cv, roots))
            .transpose(),
    )?;
    let out = rec(
        failures,
        prefix,
        "stdout fixture",
        step.expected_stdout
            .map(|cv| resolve_case_stdout(cv, roots))
            .transpose(),
    )?;
    Some((args, ret, out))
}

pub(crate) fn check_budget_limits(
    label: &str,
    fuel: u64,
    arena: u32,
    budget: &Budget,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    check_budget_limits_with_witness(label, fuel, arena, budget, None, failures)
}

fn check_budget_limits_with_witness(
    label: &str,
    fuel: u64,
    arena: u32,
    budget: &Budget,
    witness: Option<BTreeMap<String, String>>,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let mut ok = true;
    if let Some(max_fuel) = budget.max_fuel
        && fuel > max_fuel
    {
        let msg = format!("{label} consumed {fuel} fuel, exceeding budget max_fuel {max_fuel}");
        push_fail(failures, "budget", msg, witness.clone());
        ok = false;
    }
    if let Some(max_arena) = budget.max_arena_bytes
        && arena > max_arena
    {
        let msg = format!(
            "{label} used {arena} arena bytes, exceeding budget max_arena_bytes {max_arena}"
        );
        push_fail(failures, "budget", msg, witness);
        ok = false;
    }
    ok
}

fn format_call_label(callee: &str, args: &[TypedVal]) -> String {
    let rendered: Vec<String> = args.iter().map(ToString::to_string).collect();
    format!("{callee}({})", rendered.join(", "))
}
