//! Thin Wasmtime bridge over self-hosted `cli.wasm::format_verifiedmark_report_json`
//! (`plates/cli/workspace/vm_report.trn`).

use serde_json::json;
use terrane::spec::{DirectoryVerifyReport, VerifyFailure, VerifyReport};
use terrane::wasm::tlv::TlvWriter;
use terrane::wasm::{WasmArg, call_cli_bytes};

fn render_vm_json(
    passed: bool,
    message: &str,
    specs_checked: usize,
    proofs_proved: usize,
    examples_checked: usize,
    extensions_json: &str,
    diagnostics: &[(&str, &VerifyFailure)],
) -> String {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u8(u8::from(passed));
    w.push_u32_str(env!("CARGO_PKG_VERSION"));
    w.push_u32_str(message);
    w.push_u32(specs_checked);
    w.push_u32(proofs_proved);
    w.push_u32(examples_checked);
    w.push_u32_str(extensions_json);
    w.push_u32(diagnostics.len());
    for (spec_name, f) in diagnostics {
        w.push_u32_str(&f.stage);
        w.push_u32_str(spec_name);
        w.push_u32_str(&f.message);
        if let Some(wit) = &f.witness {
            w.push_u32(wit.len());
            for (k, v) in wit {
                w.push_u32_str(k);
                w.push_u32_str(v);
            }
        } else {
            w.push_u32(0);
        }
    }
    call_cli_bytes(
        "format_verifiedmark_report_json",
        &[WasmArg::Bytes(&w.into_vec())],
        50_000_000,
    )
    .ok()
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
        "proof_telemetry": r.proof_telemetry,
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
