//! Deterministic virtual-host executor for stateful `#### Scenario:` fixtures (`SimDb`,
//! `SimFs`, and `SimHttp`).

use crate::ir::{Module, Type};
use crate::spec::ast::{Budget, ScenarioAssert, ScenarioSetup, StatefulScenario};
use crate::spec::http_wire::decode_response_envelope;
use crate::spec::markdown_cases::resolve_case_value;
use crate::spec::markdown_values::typed_vals_match;
use crate::spec::scenarios::{ScenarioMetrics, check_budget_limits};
use crate::spec::verify::VerifyFailure;
use crate::wasm::{RunConfig, SimHttpResponse, TypedRunResult, TypedVal, run_wasm_typed};
use std::path::PathBuf;

/// Executes a single [`StatefulScenario`] against a fresh deterministic virtual host (`SimDb`,
/// `SimFs`, `SimHttp`), checking all post-conditions and resource budgets.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_stateful_scenario(
    sc: &StatefulScenario,
    module: &Module,
    wasm: &[u8],
    base_cfg: &RunConfig,
    budget: &Budget,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let mut metrics = ScenarioMetrics::default();
    let label = match &sc.label {
        Some(lbl) => format!("{} [scenario '{lbl}']", sc.callee),
        None => format!("{} [scenario]", sc.callee),
    };

    let mut args = Vec::with_capacity(sc.args.len());
    for a in &sc.args {
        match resolve_case_value(a, fixture_roots) {
            Ok(v) => args.push(v),
            Err(m) => {
                push_scenario_fail(failures, format!("{label} fixture load failed: {m}"));
                return metrics;
            }
        }
    }

    let mut cfg = base_cfg.clone();
    for given in &sc.givens {
        match given {
            ScenarioSetup::DbSet { key, value } => {
                cfg.db_entries.insert(key.clone(), value.clone());
            }
            ScenarioSetup::DbAbsent { key } => {
                cfg.db_entries.remove(key);
            }
            ScenarioSetup::FsSet { path, value } => {
                cfg.fs_files.insert(path.clone(), value.clone());
            }
            ScenarioSetup::HttpMock {
                method,
                url,
                status,
                body,
            } => {
                cfg.http_routes.insert(
                    format!("{method} {url}"),
                    SimHttpResponse::with_status(*status, body.clone()),
                );
            }
            ScenarioSetup::Seed(s) => {
                cfg.seed = *s;
            }
        }
    }

    let res = match run_wasm_typed(wasm, module, &sc.callee, &args, &cfg) {
        Ok(r) => r,
        Err(e) => {
            push_scenario_fail(failures, format!("{label} trapped/failed: {e}"));
            return metrics;
        }
    };
    metrics.record(res.fuel_consumed, res.arena_bytes_used);

    let ret_ty = module
        .functions
        .iter()
        .find(|f| f.name == sc.callee)
        .map_or(&Type::I64, |f| &f.ret);

    let mut ok = true;
    for assertion in &sc.assertions {
        ok &= check_assertion(
            assertion,
            &label,
            ret_ty,
            module,
            &res,
            fixture_roots,
            failures,
        );
    }
    ok &= check_budget_limits(
        &label,
        res.fuel_consumed,
        res.arena_bytes_used,
        budget,
        failures,
    );
    if ok {
        metrics.passed += 1;
    }
    metrics
}

fn check_assertion(
    assertion: &ScenarioAssert,
    label: &str,
    ret_ty: &Type,
    module: &Module,
    res: &TypedRunResult,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match assertion {
        ScenarioAssert::ReturnsEq(cv) => match resolve_case_value(cv, fixture_roots) {
            Ok(exp) => {
                if !typed_vals_match(&res.return_val, &exp, ret_ty, module) {
                    push_scenario_fail(
                        failures,
                        format!("{label} returned {}, expected {exp}", res.return_val),
                    );
                    return false;
                }
                true
            }
            Err(m) => {
                push_scenario_fail(
                    failures,
                    format!("{label} expected fixture load failed: {m}"),
                );
                false
            }
        },
        ScenarioAssert::ReturnsContains(needle) => match &res.return_val {
            TypedVal::Bytes(hay) => {
                let found =
                    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle.as_slice());
                if !found {
                    push_scenario_fail(
                        failures,
                        format!(
                            "{label} return bytes {:?} did not contain {:?}",
                            String::from_utf8_lossy(hay),
                            String::from_utf8_lossy(needle)
                        ),
                    );
                    return false;
                }
                true
            }
            other => {
                push_scenario_fail(
                    failures,
                    format!("{label} 'returns contains' requires bytes return, got {other}"),
                );
                false
            }
        },
        ScenarioAssert::StatusEq(expected_status) => match &res.return_val {
            TypedVal::Bytes(env) => {
                let decoded = decode_response_envelope(env, res.fuel_consumed);
                if decoded.status != *expected_status {
                    push_scenario_fail(
                        failures,
                        format!(
                            "{label} HTTP status was {}, expected {expected_status} (body: {:?})",
                            decoded.status,
                            String::from_utf8_lossy(&decoded.body)
                        ),
                    );
                    return false;
                }
                true
            }
            other => {
                push_scenario_fail(
                    failures,
                    format!("{label} 'status ==' requires bytes HTTP envelope return, got {other}"),
                );
                false
            }
        },
        ScenarioAssert::StdoutEq(expected) => {
            if res.stdout != *expected {
                push_scenario_fail(
                    failures,
                    format!("{label} stdout was {:?}, expected {expected:?}", res.stdout),
                );
                return false;
            }
            true
        }
        ScenarioAssert::DbEq { key, value } => {
            check_map_eq("db", key, value, res.db_entries.get(key), label, failures)
        }
        ScenarioAssert::DbAbsent { key } => {
            check_map_absent("db", key, res.db_entries.get(key), label, failures)
        }
        ScenarioAssert::FsEq { path, value } => {
            check_map_eq("fs", path, value, res.fs_files.get(path), label, failures)
        }
        ScenarioAssert::FsAbsent { path } => {
            check_map_absent("fs", path, res.fs_files.get(path), label, failures)
        }
    }
}

fn check_map_eq(
    store: &str,
    key: &str,
    expected: &[u8],
    actual: Option<&Vec<u8>>,
    label: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    if actual.map(Vec::as_slice) != Some(expected) {
        push_scenario_fail(
            failures,
            format!(
                "{label} {store}[{key:?}] was {:?}, expected {:?}",
                actual.map(|v| String::from_utf8_lossy(v)),
                String::from_utf8_lossy(expected)
            ),
        );
        return false;
    }
    true
}

fn check_map_absent(
    store: &str,
    key: &str,
    actual: Option<&Vec<u8>>,
    label: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    if let Some(found) = actual {
        push_scenario_fail(
            failures,
            format!(
                "{label} expected {store}[{key:?}] to be absent, found {:?}",
                String::from_utf8_lossy(found)
            ),
        );
        return false;
    }
    true
}

fn push_scenario_fail(failures: &mut Vec<VerifyFailure>, message: String) {
    failures.push(VerifyFailure {
        stage: "scenario".to_owned(),
        message,
        witness: None,
    });
}
