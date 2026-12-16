//! Native Terrane Plate test runner (`<plate>/tests/*.trn.v.md` and `## Tests` suites).
//!
//! Discovers test specifications under `tests/` directories (excluded from production Plate
//! resolution, Merkle roots, API docs, and production `.wasm` binaries), auto-executes zero-arg
//! `-> bool` test exports, enforces optional `## Expect Failure` negative test contracts, and
//! reports structured per-spec results.

use crate::ir::Type;
use crate::spec::ast::{CaseValue, ExpectFailure, Scenario, Spec, TypedCallScenario};
use crate::spec::bindings::collect_ancestor_bindings;
use crate::spec::plate::{PLATE_FILENAME, resolve_spec_module_path};
use crate::spec::policy::apply_policy_ceiling;
use crate::spec::verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
use crate::spec::{parse_plate_manifest, parse_spec};
use crate::wasm::{TypedVal, parse_module};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Structured result of running a single Terrane test specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestSpecReport {
    /// Display path of the test `.trn.v.md` file.
    pub spec_path: String,
    /// Spec/module namespace declared in the `# <name>` heading.
    pub spec: String,
    /// `true` iff the test spec satisfied its positive or `## Expect Failure` contract.
    pub passed: bool,
    /// `true` when this spec asserts an expected verification failure (`## Expect Failure`).
    pub expected_failure: bool,
    /// Number of Z3 proof obligations discharged.
    pub obligations_proved: usize,
    /// Total Z3 proof obligations generated.
    pub obligations_total: usize,
    /// Number of test scenarios / assertions passed.
    pub scenarios_passed: usize,
    /// Peak Wasm instruction fuel observed across test scenarios.
    pub peak_fuel: u64,
    /// Peak linear-memory arena bytes observed across test scenarios.
    pub peak_arena_bytes: u32,
    /// Structured failures (empty when `passed == true`).
    pub failures: Vec<VerifyFailure>,
}

/// Aggregated report returned by [`run_test_suite`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestSuiteReport {
    /// `true` iff every executed test spec passed (and at least one matched).
    pub passed: bool,
    /// Number of test specs executed.
    pub specs_run: usize,
    /// Number of test specs that passed.
    pub specs_passed: usize,
    /// Total individual test scenarios/assertions passed across all specs.
    pub tests_passed: usize,
    /// Per-spec reports in deterministic path order.
    pub results: Vec<TestSpecReport>,
}

/// Discovers all `**/tests/*.trn.v.md` test specs under `root` (or `[root]` if `root` is a single file).
pub fn discover_test_specs(root: &Path) -> Result<Vec<PathBuf>> {
    if root.is_file() {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut out = Vec::new();
    if root.is_dir() {
        collect_tests_recursive(root, false, &mut out)?;
    }
    out.sort();
    Ok(out)
}

fn collect_tests_recursive(dir: &Path, in_tests_dir: bool, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("failed to read directory '{}'", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if matches!(
                name,
                ".git" | ".trn" | "target" | "site-dist" | "node_modules"
            ) {
                continue;
            }
            collect_tests_recursive(&path, in_tests_dir || name == "tests", out)?;
        } else if in_tests_dir && name.ends_with(".trn.v.md") && name != PLATE_FILENAME {
            out.push(path);
        }
    }
    Ok(())
}

fn infer_plate_search_roots(spec_path: &Path, extra_roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = extra_roots.to_vec();
    let abs = fs::canonicalize(spec_path).unwrap_or_else(|_| spec_path.to_path_buf());
    for anc in abs.ancestors().skip(1) {
        if anc.file_name().and_then(|n| n.to_str()) == Some("plates")
            && !roots.iter().any(|r| r == anc)
        {
            roots.push(anc.to_path_buf());
        }
        if anc.join(PLATE_FILENAME).is_file() {
            if !roots.iter().any(|r| r == anc) {
                roots.push(anc.to_path_buf());
            }
            if let Some(parent) = anc.parent()
                && !roots.iter().any(|r| r == parent)
            {
                roots.push(parent.to_path_buf());
            }
        }
    }
    roots
}

