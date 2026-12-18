//! Self-hosted workspace path resolution, CSV integer argument parsing, and CLI summary
//! formatting backed by `plates/cli/.trn/bootstrap/cli.wasm` (`cli/workspace/paths`).

use anyhow::{Context, Result, bail};
use serde_json::json;
use terrane::ir::GraphSnapshot;
use terrane::smt::{ObligationStatus, ProofReport};
use terrane::spec::{DirectoryVerifyReport, VerifyFailure, VerifyReport};
use terrane::wasm::tlv::{TlvReader, TlvWriter};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, SelfHostCheckOutput, WasmArg, call_cli_bytes,
    run_wasm_args,
};

const WS_FUEL: u64 = 5_000_000;

fn call_ws_utf8(name: &str, args: &[WasmArg<'_>]) -> Result<String> {
    let raw = call_cli_bytes(name, args, WS_FUEL)?;
    String::from_utf8(raw).with_context(|| format!("cli.wasm::{name} emitted non-UTF-8"))
}

fn s_usize(v: usize) -> WasmArg<'static> {
    WasmArg::Scalar(i64::try_from(v).unwrap_or(0))
}

/// Parses comma-separated `i64` arguments via `cli.wasm::parse_i64_csv`.
pub(crate) fn parse_i64_csv_wasm(raw: &str) -> Result<Vec<i64>> {
    let cfg = RunConfig {
        fuel_limit: WS_FUEL,
        ..RunConfig::default()
    };
    let words = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "parse_i64_csv",
        &[WasmArg::Bytes(raw.as_bytes())],
        OutputKind::I64Buf,
        &cfg,
    )
    .context("cli.wasm::parse_i64_csv failed")?
    .output_i64s
    .ok_or_else(|| anyhow::anyhow!("cli.wasm::parse_i64_csv returned no buffer"))?;
    let status = *words.first().unwrap_or(&1);
    if status != 0 {
        let s = usize::try_from(*words.get(1).unwrap_or(&0)).unwrap_or(0);
        let l = usize::try_from(*words.get(2).unwrap_or(&0)).unwrap_or(0);
        let bad = raw
            .as_bytes()
            .get(s..s.saturating_add(l))
            .and_then(|b| std::str::from_utf8(b).ok())
            .unwrap_or(raw);
        bail!("invalid integer argument '{bad}'");
    }
    let count = usize::try_from(*words.get(1).unwrap_or(&0)).unwrap_or(0);
    Ok(words.into_iter().skip(2).take(count).collect())
}

/// Formats `terrane check` summary via `cli.wasm::format_check_summary`.
pub(crate) fn format_check_summary_wasm(
    fn_count: usize,
    effects: &str,
    contract_count: usize,
    checker_bytes: usize,
    fuel: u64,
    arena: u32,
) -> Result<String> {
    call_ws_utf8(
        "format_check_summary",
        &[
            s_usize(fn_count),
            WasmArg::Bytes(effects.as_bytes()),
            s_usize(contract_count),
            s_usize(checker_bytes),
            WasmArg::Scalar(i64::try_from(fuel).unwrap_or(0)),
            WasmArg::Scalar(i64::from(arena)),
        ],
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
        w.push_u32_str(d.code.code_str());
        w.push_u32(d.span.line);
        w.push_u32(d.span.col);
        w.push_u32_str(&d.message);
        w.push_u32_str(d.snippet.as_deref().unwrap_or(""));
    }
    call_ws_utf8("format_check_diagnostics", &[WasmArg::Bytes(&w.into_vec())])
}

/// Formats `terrane prove` summary, telemetry, and obligations via `cli.wasm::format_prove_report`.
pub(crate) fn format_prove_report_wasm(
    report: &ProofReport,
    vcgen_bytes: usize,
    fuel: u64,
    arena: u32,
) -> Result<String> {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u32_str(&report.module);
    w.push_u32(report.proved);
    w.push_u32(report.total);
    w.push_u32(vcgen_bytes);
    w.push_i64(i64::from_ne_bytes(fuel.to_ne_bytes()));
    w.push_u32(arena as usize);
    if let Some(tel) = &report.telemetry {
        w.push_u8(1);
        w.push_u32(usize::try_from(tel.pool_used).unwrap_or(usize::MAX));
        w.push_u32(usize::try_from(tel.pool_cap).unwrap_or(usize::MAX));
        w.push_u32(usize::from(tel.pool_pct));
        w.push_i64(i64::from_ne_bytes(tel.total_ms.to_ne_bytes()));
        w.push_u32(tel.per_fn.len());
        let shown = tel.per_fn.len().min(5);
        w.push_u32(shown);
        for f in tel.per_fn.iter().take(shown) {
            w.push_u32_str(&f.function);
            w.push_u32(f.proved);
            w.push_u32(f.obligations);
            w.push_i64(i64::from_ne_bytes(f.elapsed_ms.to_ne_bytes()));
            w.push_i64(i64::from_ne_bytes(f.max_obligation_ms.to_ne_bytes()));
        }
    } else {
        w.push_u8(0);
    }
    w.push_u32(report.obligations.len());
    for ob in &report.obligations {
        let st = match ob.status {
            ObligationStatus::Proved => 0,
            ObligationStatus::Counterexample => 1,
            ObligationStatus::Unknown => 2,
        };
        w.push_u8(st);
        w.push_u32_str(&ob.function);
        w.push_u32_str(&ob.kind);
        w.push_u32_str(&ob.description);
        let wit = ob
            .counterexample
            .as_ref()
            .map_or_else(String::new, |ce| format!("{ce:?}"));
        w.push_u32_str(&wit);
    }
    call_ws_utf8("format_prove_report", &[WasmArg::Bytes(&w.into_vec())])
}

