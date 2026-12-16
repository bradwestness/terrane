//! Self-hosted workspace path resolution, CSV integer argument parsing, and CLI summary
//! formatting backed by `plates/cli/.trn/bootstrap/cli.wasm` (`cli/workspace/paths`).

use crate::cli::cli_bridge::BOOTSTRAP_CLI_WASM;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use terrane::wasm::{
    OutputKind, RunConfig, run_wasm_with_bytes, run_wasm_with_bytes_slices, run_wasm_with_raw_args,
};

fn ws_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 5_000_000,
        ..RunConfig::default()
    }
}

/// Maps `<dir>/<name>.trn.md` -> `<dir>/.trn/<name>.trn` via `cli.wasm::resolve_spec_module_path`.
pub(crate) fn resolve_spec_module_path_wasm(spec: &Path) -> PathBuf {
    let raw = spec.to_string_lossy();
    if let Ok(res) = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "resolve_spec_module_path",
        raw.as_bytes(),
        &[],
        OutputKind::Bytes,
        &ws_cfg(),
    ) && let Some(bytes) = res.output_bytes
        && let Ok(mapped) = String::from_utf8(bytes)
    {
        return PathBuf::from(mapped);
    }
    spec.to_path_buf()
}

/// Parses comma-separated `i64` arguments via `cli.wasm::parse_i64_csv`.
pub(crate) fn parse_i64_csv_wasm(raw: &str) -> Result<Vec<i64>> {
    let res = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "parse_i64_csv",
        raw.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &ws_cfg(),
    )
    .context("cli.wasm::parse_i64_csv failed")?;
    let words = res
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
    let res = run_wasm_with_raw_args(
        BOOTSTRAP_CLI_WASM,
        "format_check_summary",
        &[i64::try_from(fn_count).unwrap_or(0)],
        &[effects.as_bytes()],
        &[
            i64::try_from(contract_count).unwrap_or(0),
            i64::try_from(checker_bytes).unwrap_or(0),
            i64::try_from(fuel).unwrap_or(0),
            i64::from(arena),
        ],
        OutputKind::Bytes,
        &ws_cfg(),
    )?;
    decode_utf8(res.output_bytes, "format_check_summary")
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
    let res = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "format_prove_summary",
        &[module.as_bytes()],
        &[
            i64::try_from(proved).unwrap_or(0),
            i64::try_from(total).unwrap_or(0),
            i64::try_from(vcgen_bytes).unwrap_or(0),
            i64::try_from(fuel).unwrap_or(0),
            i64::from(arena),
        ],
        OutputKind::Bytes,
        &ws_cfg(),
    )?;
    decode_utf8(res.output_bytes, "format_prove_summary")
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
    let res = run_wasm_with_raw_args(
        BOOTSTRAP_CLI_WASM,
        "format_verify_summary",
        &[i64::from(passed)],
        &[module.as_bytes(), spec.as_bytes()],
        &[
            i64::try_from(proved).unwrap_or(0),
            i64::try_from(total).unwrap_or(0),
            i64::try_from(scenarios).unwrap_or(0),
            i64::try_from(wasm_bytes).unwrap_or(0),
            i64::try_from(peak_fuel).unwrap_or(0),
            i64::from(peak_arena),
        ],
        OutputKind::Bytes,
        &ws_cfg(),
    )?;
    decode_utf8(res.output_bytes, "format_verify_summary")
}

/// Formats `terrane doc` summary via `cli.wasm::format_doc_summary`.
pub(crate) fn format_doc_summary_wasm(
    modules: usize,
    plates: usize,
    functions: usize,
    out_dir: &str,
) -> Result<String> {
    let res = run_wasm_with_raw_args(
        BOOTSTRAP_CLI_WASM,
        "format_doc_summary",
        &[
            i64::try_from(modules).unwrap_or(0),
            i64::try_from(plates).unwrap_or(0),
            i64::try_from(functions).unwrap_or(0),
        ],
        &[out_dir.as_bytes()],
        &[],
        OutputKind::Bytes,
        &ws_cfg(),
    )?;
    decode_utf8(res.output_bytes, "format_doc_summary")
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
    let res = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "format_plate_summary",
        &[
            name.as_bytes(),
            merkle.as_bytes(),
            perms.as_bytes(),
            entrypoint.as_bytes(),
            includes_csv.as_bytes(),
            members_nul.as_bytes(),
        ],
        &[i64::try_from(member_count).unwrap_or(0)],
        OutputKind::Bytes,
        &ws_cfg(),
    )?;
    decode_utf8(res.output_bytes, "format_plate_summary")
}

fn decode_utf8(bytes: Option<Vec<u8>>, name: &str) -> Result<String> {
    let raw = bytes.ok_or_else(|| anyhow::anyhow!("cli.wasm::{name} returned no bytes"))?;
    String::from_utf8(raw).with_context(|| format!("cli.wasm::{name} emitted non-UTF-8"))
}
