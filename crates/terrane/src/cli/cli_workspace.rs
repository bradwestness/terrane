//! Concise CLI summary, diagnostic, and VerifiedMark 0.2 report formatting helpers.

use serde_json::json;
use std::fmt::Write as _;
use terrane::smt::{ObligationStatus, ProofReport};
use terrane::spec::{DirectoryVerifyReport, VerifyFailure, VerifyReport};

pub(crate) fn format_prove_report(
    report: &ProofReport,
    vcgen_bytes: usize,
    fuel: u64,
    arena: u32,
) -> String {
    let st = if report.proved == report.total {
        "ok"
    } else {
        "FAILED"
    };
    let mut out = format!(
        "self-hosted prove {st}: {} ({}/{} obligations proved; vcgen={vcgen_bytes}B, fuel={fuel}, arena={arena}B)\n",
        report.module, report.proved, report.total
    );
    if let Some(tel) = &report.telemetry {
        let _ = writeln!(
            out,
            "  telemetry: smt_pool={}/{} ({}%), z3_total={}ms ({} fn(s))",
            tel.pool_used,
            tel.pool_cap,
            tel.pool_pct,
            tel.total_ms,
            tel.per_fn.len()
        );
        for f in tel.per_fn.iter().take(5) {
            let _ = writeln!(
                out,
                "    fn {}: {}/{} proved ({}ms, max={}ms)",
                f.function, f.proved, f.obligations, f.elapsed_ms, f.max_obligation_ms
            );
        }
    }
    for ob in &report.obligations {
        let tag = match ob.status {
            ObligationStatus::Proved => "PROVED",
            ObligationStatus::Counterexample => "COUNTEREXAMPLE",
            ObligationStatus::Unknown => "UNKNOWN",
        };
        let _ = writeln!(
            out,
            "  [{tag}] {} ({}): {}",
            ob.function, ob.kind, ob.description
        );
        if let Some(ce) = &ob.counterexample {
            let _ = writeln!(out, "    counterexample: {ce:?}");
        }
    }
    out
}

pub(crate) fn print_verify_dir_report(
    mode: u8,
    report: &DirectoryVerifyReport,
    plate: &str,
    merkle16: &str,
) {
    let ok_cnt = report.results.iter().filter(|r| r.report.passed).count();
    for entry in &report.results {
        let r = &entry.report;
        let tag = if r.passed { "OK" } else { "FAILED" };
        println!(
            "  [{tag}] {} -> {} (proofs={}/{}, scenarios={}, wasm={}B, policies={})",
            r.spec,
            r.module,
            r.obligations_proved,
            r.obligations_total,
            r.scenarios_passed,
            r.wasm_bytes.unwrap_or(0),
            entry.applied_policies.len()
        );
        for f in &r.failures {
            eprintln!("    [{}] {}", f.stage, f.message);
        }
    }
    let st = if report.passed { "ok" } else { "FAILED" };
    if mode == 1 {
        println!(
            "plate verify {st}: {plate} ({ok_cnt}/{} spec(s) passed, blake3:{merkle16})",
            report.specs_checked
        );
    } else {
        println!(
            "verify dir {st}: {ok_cnt}/{} spec(s) passed ({} policy file(s) applied)",
            report.specs_checked, report.policies_loaded
        );
    }
}

fn render_vm_json(
    passed: bool,
    message: &str,
    specs: usize,
    proved: usize,
    examples: usize,
    extensions: &serde_json::Value,
    diags: &[(&str, &VerifyFailure)],
) -> String {
    let mut w = terrane::wasm::tlv::TlvWriter::with_capacity(512);
    w.push_u8(u8::from(passed));
    w.push_u32_str(env!("CARGO_PKG_VERSION"));
    w.push_u32_str(message);
    w.push_u32(specs);
    w.push_u32(proved);
    w.push_u32(examples);
    w.push_u32_str(&extensions.to_string());
    w.push_u32(diags.len());
    for (spec, f) in diags {
        w.push_u32_str(&f.stage);
        w.push_u32_str(spec);
        w.push_u32_str(&f.message);
        let wcnt = f
            .witness
            .as_ref()
            .map_or(0, std::collections::BTreeMap::len);
        w.push_u32(wcnt);
        if let Some(wit) = &f.witness {
            for (k, v) in wit {
                w.push_u32_str(k);
                w.push_u32_str(v);
            }
        }
    }
    let raw = terrane::wasm::call_cli_bytes(
        "format_verifiedmark_report_json",
        &[terrane::wasm::WasmArg::Bytes(&w.into_vec())],
        100_000_000,
    )
    .unwrap_or_else(|_| b"{}".to_vec());
    serde_json::from_slice::<serde_json::Value>(&raw)
        .and_then(|v| serde_json::to_string_pretty(&v))
        .unwrap_or_else(|_| String::from_utf8_lossy(&raw).into_owned())
}

pub(crate) fn format_parse_error_report(spec_name: &str, diag: &VerifyFailure) -> String {
    render_vm_json(
        false,
        &diag.message,
        1,
        0,
        0,
        &json!({ "spec": spec_name }),
        &[(spec_name, diag)],
    )
}

pub(crate) fn format_verifiedmark_report(r: &VerifyReport) -> String {
    let msg = if r.passed {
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
    let diags: Vec<(&str, &VerifyFailure)> =
        r.failures.iter().map(|f| (r.spec.as_str(), f)).collect();
    let ext = json!({
        "spec": r.spec, "module": r.module, "obligations_total": r.obligations_total,
        "extremal_probes_passed": r.extremal_probes_passed, "wasm_bytes": r.wasm_bytes,
        "peak_fuel": r.peak_fuel, "peak_arena_bytes": r.peak_arena_bytes,
        "proof_telemetry": r.proof_telemetry,
    });
    render_vm_json(
        r.passed,
        &msg,
        1,
        r.obligations_proved,
        r.scenarios_passed,
        &ext,
        &diags,
    )
}

pub(crate) fn format_verifiedmark_dir_report(dr: &DirectoryVerifyReport) -> String {
    let (mut proved, mut examples, mut diags) = (0usize, 0usize, Vec::new());
    for e in &dr.results {
        proved += e.report.obligations_proved;
        examples += e.report.scenarios_passed;
        for f in &e.report.failures {
            diags.push((e.report.spec.as_str(), f));
        }
    }
    let ok_cnt = dr.results.iter().filter(|e| e.report.passed).count();
    let msg = format!(
        "verified {ok_cnt}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    render_vm_json(
        dr.passed,
        &msg,
        dr.specs_checked,
        proved,
        examples,
        &json!({ "policies_loaded": dr.policies_loaded, "results": dr.results }),
        &diags,
    )
}