/// Formats `terrane verify <dir>` (`mode = 0`) or `terrane plate verify` (`mode = 1`)
/// via `cli.wasm::format_verify_dir_report`, returning `(stdout, stderr)`.
pub(crate) fn format_verify_dir_report_wasm(
    mode: u8,
    report: &DirectoryVerifyReport,
    plate_name: &str,
    merkle16: &str,
) -> Result<(String, String)> {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u8(mode);
    w.push_u8(u8::from(report.passed));
    w.push_u32(report.specs_checked);
    w.push_u32(report.results.iter().filter(|r| r.report.passed).count());
    w.push_u32(report.policies_loaded);
    w.push_u32_str(plate_name);
    w.push_u32_str(merkle16);
    w.push_u32(report.results.len());
    for entry in &report.results {
        let r = &entry.report;
        w.push_u8(u8::from(r.passed));
        w.push_u32_str(&r.spec);
        w.push_u32_str(&r.module);
        w.push_u32(r.obligations_proved);
        w.push_u32(r.obligations_total);
        w.push_u32(r.scenarios_passed);
        w.push_u32(r.wasm_bytes.unwrap_or(0));
        w.push_u32(entry.applied_policies.len());
        w.push_u32(r.failures.len());
        for f in &r.failures {
            w.push_u32_str(&f.stage);
            w.push_u32_str(&f.message);
        }
    }
    let raw = call_cli_bytes(
        "format_verify_dir_report",
        &[WasmArg::Bytes(&w.into_vec())],
        50_000_000,
    )?;
    let mut r = TlvReader::new(&raw, "format_verify_dir_report");
    Ok((r.read_str()?, r.read_str()?))
}

/// Formats `terrane graph` output via `cli.wasm::format_graph_snapshot`.
pub(crate) fn format_graph_snapshot_wasm(snap: &GraphSnapshot) -> Result<String> {
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32_str(&snap.module);
    w.push_u32_str(&snap.root_hash.0);
    w.push_u32(snap.nodes.len());
    for n in &snap.nodes {
        w.push_u32_str(&n.hash.0);
        w.push_u32_str(&n.name);
        w.push_u32_str(&n.effects.join(","));
        w.push_u32(n.contract_count);
        w.push_u32_str(&format!("{:?}", n.callees));
    }
    call_ws_utf8("format_graph_snapshot", &[WasmArg::Bytes(&w.into_vec())])
}

/// Formats `terrane verify` summary via `cli.wasm::format_verify_summary`.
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
) -> Result<String> {
    call_ws_utf8(
        "format_verify_summary",
        &[
            WasmArg::Scalar(i64::from(passed)),
            WasmArg::Bytes(module.as_bytes()),
            WasmArg::Bytes(spec.as_bytes()),
            s_usize(proved),
            s_usize(total),
            s_usize(scenarios),
            s_usize(wasm_bytes),
            WasmArg::Scalar(i64::try_from(peak_fuel).unwrap_or(0)),
            WasmArg::Scalar(i64::from(peak_arena)),
        ],
    )
}

/// Formats `terrane doc` summary via `cli.wasm::format_doc_summary`.
pub(crate) fn format_doc_summary_wasm(
    modules: usize,
    plates: usize,
    functions: usize,
    out_dir: &str,
) -> Result<String> {
    call_ws_utf8(
        "format_doc_summary",
        &[
            s_usize(modules),
            s_usize(plates),
            s_usize(functions),
            WasmArg::Bytes(out_dir.as_bytes()),
        ],
    )
}

/// Formats `terrane plate inspect` multi-line output via `cli.wasm::format_plate_summary`.
pub(crate) fn format_plate_summary_wasm(
    name: &str,
    merkle: &str,
    perms: &str,
    entrypoint: &str,
    includes_csv: &str,
    members_nul: &str,
    member_count: usize,
) -> Result<String> {
    call_ws_utf8(
        "format_plate_summary",
        &[
            WasmArg::Bytes(name.as_bytes()),
            WasmArg::Bytes(merkle.as_bytes()),
            WasmArg::Bytes(perms.as_bytes()),
            WasmArg::Bytes(entrypoint.as_bytes()),
            WasmArg::Bytes(includes_csv.as_bytes()),
            WasmArg::Bytes(members_nul.as_bytes()),
            s_usize(member_count),
        ],
    )
}

fn render_vm_json(
    passed: bool,
    message: &str,
    specs: usize,
    proved: usize,
    examples: usize,
    ext_json: &str,
    diags: &[(&str, &VerifyFailure)],
) -> String {
    let mut w = TlvWriter::with_capacity(512);
    w.push_u8(u8::from(passed));
    w.push_u32_str(env!("CARGO_PKG_VERSION"));
    w.push_u32_str(message);
    w.push_u32(specs);
    w.push_u32(proved);
    w.push_u32(examples);
    w.push_u32_str(ext_json);
    w.push_u32(diags.len());
    for (spec_name, f) in diags {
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
    })
    .to_string();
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
    for entry in &dr.results {
        proved += entry.report.obligations_proved;
        examples += entry.report.scenarios_passed;
        for f in &entry.report.failures {
            diags.push((entry.report.spec.as_str(), f));
        }
    }
    let ok_cnt = dr.results.iter().filter(|e| e.report.passed).count();
    let msg = format!(
        "verified {ok_cnt}/{} spec(s) ({} policy file(s) applied)",
        dr.specs_checked, dr.policies_loaded
    );
    let ext = json!({ "policies_loaded": dr.policies_loaded, "results": dr.results }).to_string();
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
