//! Thin Wasmtime bridge over self-hosted `cli.wasm::format_verifiedmark_report_json`
//! (`plates/cli/workspace/vm_report.trn`).

use serde_json::json;
use terrane::spec::{DirectoryVerifyReport, VerifyFailure, VerifyReport};
use terrane::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes};

fn push_u32(out: &mut Vec<u8>, v: usize) {
    out.extend_from_slice(&u32::try_from(v).unwrap_or(u32::MAX).to_le_bytes());
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    push_u32(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

fn render_vm_json(
    passed: bool,
    message: &str,
    specs_checked: usize,
    proofs_proved: usize,
    examples_checked: usize,
    extensions_json: &str,
    diagnostics: &[(&str, &VerifyFailure)],
) -> String {
    let mut buf = Vec::with_capacity(512);
    buf.push(u8::from(passed));
    push_str(&mut buf, env!("CARGO_PKG_VERSION"));
    push_str(&mut buf, message);
    push_u32(&mut buf, specs_checked);
    push_u32(&mut buf, proofs_proved);
    push_u32(&mut buf, examples_checked);
    push_str(&mut buf, extensions_json);
    push_u32(&mut buf, diagnostics.len());
    for (spec_name, f) in diagnostics {
        push_str(&mut buf, &f.stage);
        push_str(&mut buf, spec_name);
        push_str(&mut buf, &f.message);
        if let Some(wit) = &f.witness {
            push_u32(&mut buf, wit.len());
            for (k, v) in wit {
                push_str(&mut buf, k);
                push_str(&mut buf, v);
            }
        } else {
            push_u32(&mut buf, 0);
        }
    }
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };
    run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "format_verifiedmark_report_json",
        &buf,
        &[],
        OutputKind::Bytes,
        &cfg,
    )
    .ok()
    .and_then(|r| r.output_bytes)
    .and_then(|b| String::from_utf8(b).ok())
    .unwrap_or_else(|| "{}".to_owned())
}

pub(crate) fn format_parse_error_report(spec_name: &str, diag: &VerifyFailure) -> String {
    let ext = json!({ "spec": spec_name }).to_string();
    render_vm_json(false, &diag.message, 1, 0, 0, &ext, &[(spec_name, diag)])
}

pub(crate) fn format_verifiedmark_report(r: &VerifyReport) -> String {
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
    let diags: Vec<(&str, &VerifyFailure)> =
        r.failures.iter().map(|f| (r.spec.as_str(), f)).collect();
    let ext = json!({
        "spec": r.spec,
        "module": r.module,
        "obligations_total": r.obligations_total,
        "extremal_probes_passed": r.extremal_probes_passed,
        "wasm_bytes": r.wasm_bytes,
        "peak_fuel": r.peak_fuel,
        "peak_arena_bytes": r.peak_arena_bytes,
    })
    .to_string();
    render_vm_json(
        r.passed,
        &message,
        1,
        r.obligations_proved,
        r.scenarios_passed,
        &ext,
        &diags,
    )
}

pub(crate) fn format_verifiedmark_dir_report(dr: &DirectoryVerifyReport) -> String {
    let mut proofs_proved = 0usize;
    let mut examples_checked = 0usize;
    let mut diags: Vec<(&str, &VerifyFailure)> = Vec::new();
    for entry in &dr.results {
        proofs_proved += entry.report.obligations_proved;
        examples_checked += entry.report.scenarios_passed;
        for f in &entry.report.failures {
            diags.push((entry.report.spec.as_str(), f));
        }
    }
    let ok_cnt = dr.results.iter().filter(|e| e.report.passed).count();
    let message = format!(
        "verified {ok_cnt}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    let ext = json!({
        "policies_loaded": dr.policies_loaded,
        "results": dr.results,
    })
    .to_string();
    render_vm_json(
        dr.passed,
        &message,
        dr.specs_checked,
        proofs_proved,
        examples_checked,
        &ext,
        &diags,
    )
}
