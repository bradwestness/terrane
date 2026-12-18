//! Concise CLI summary, diagnostic, and VerifiedMark 0.2 report formatting helpers.

use anyhow::Result;
use serde_json::json;
use std::fmt::Write as _;
use terrane::ir::GraphSnapshot;
use terrane::smt::{ObligationStatus, ProofReport};
use terrane::spec::{DirectoryVerifyReport, VerifyFailure, VerifyReport};
use terrane::wasm::SelfHostCheckOutput;

pub(crate) fn parse_i64_csv_wasm(raw: &str) -> Result<Vec<i64>> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<i64>()
                .map_err(|_| anyhow::anyhow!("invalid integer argument '{s}'"))
        })
        .collect()
}

pub(crate) fn format_check_summary_wasm(
    fn_count: usize,
    effects: &str,
    contract_count: usize,
    checker_bytes: usize,
    fuel: u64,
    arena: u32,
) -> String {
    let eff = if effects.is_empty() { "pure" } else { effects };
    format!(
        "self-hosted check ok: {fn_count} function(s), effects=[{eff}], contracts={contract_count} (checker={checker_bytes}B, fuel={fuel}, arena={arena}B)"
    )
}

/// Formats checker diagnostics via `cli.wasm::format_check_diagnostics`.
pub(crate) fn format_check_diagnostics_wasm(
    file: &str,
    report: &SelfHostCheckOutput,
) -> Result<String> {
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32_str(file);
    w.push_u32(report.diagnostics.len());
    for d in &report.diagnostics {
        let _ = writeln!(
            out,
            "[{}] ({}:{}:{}): {}",
            d.code.code_str(),
            file,
            d.span.line,
            d.span.col,
            d.message
        );
        if let Some(snip) = &d.snippet
            && !snip.is_empty()
        {
            let _ = writeln!(out, "{snip}");
        }
    }
    out
}

pub(crate) fn format_prove_report_wasm(
    report: &ProofReport,
    vcgen_bytes: usize,
    fuel: u64,
    arena: u32,
) -> String {
    let status = if report.proved == report.total {
        "ok"
    } else {
        "FAILED"
    };
    let mut out = format!(
        "self-hosted prove {status}: {} ({}/{} obligations proved; vcgen={vcgen_bytes}B, fuel={fuel}, arena={arena}B)\n",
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

pub(crate) fn format_verify_dir_report_wasm(
    mode: u8,
    report: &DirectoryVerifyReport,
    plate_name: &str,
    merkle16: &str,
) -> (String, String) {
    let (mut stdout, mut stderr) = (String::new(), String::new());
    let ok_cnt = report.results.iter().filter(|r| r.report.passed).count();
    for entry in &report.results {
        let r = &entry.report;
        let tag = if r.passed { "OK" } else { "FAILED" };
        let _ = writeln!(
            stdout,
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
            let _ = writeln!(stderr, "    [{}] {}", f.stage, f.message);
        }
    }
    let st = if report.passed { "ok" } else { "FAILED" };
    if mode == 1 {
        let _ = writeln!(
            stdout,
            "plate verify {st}: {plate_name} ({ok_cnt}/{} spec(s) passed, blake3:{merkle16})",
            report.specs_checked
        );
    } else {
        let _ = writeln!(
            stdout,
            "verify dir {st}: {ok_cnt}/{} spec(s) passed ({} policy file(s) applied)",
            report.specs_checked, report.policies_loaded
        );
    }
    (stdout, stderr)
}

/// Formats `terrane graph` output via `cli.wasm::format_graph_snapshot`.
pub(crate) fn format_graph_snapshot_wasm(snap: &GraphSnapshot) -> Result<String> {
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32_str(&snap.module);
    w.push_u32_str(&snap.root_hash.0);
    w.push_u32(snap.nodes.len());
    for n in &snap.nodes {
        let h = &n.hash.0[..n.hash.0.len().min(12)];
        let _ = writeln!(
            out,
            "  {h}  {}  eff=[{}]  contracts={}  callees={:?}",
            n.name,
            n.effects.join(","),
            n.contract_count,
            n.callees
        );
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn format_verify_summary_wasm(
    passed: bool,
    module: &str,
    spec: &str,
    proved: usize,
    total: usize,
    scenarios: usize,
    wasm_bytes: usize,
    peak_fuel: u64,
    peak_arena: u32,
) -> String {
    if passed {
        format!(
            "verify ok: '{module}' satisfies spec '{spec}' (proofs={proved}/{total}, scenarios={scenarios}, wasm={wasm_bytes}B, peak_fuel={peak_fuel}, peak_arena={peak_arena}B)"
        )
    } else {
        format!("verify FAILED: '{module}' violated spec '{spec}'")
    }
}


pub(crate) fn format_plate_summary_wasm(
    name: &str,
    merkle: &str,
    perms: &str,
    entrypoint: &str,
    includes_csv: &str,
    members_nul: &str,
    member_count: usize,
) -> String {
    let mut out = format!("plate: {name}\nmerkle: blake3:{merkle}\npermissions: {perms}\n");
    if !entrypoint.is_empty() {
        let _ = writeln!(out, "entrypoint: {entrypoint}");
    }
    if !includes_csv.is_empty() {
        let _ = writeln!(out, "includes: {includes_csv}");
    }
    let _ = writeln!(out, "members ({member_count}):");
    for m in members_nul.split('\0').filter(|s| !s.is_empty()) {
        let _ = writeln!(out, "  - {m}");
    }
    out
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
    let ext = json!({ "spec": spec_name }).to_string();
    render_vm_json(false, &diag.message, 1, 0, 0, &ext, &[(spec_name, diag)])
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
        &ext,
        &diags,
    )
}
