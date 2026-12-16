//! Deterministic scenario and seeded property execution with Wasmtime fuel/arena budgets.

use crate::ir::{Module, Type};
use crate::spec::ast::{PropertyScenario, Scenario, Spec, TypedCallScenario};
use crate::spec::eval::{eval_i64, sample_range};
use crate::spec::markdown_cases::{resolve_case_stdout, resolve_case_value};
use crate::spec::mermaid_verify::{
    verify_sequence_scenario, verify_state_machine, verify_topology_diagram,
};
use crate::spec::property_exec::run_algebraic_property;
use crate::spec::simulate::run_simulate_scenario;
use crate::spec::verify::VerifyFailure;
use crate::wasm::{RunConfig, TypedVal, run_wasm, run_wasm_typed};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) struct ScenarioMetrics {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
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
        passed: 0,
        peak_fuel: 0,
        peak_arena_bytes: 0,
        failures,
    };

    for scenario in &spec.scenarios {
        match scenario {
            Scenario::AssertEq {
                callee,
                args,
                expected,
            } => {
                if runner.execute_and_check(callee, args, *expected, None) {
                    runner.passed += 1;
                }
            }
            Scenario::TypedCall(call) => {
                if runner.execute_typed_call(call) {
                    runner.passed += 1;
                }
            }
            Scenario::StateMachine(fsm) => {
                let s = verify_state_machine(
                    fsm,
                    runner.module,
                    runner.wasm,
                    &runner.run_cfg,
                    &runner.spec.budget,
                    runner.failures,
                );
                runner.record_stats(s.passed, s.peak_fuel, s.peak_arena_bytes);
            }
            Scenario::Sequence(seq) => {
                let s = verify_sequence_scenario(
                    seq,
                    runner.module,
                    runner.wasm,
                    &runner.run_cfg,
                    &runner.spec.budget,
                    runner.fixture_roots,
                    runner.failures,
                );
                runner.record_stats(s.passed, s.peak_fuel, s.peak_arena_bytes);
            }
            Scenario::Topology(topo) => {
                runner.passed += verify_topology_diagram(topo, runner.spec, runner.failures);
            }
            Scenario::Simulate(sim) => {
                let s = run_simulate_scenario(
                    sim,
                    runner.module,
                    runner.wasm,
                    &runner.run_cfg,
                    &runner.spec.budget,
                    runner.fixture_roots,
                    runner.failures,
                );
                runner.record_stats(s.passed, s.peak_fuel, s.peak_arena_bytes);
            }
            Scenario::Property(prop) => runner.run_property(prop),
            Scenario::AlgebraicProperty(prop) => {
                let s = run_algebraic_property(
                    prop,
                    runner.module,
                    runner.wasm,
                    &runner.run_cfg,
                    &runner.spec.budget,
                    runner.property_seed,
                    runner.failures,
                );
                runner.record_stats(s.passed, s.peak_fuel, s.peak_arena_bytes);
            }
        }
    }

    ScenarioMetrics {
        passed: runner.passed,
        peak_fuel: runner.peak_fuel,
        peak_arena_bytes: runner.peak_arena_bytes,
    }
}

struct ScenarioRunner<'a> {
    spec: &'a Spec,
    module: &'a Module,
    wasm: &'a [u8],
    run_cfg: RunConfig,
    property_seed: u64,
    fixture_roots: &'a [PathBuf],
    passed: usize,
    peak_fuel: u64,
    peak_arena_bytes: u32,
    failures: &'a mut Vec<VerifyFailure>,
}