fn covered_callees(spec: &Spec) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for sc in &spec.scenarios {
        match sc {
            Scenario::AssertEq { callee, .. } => {
                set.insert(callee.clone());
            }
            Scenario::TypedCall(c) => {
                set.insert(c.callee.clone());
            }
            Scenario::Stateful(s) => {
                set.insert(s.owner.clone());
                for step in &s.steps {
                    set.insert(step.callee.clone());
                }
            }
            Scenario::StateMachine(sm) => {
                set.insert(sm.callee.clone());
            }
            Scenario::Simulate(sim) => {
                set.insert(sim.callee.clone());
            }
            Scenario::Property(p) => {
                set.insert(p.callee.clone());
            }
            Scenario::Sequence(seq) => {
                for step in &seq.steps {
                    set.insert(step.callee.clone());
                }
            }
            Scenario::AlgebraicProperty(_) | Scenario::Topology(_) => {}
        }
    }
    set
}

fn synthesize_auto_test_scenarios(spec: &mut Spec) {
    if spec.expect_failure.is_some() {
        return;
    }
    let covered = covered_callees(spec);
    for exp in &spec.exports {
        if exp.params.is_empty() && exp.ret == Type::Bool && !covered.contains(&exp.name) {
            spec.scenarios.push(Scenario::TypedCall(TypedCallScenario {
                callee: exp.name.clone(),
                label: Some(format!("test {}", exp.name)),
                args: Vec::new(),
                expected_return: Some(CaseValue::Val(TypedVal::Bool(true))),
                expected_stdout: None,
                seed: None,
            }));
        }
    }
}

fn evaluate_expected_failure(
    spec_path: &Path,
    spec_name: &str,
    exp: &ExpectFailure,
    report: &VerifyReport,
) -> TestSpecReport {
    let display = spec_path.display().to_string();
    if report.passed {
        return TestSpecReport {
            spec_path: display,
            spec: spec_name.to_owned(),
            passed: false,
            expected_failure: true,
            obligations_proved: report.obligations_proved,
            obligations_total: report.obligations_total,
            scenarios_passed: 0,
            peak_fuel: report.peak_fuel,
            peak_arena_bytes: report.peak_arena_bytes,
            failures: vec![VerifyFailure {
                stage: "test".to_owned(),
                message: format!(
                    "expected failure at stage '{}'{}, but verification passed",
                    exp.stage,
                    exp.contains
                        .as_deref()
                        .map_or_else(String::new, |c| format!(" containing '{c}'"))
                ),
                witness: None,
            }],
        };
    }

    let matched = report.failures.iter().any(|f| {
        f.stage.eq_ignore_ascii_case(&exp.stage)
            && exp
                .contains
                .as_deref()
                .is_none_or(|sub| f.message.contains(sub))
    });

    if matched {
        TestSpecReport {
            spec_path: display,
            spec: spec_name.to_owned(),
            passed: true,
            expected_failure: true,
            obligations_proved: report.obligations_proved,
            obligations_total: report.obligations_total,
            scenarios_passed: 1,
            peak_fuel: report.peak_fuel,
            peak_arena_bytes: report.peak_arena_bytes,
            failures: Vec::new(),
        }
    } else {
        let actual = report
            .failures
            .iter()
            .map(|f| format!("[{}] {}", f.stage, f.message))
            .collect::<Vec<_>>()
            .join("; ");
        TestSpecReport {
            spec_path: display,
            spec: spec_name.to_owned(),
            passed: false,
            expected_failure: true,
            obligations_proved: report.obligations_proved,
            obligations_total: report.obligations_total,
            scenarios_passed: 0,
            peak_fuel: report.peak_fuel,
            peak_arena_bytes: report.peak_arena_bytes,
            failures: vec![VerifyFailure {
                stage: "test".to_owned(),
                message: format!(
                    "expected failure at stage '{}'{}, got: {actual}",
                    exp.stage,
                    exp.contains
                        .as_deref()
                        .map_or_else(String::new, |c| format!(" containing '{c}'"))
                ),
                witness: None,
            }],
        }
    }
}

