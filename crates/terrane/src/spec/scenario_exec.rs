//! Deterministic virtual-host executor for single- and multi-step stateful `#### Scenario:`
//! fixtures (`SimDb`, `SimFs`, and `SimHttp` with outbound request-log assertions).

use crate::ir::{Module, Type};
use crate::spec::ast::{Budget, ScenarioAssert, ScenarioSetup, StatefulScenario};
use crate::spec::http_wire::decode_response_envelope;
use crate::spec::markdown_values::{resolve_case_value, typed_vals_match};
use crate::spec::scenarios::{ScenarioMetrics, check_budget_limits};
use crate::spec::verify::VerifyFailure;
use crate::wasm::{
    RunConfig, SimHttpRequest, SimHttpResponse, TypedRunResult, TypedVal, run_wasm_typed,
};
use std::path::PathBuf;

/// Applies `- Given ...` virtual host setup directives to `cfg`.
pub(crate) fn apply_scenario_givens(givens: &[ScenarioSetup], cfg: &mut RunConfig) {
    for given in givens {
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
            ScenarioSetup::FsAbsent { path } => {
                cfg.fs_files.remove(path);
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
            ScenarioSetup::Seed(s) => cfg.seed = *s,
            ScenarioSetup::Clock(ms) => {
                cfg.start_clock = *ms;
                cfg.clock_step = 0;
            }
        }
    }
}

/// Executes a single [`StatefulScenario`] against a persistent deterministic virtual host
/// (`SimDb`, `SimFs`, `SimHttp`, virtual clock), carrying state across all `When` steps and
/// checking every post-condition and resource budget.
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
    let base_label = match &sc.label {
        Some(lbl) => format!("{} [scenario '{lbl}']", sc.owner),
        None => format!("{} [scenario]", sc.owner),
    };

    let mut cfg = base_cfg.clone();
    apply_scenario_givens(&sc.givens, &mut cfg);

    let mut accumulated_http_log: Vec<SimHttpRequest> = Vec::new();
    let multi_step = sc.steps.len() > 1;
    let mut all_ok = true;

    for (idx, step) in sc.steps.iter().enumerate() {
        if let Some(delta_ms) = step.advance_clock_ms {
            cfg.start_clock = cfg.start_clock.saturating_add(delta_ms);
            continue;
        }
        let label = if multi_step {
            format!("{base_label} step {} ({})", idx + 1, step.callee)
        } else {
            base_label.clone()
        };
        let mut args = Vec::with_capacity(step.args.len());
        for a in &step.args {
            match resolve_case_value(a, fixture_roots) {
                Ok(v) => args.push(v),
                Err(m) => {
                    push_scenario_fail(failures, format!("{label} fixture load failed: {m}"));
                    return metrics;
                }
            }
        }

        let res = match run_wasm_typed(wasm, module, &step.callee, &args, &cfg) {
            Ok(r) => r,
            Err(e) => {
                push_scenario_fail(failures, format!("{label} trapped/failed: {e}"));
                return metrics;
            }
        };
        metrics.record(res.fuel_consumed, res.arena_bytes_used);

        // Carry virtual host state forward into any subsequent `When` step.
        cfg.db_entries.clone_from(&res.db_entries);
        cfg.fs_files.clone_from(&res.fs_files);
        cfg.start_clock = res.final_clock;
        accumulated_http_log.extend(res.http_log.iter().cloned());

        let ret_ty = module
            .functions
            .iter()
            .find(|f| f.name == step.callee)
            .map_or(&Type::I64, |f| &f.ret);

        for assertion in &step.assertions {
            all_ok &= check_assertion(
                assertion,
                &label,
                ret_ty,
                module,
                &res,
                &accumulated_http_log,
                fixture_roots,
                failures,
            );
        }
        all_ok &= check_budget_limits(
            &label,
            res.fuel_consumed,
            res.arena_bytes_used,
            budget,
            failures,
        );
    }

    if all_ok {
        metrics.passed += 1;
    }
    metrics
}

#[allow(clippy::too_many_arguments)]
fn check_assertion(
    assertion: &ScenarioAssert,
    label: &str,
    ret_ty: &Type,
    module: &Module,
    res: &TypedRunResult,
    http_log: &[SimHttpRequest],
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
        ScenarioAssert::ReturnsContains(needle) => {
            check_returns_contains(&res.return_val, needle, label, failures)
        }
        ScenarioAssert::StatusEq(expected_status) => check_status_eq(
            &res.return_val,
            res.fuel_consumed,
            *expected_status,
            label,
            failures,
        ),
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
        ScenarioAssert::StdoutContains(needle) => {
            if !res.stdout.contains(needle.as_str()) {
                push_scenario_fail(
                    failures,
                    format!("{label} stdout {:?} did not contain {needle:?}", res.stdout),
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
        ScenarioAssert::HttpCalled { .. }
        | ScenarioAssert::HttpCalledWith { .. }
        | ScenarioAssert::HttpNotCalled { .. } => {
            check_http_assertion(assertion, http_log, label, failures)
        }
    }
}

fn check_returns_contains(
    return_val: &TypedVal,
    needle: &[u8],
    label: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match return_val {
        TypedVal::Bytes(hay) => {
            let found = needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle);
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
    }
}

fn check_status_eq(
    return_val: &TypedVal,
    fuel_consumed: u64,
    expected_status: u16,
    label: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match return_val {
        TypedVal::Bytes(env) => {
            let decoded = decode_response_envelope(env, fuel_consumed);
            if decoded.status != expected_status {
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
    }
}

fn check_http_assertion(
    assertion: &ScenarioAssert,
    http_log: &[SimHttpRequest],
    label: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match assertion {
        ScenarioAssert::HttpCalled { method, url } => {
            if !http_log
                .iter()
                .any(|r| r.method == *method && r.url == *url)
            {
                push_scenario_fail(
                    failures,
                    format!(
                        "{label} expected HTTP {method} {url:?} to be called (log: {http_log:?})"
                    ),
                );
                return false;
            }
            true
        }
        ScenarioAssert::HttpCalledWith { method, url, body } => {
            let matched = http_log
                .iter()
                .any(|r| r.method == *method && r.url == *url && r.body == *body);
            if !matched {
                push_scenario_fail(
                    failures,
                    format!(
                        "{label} expected HTTP {method} {url:?} to be called with {:?} (log: {http_log:?})",
                        String::from_utf8_lossy(body)
                    ),
                );
                return false;
            }
            true
        }
        ScenarioAssert::HttpNotCalled { method, url } => {
            if http_log
                .iter()
                .any(|r| r.method == *method && r.url == *url)
            {
                push_scenario_fail(
                    failures,
                    format!("{label} expected HTTP {method} {url:?} not to be called, but it was"),
                );
                return false;
            }
            true
        }
        _ => true,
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