impl ScenarioRunner<'_> {
    fn record_stats(&mut self, passed: usize, peak_fuel: u64, peak_arena_bytes: u32) {
        self.passed += passed;
        self.peak_fuel = self.peak_fuel.max(peak_fuel);
        self.peak_arena_bytes = self.peak_arena_bytes.max(peak_arena_bytes);
    }

    fn run_property(&mut self, prop: &PropertyScenario) {
        let samples = match sample_range(prop.lo, prop.hi, prop.seeds, self.property_seed) {
            Ok(s) => s,
            Err(e) => {
                self.failures.push(VerifyFailure {
                    stage: "scenario".to_owned(),
                    message: format!("property range sampling failed: {e}"),
                    witness: None,
                });
                return;
            }
        };
        for val in samples {
            let binding = Some((prop.var.as_str(), val));
            let mut evaluated_args = Vec::with_capacity(prop.args.len());
            for arg_expr in &prop.args {
                match eval_i64(arg_expr, binding) {
                    Ok(v) => evaluated_args.push(v),
                    Err(e) => {
                        self.failures.push(VerifyFailure {
                            stage: "scenario".to_owned(),
                            message: format!("property arg evaluation failed: {e}"),
                            witness: Some(BTreeMap::from([(prop.var.clone(), val.to_string())])),
                        });
                        return;
                    }
                }
            }
            let expected = match eval_i64(&prop.expected, binding) {
                Ok(v) => v,
                Err(e) => {
                    self.failures.push(VerifyFailure {
                        stage: "scenario".to_owned(),
                        message: format!("property oracle evaluation failed: {e}"),
                        witness: Some(BTreeMap::from([(prop.var.clone(), val.to_string())])),
                    });
                    return;
                }
            };
            let witness = BTreeMap::from([(prop.var.clone(), val.to_string())]);
            if !self.execute_and_check(&prop.callee, &evaluated_args, expected, Some(witness)) {
                return;
            }
            self.passed += 1;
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
                self.failures.push(VerifyFailure {
                    stage: "scenario".to_owned(),
                    message: format!("{callee}({args:?}) trapped/failed: {e}"),
                    witness,
                });
                return false;
            }
        };

        self.peak_fuel = self.peak_fuel.max(res.fuel_consumed);
        self.peak_arena_bytes = self.peak_arena_bytes.max(res.arena_bytes_used);

        let mut ok = true;
        let actual_str = res.return_value.as_deref().unwrap_or("unit");
        if actual_str != expected.to_string() {
            self.failures.push(VerifyFailure {
                stage: "scenario".to_owned(),
                message: format!("{callee}({args:?}) returned {actual_str}, expected {expected}"),
                witness: witness.clone(),
            });
            ok = false;
        }

        if let Some(max_fuel) = self.spec.budget.max_fuel
            && res.fuel_consumed > max_fuel
        {
            self.failures.push(VerifyFailure {
                stage: "budget".to_owned(),
                message: format!(
                    "{callee}({args:?}) consumed {} fuel, exceeding budget max_fuel {max_fuel}",
                    res.fuel_consumed
                ),
                witness: witness.clone(),
            });
            ok = false;
        }

        if let Some(max_arena) = self.spec.budget.max_arena_bytes
            && res.arena_bytes_used > max_arena
        {
            self.failures.push(VerifyFailure {
                stage: "budget".to_owned(),
                message: format!(
                    "{callee}({args:?}) used {} arena bytes, exceeding budget max_arena_bytes {max_arena}",
                    res.arena_bytes_used
                ),
                witness,
            });
            ok = false;
        }
        ok
    }

    fn execute_typed_call(&mut self, call: &TypedCallScenario) -> bool {
        let Some((resolved_args, expected_return, expected_stdout)) =
            self.resolve_typed_inputs(call)
        else {
            return false;
        };
        let mut cfg = self.run_cfg.clone();
        if let Some(seed) = call.seed {
            cfg.seed = seed;
        }
        let call_label = match &call.label {
            Some(lbl) => format!("{} [case '{lbl}']", call.callee),
            None => format_call_label(&call.callee, &resolved_args),
        };
        let res = match run_wasm_typed(self.wasm, self.module, &call.callee, &resolved_args, &cfg) {
            Ok(r) => r,
            Err(e) => {
                self.failures.push(VerifyFailure {
                    stage: "scenario".to_owned(),
                    message: format!("{call_label} trapped/failed: {e}"),
                    witness: None,
                });
                return false;
            }
        };

        self.peak_fuel = self.peak_fuel.max(res.fuel_consumed);
        self.peak_arena_bytes = self.peak_arena_bytes.max(res.arena_bytes_used);

        let mut ok = true;
        if let Some(expected_ret) = &expected_return {
            let ret_ty = self
                .module
                .functions
                .iter()
                .find(|f| f.name == call.callee)
                .map_or(&Type::I64, |f| &f.ret);
            if !typed_vals_match(&res.return_val, expected_ret, ret_ty, self.module) {
                self.failures.push(VerifyFailure {
                    stage: "scenario".to_owned(),
                    message: format!(
                        "{call_label} returned {}, expected {expected_ret}",
                        res.return_val
                    ),
                    witness: None,
                });
                ok = false;
            }
        }
        if let Some(expected_out) = &expected_stdout
            && res.stdout != *expected_out
        {
            self.failures.push(VerifyFailure {
                stage: "scenario".to_owned(),
                message: format!(
                    "{call_label} stdout was {:?}, expected {:?}",
                    res.stdout, expected_out
                ),
                witness: None,
            });
            ok = false;
        }
        ok &= self.check_resource_budgets(&call_label, res.fuel_consumed, res.arena_bytes_used);
        ok
    }

    fn resolve_typed_inputs(
        &mut self,
        call: &TypedCallScenario,
    ) -> Option<(Vec<TypedVal>, Option<TypedVal>, Option<String>)> {
        let mut resolved_args = Vec::with_capacity(call.args.len());
        for a in &call.args {
            match resolve_case_value(a, self.fixture_roots) {
                Ok(v) => resolved_args.push(v),
                Err(msg) => {
                    self.failures.push(VerifyFailure {
                        stage: "scenario".to_owned(),
                        message: format!("{} fixture load failed: {msg}", call.callee),
                        witness: None,
                    });
                    return None;
                }
            }
        }
        let expected_return = match &call.expected_return {
            Some(cv) => match resolve_case_value(cv, self.fixture_roots) {
                Ok(v) => Some(v),
                Err(msg) => {
                    self.failures.push(VerifyFailure {
                        stage: "scenario".to_owned(),
                        message: format!("{} expected fixture load failed: {msg}", call.callee),
                        witness: None,
                    });
                    return None;
                }
            },
            None => None,
        };
        let expected_stdout = match &call.expected_stdout {
            Some(cv) => match resolve_case_stdout(cv, self.fixture_roots) {
                Ok(s) => Some(s),
                Err(msg) => {
                    self.failures.push(VerifyFailure {
                        stage: "scenario".to_owned(),
                        message: format!("{} stdout fixture load failed: {msg}", call.callee),
                        witness: None,
                    });
                    return None;
                }
            },
            None => None,
        };
        Some((resolved_args, expected_return, expected_stdout))
    }

    fn check_resource_budgets(&mut self, label: &str, fuel: u64, arena: u32) -> bool {
        check_budget_limits(label, fuel, arena, &self.spec.budget, self.failures)
    }
}

