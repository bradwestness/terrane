//! Canonical `verifiedmark-report/0.1` JSON serializer for `terrane verify --json`.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use terrane::spec::{DirectoryVerifyReport, VerifyFailure, VerifyReport};

fn normalize_vm_stage(raw: &str) -> &'static str {
    match raw {
        "parse" => "parse",
        "dependencies" => "dependencies",
        "check" | "interface" => "check",
        "capabilities" => "capabilities",
        "export" | "exports" | "routes" => "export",
        "proof" => "proof",
        "budget" => "budget",
        "scenario" => "scenario",
        "simulate" => "simulate",
        _ => "tool",
    }
}

fn to_vm_witness(stage: &str, raw: &BTreeMap<String, String>) -> Value {
    let kind = match stage {
        "simulate" => "simulate",
        "scenario" => "scenario",
        _ => "smt",
    };
    let mut obj = Map::new();
    obj.insert("kind".to_owned(), json!(kind));
    let mut inputs = Map::new();
    for (k, v) in raw {
        if k == "seed"
            && let Ok(n) = v.parse::<u64>()
        {
            obj.insert("seed".to_owned(), json!(n));
            continue;
        }
        inputs.insert(k.clone(), json!(v));
    }
    if !inputs.is_empty() {
        obj.insert("inputs".to_owned(), Value::Object(inputs));
    }
    Value::Object(obj)
}

fn to_vm_diagnostic(spec_name: &str, f: &VerifyFailure) -> Value {
    let stage = normalize_vm_stage(&f.stage);
    let mut diag = Map::new();
    diag.insert("stage".to_owned(), json!(stage));
    diag.insert("severity".to_owned(), json!("error"));
    if !spec_name.is_empty() {
        diag.insert("spec".to_owned(), json!(spec_name));
    }
    diag.insert(
        "message".to_owned(),
        json!(if f.message.is_empty() {
            "verification failed"
        } else {
            &f.message
        }),
    );
    if let Some(w) = &f.witness {
        diag.insert("witness".to_owned(), to_vm_witness(stage, w));
    }
    Value::Object(diag)
}

fn build_vm_envelope(
    passed: bool,
    stage: &str,
    message: &str,
    summary: Value,
    diagnostics: Vec<Value>,
    extensions: Value,
) -> Value {
    let top_witness = diagnostics.iter().find_map(|d| d.get("witness").cloned());
    let mut root = Map::new();
    root.insert(
        "schema_version".to_owned(),
        json!("verifiedmark-report/0.1"),
    );
    root.insert("profile".to_owned(), json!("verifiedmark-wasm/0.1"));
    root.insert(
        "tool".to_owned(),
        json!({ "name": "terrane", "version": env!("CARGO_PKG_VERSION") }),
    );
    root.insert("passed".to_owned(), json!(passed));
    root.insert("stage".to_owned(), json!(stage));
    root.insert("message".to_owned(), json!(message));
    if let Some(w) = top_witness {
        root.insert("witness".to_owned(), w);
    }
    root.insert("summary".to_owned(), summary);
    root.insert("diagnostics".to_owned(), Value::Array(diagnostics));
    root.insert("extensions".to_owned(), extensions);
    Value::Object(root)
}

pub(crate) fn format_parse_error_report(spec_name: &str, diag: &VerifyFailure) -> Value {
    build_vm_envelope(
        false,
        "parse",
        &diag.message,
        json!({ "specs_checked": 1, "proofs_proved": 0, "examples_checked": 0 }),
        vec![to_vm_diagnostic(spec_name, diag)],
        json!({ "spec": spec_name }),
    )
}

pub(crate) fn format_verifiedmark_report(r: &VerifyReport) -> Value {
    let mut diagnostics: Vec<Value> = r
        .failures
        .iter()
        .map(|f| to_vm_diagnostic(&r.spec, f))
        .collect();
    if !r.passed && diagnostics.is_empty() {
        diagnostics.push(to_vm_diagnostic(
            &r.spec,
            &VerifyFailure {
                stage: "tool".to_owned(),
                message: "spec verification failed".to_owned(),
                witness: None,
            },
        ));
    }
    let stage = if r.passed {
        "ok"
    } else {
        r.failures
            .first()
            .map_or("tool", |f| normalize_vm_stage(&f.stage))
    };
    let message = if r.passed {
        format!(
            "'{}' satisfies '{}' ({}/{} proofs, {} scenarios)",
            r.module, r.spec, r.obligations_proved, r.obligations_total, r.scenarios_passed
        )
    } else {
        r.failures.first().map_or_else(
            || format!("'{}' violated '{}'", r.module, r.spec),
            |f| f.message.clone(),
        )
    };
    build_vm_envelope(
        r.passed,
        stage,
        &message,
        json!({
            "specs_checked": 1,
            "proofs_proved": r.obligations_proved,
            "examples_checked": r.scenarios_passed,
        }),
        diagnostics,
        json!({
            "spec": r.spec,
            "module": r.module,
            "obligations_total": r.obligations_total,
            "extremal_probes_passed": r.extremal_probes_passed,
            "wasm_bytes": r.wasm_bytes,
            "peak_fuel": r.peak_fuel,
            "peak_arena_bytes": r.peak_arena_bytes,
        }),
    )
}

pub(crate) fn format_verifiedmark_dir_report(dr: &DirectoryVerifyReport) -> Value {
    let mut diagnostics = Vec::new();
    let mut proofs_proved = 0usize;
    let mut examples_checked = 0usize;
    for entry in &dr.results {
        proofs_proved += entry.report.obligations_proved;
        examples_checked += entry.report.scenarios_passed;
        for f in &entry.report.failures {
            diagnostics.push(to_vm_diagnostic(&entry.report.spec, f));
        }
    }
    if !dr.passed && diagnostics.is_empty() {
        diagnostics.push(to_vm_diagnostic(
            "",
            &VerifyFailure {
                stage: "tool".to_owned(),
                message: "directory spec verification failed".to_owned(),
                witness: None,
            },
        ));
    }
    let stage = if dr.passed {
        "ok".to_owned()
    } else {
        diagnostics
            .first()
            .and_then(|d| d.get("stage"))
            .and_then(Value::as_str)
            .unwrap_or("tool")
            .to_owned()
    };
    let ok_cnt = dr.results.iter().filter(|e| e.report.passed).count();
    let message = format!(
        "verified {ok_cnt}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    build_vm_envelope(
        dr.passed,
        &stage,
        &message,
        json!({
            "specs_checked": dr.specs_checked,
            "proofs_proved": proofs_proved,
            "examples_checked": examples_checked,
        }),
        diagnostics,
        json!({
            "policies_loaded": dr.policies_loaded,
            "results": dr.results,
        }),
    )
}