/// Runs a single Terrane test specification against its companion `.trn` implementation.
pub fn run_test_spec(spec_path: &Path, cfg: &VerifyConfig) -> Result<TestSpecReport> {
    let raw_spec = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read test spec '{}'", spec_path.display()))?;
    let mut spec = parse_spec(&raw_spec)
        .with_context(|| format!("failed to parse test spec '{}'", spec_path.display()))?;

    // Only apply a `_plate.trn.v.md` living directly inside the `tests/` directory itself
    // (never the production parent plate's capability ceiling, so `pure` plates can have
    // `alloc`-enabled test harnesses).
    if let Some(dir) = spec_path.parent() {
        let local_plate = dir.join(PLATE_FILENAME);
        if local_plate.is_file() {
            let psrc = fs::read_to_string(&local_plate)
                .with_context(|| format!("failed to read '{}'", local_plate.display()))?;
            let policy = parse_plate_manifest(&psrc)?;
            let pol_spec = Spec {
                name: policy.name,
                version: "v1".to_owned(),
                doc: None,
                capabilities: policy.capabilities,
                deps: Vec::new(),
                constants: std::collections::BTreeMap::new(),
                invariants: Vec::new(),
                exports: Vec::new(),
                budget: policy.budget,
                scenarios: Vec::new(),
                is_test_spec: false,
                is_interface: false,
                bindings: policy.bindings,
                expect_failure: None,
                routes: Vec::new(),
            };
            let (updated, pol_failures) =
                apply_policy_ceiling(&pol_spec, &local_plate.display().to_string(), &spec);
            spec = updated;
            if !pol_failures.is_empty() {
                return Ok(TestSpecReport {
                    spec_path: spec_path.display().to_string(),
                    spec: spec.name,
                    passed: false,
                    expected_failure: spec.expect_failure.is_some(),
                    obligations_proved: 0,
                    obligations_total: 0,
                    scenarios_passed: 0,
                    peak_fuel: 0,
                    peak_arena_bytes: 0,
                    failures: pol_failures,
                });
            }
        }
    }

    synthesize_auto_test_scenarios(&mut spec);
    collect_ancestor_bindings(spec_path, &mut spec.bindings);

    let mod_path = resolve_spec_module_path(spec_path);
    let mod_src = fs::read_to_string(&mod_path)
        .with_context(|| format!("failed to read test module '{}'", mod_path.display()))?;
    let module = parse_module(&mod_src)
        .with_context(|| format!("failed to parse test module '{}'", mod_path.display()))?;

    let mut effective_cfg = cfg.clone();
    effective_cfg.plate_search_roots = infer_plate_search_roots(spec_path, &cfg.plate_search_roots);
    if let Some(dir) = spec_path.parent()
        && !effective_cfg.plate_search_roots.iter().any(|r| r == dir)
    {
        effective_cfg.plate_search_roots.push(dir.to_path_buf());
    }

    let report = verify_module_against_spec(&spec, &module, &effective_cfg);
    if let Some(exp) = &spec.expect_failure {
        return Ok(evaluate_expected_failure(
            spec_path, &spec.name, exp, &report,
        ));
    }

    Ok(TestSpecReport {
        spec_path: spec_path.display().to_string(),
        spec: spec.name,
        passed: report.passed,
        expected_failure: false,
        obligations_proved: report.obligations_proved,
        obligations_total: report.obligations_total,
        scenarios_passed: report.scenarios_passed,
        peak_fuel: report.peak_fuel,
        peak_arena_bytes: report.peak_arena_bytes,
        failures: report.failures,
    })
}

/// Discovers and executes all Terrane test specifications under `root`, optionally filtered by
/// case-insensitive substring `filter`.
pub fn run_test_suite(
    root: &Path,
    filter: Option<&str>,
    cfg: &VerifyConfig,
) -> Result<TestSuiteReport> {
    let discovered = discover_test_specs(root)?;
    let filter_lc = filter.map(str::to_ascii_lowercase);
    let mut results = Vec::new();
    let mut specs_passed = 0usize;
    let mut tests_passed = 0usize;

    for path in discovered {
        if let Some(f) = &filter_lc {
            let path_lc = path.display().to_string().to_ascii_lowercase();
            let raw_match = path_lc.contains(f)
                || fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| s.lines().next().map(str::to_ascii_lowercase))
                    .is_some_and(|h| h.contains(f));
            if !raw_match {
                continue;
            }
        }
        let rep = run_test_spec(&path, cfg)?;
        if rep.passed {
            specs_passed += 1;
            tests_passed += rep.scenarios_passed;
        }
        results.push(rep);
    }

    let specs_run = results.len();
    let passed = specs_run > 0 && specs_passed == specs_run;
    Ok(TestSuiteReport {
        passed,
        specs_run,
        specs_passed,
        tests_passed,
        results,
    })
}