pub(crate) fn check_budget_limits(
    label: &str,
    fuel: u64,
    arena: u32,
    budget: &crate::spec::ast::Budget,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    let mut ok = true;
    if let Some(max_fuel) = budget.max_fuel
        && fuel > max_fuel
    {
        failures.push(VerifyFailure {
            stage: "budget".to_owned(),
            message: format!("{label} consumed {fuel} fuel, exceeding budget max_fuel {max_fuel}"),
            witness: None,
        });
        ok = false;
    }
    if let Some(max_arena) = budget.max_arena_bytes
        && arena > max_arena
    {
        failures.push(VerifyFailure {
            stage: "budget".to_owned(),
            message: format!(
                "{label} used {arena} arena bytes, exceeding budget max_arena_bytes {max_arena}"
            ),
            witness: None,
        });
        ok = false;
    }
    ok
}

fn format_call_label(callee: &str, args: &[TypedVal]) -> String {
    let rendered: Vec<String> = args.iter().map(ToString::to_string).collect();
    format!("{callee}({})", rendered.join(", "))
}

pub(crate) fn typed_vals_match(
    actual: &TypedVal,
    expected: &TypedVal,
    ty: &Type,
    module: &Module,
) -> bool {
    if actual == expected {
        return true;
    }
    match (actual, expected) {
        (TypedVal::I32(a), TypedVal::I64(b)) => i64::from(*a) == *b,
        (TypedVal::Bool(a), TypedVal::I64(b)) => i64::from(*a) == *b,
        (TypedVal::Enum { variant, fields }, TypedVal::I64(tag)) if fields.is_empty() => {
            if let Type::Named(ename) = ty
                && let Some(en) = module.enums.iter().find(|e| e.name == *ename)
                && let Some((idx, _)) = en.variant_index(variant)
            {
                return i64::try_from(idx).ok() == Some(*tag);
            }
            false
        }
        (
            TypedVal::Enum {
                variant: av,
                fields: af,
            },
            TypedVal::Enum {
                variant: ev,
                fields: ef,
            },
        ) => {
            if av != ev || af.len() != ef.len() {
                return false;
            }
            let field_tys: Vec<Type> = match ty {
                Type::Named(ename) => module
                    .enums
                    .iter()
                    .find(|e| e.name == *ename)
                    .and_then(|en| en.variant_index(av))
                    .map_or_default(|(_, v)| v.fields.clone()),
                _ => Vec::new(),
            };
            af.iter().zip(ef.iter()).enumerate().all(|(i, (a, e))| {
                let fty = field_tys.get(i).unwrap_or(&Type::I64);
                typed_vals_match(a, e, fty, module)
            })
        }
        (
            TypedVal::Struct {
                name: an,
                fields: af,
            },
            TypedVal::Struct {
                name: en,
                fields: ef,
            },
        ) => {
            if let (Some(a_name), Some(e_name)) = (an, en)
                && a_name != e_name
            {
                return false;
            }
            if af.len() != ef.len() {
                return false;
            }
            let expected_map: BTreeMap<&str, &TypedVal> =
                ef.iter().map(|(k, v)| (k.as_str(), v)).collect();
            let struct_def = match ty {
                Type::Named(sname) => module.structs.iter().find(|s| s.name == *sname),
                _ => None,
            };
            af.iter().all(|(k, av)| {
                let Some(ev) = expected_map.get(k.as_str()) else {
                    return false;
                };
                let fty = struct_def
                    .and_then(|sd| sd.fields.iter().find(|f| f.name == *k))
                    .map_or(&Type::I64, |f| &f.ty);
                typed_vals_match(av, ev, fty, module)
            })
        }
        _ => false,
    }
}
