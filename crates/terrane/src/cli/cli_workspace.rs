//! Self-hosted workspace path resolution, CSV integer argument parsing, and CLI summary
//! formatting backed by `plates/cli/.trn/bootstrap/cli.wasm` (`cli/workspace/paths`).

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, call_cli_bytes, run_wasm_args,
};

const WS_FUEL: u64 = 5_000_000;

fn call_ws_utf8(name: &str, args: &[WasmArg<'_>]) -> Result<String> {
    let raw = call_cli_bytes(name, args, WS_FUEL)?;
    String::from_utf8(raw).with_context(|| format!("cli.wasm::{name} emitted non-UTF-8"))
}

fn s_usize(v: usize) -> WasmArg<'static> {
    WasmArg::Scalar(i64::try_from(v).unwrap_or(0))
}

/// Maps `<dir>/<name>.trn.v.md` -> `<dir>/.trn/<name>.trn` via `cli.wasm::resolve_spec_module_path`.
pub(crate) fn resolve_spec_module_path_wasm(spec: &Path) -> PathBuf {
    let raw = spec.to_string_lossy();
    call_ws_utf8(
        "resolve_spec_module_path",
        &[WasmArg::Bytes(raw.as_bytes())],
    )
    .map_or_else(|_| spec.to_path_buf(), PathBuf::from)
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

/// Formats `terrane prove` summary via `cli.wasm::format_prove_summary`.
pub(crate) fn format_prove_summary_wasm(
    module: &str,
    proved: usize,
    total: usize,
    vcgen_bytes: usize,
    fuel: u64,
    arena: u32,
) -> Result<String> {
    call_ws_utf8(
        "format_prove_summary",
        &[
            WasmArg::Bytes(module.as_bytes()),
            s_usize(proved),
            s_usize(total),
            s_usize(vcgen_bytes),
            WasmArg::Scalar(i64::try_from(fuel).unwrap_or(0)),
            WasmArg::Scalar(i64::from(arena)),
        ],
    )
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
