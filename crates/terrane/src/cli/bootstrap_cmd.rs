//! Self-hosted 3-stage fixed-point bootstrap (`terrane bootstrap [--check]`).
//!
//! Thin native mount/I/O driver invoking `plates/cli/.trn/bootstrap/cli.wasm::run_bootstrap`
//! (`cli/bootstrap/driver`), which drives all 12 compiler passes through Stage 1 → Stage 2 →
//! Stage 3 fixed-point convergence and 1-step `plates/cli` recompilation via `(host wasm.exec ...)`
//! and capability-confined `std/fs/file`.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, BOOTSTRAP_PASSES, OutputKind, RunConfig, WasmArg, run_wasm_args,
};

/// Least-privilege capability mask matching `plates/cli/_plate.trn.v.md` (`alloc | io | fs | http | smt | wasm`).
const BOOTSTRAP_CAP_MASK: u16 = 1 | 2 | 32 | 64 | 512 | 1024;

/// Self-compiles all 12 compiler passes in `compiler_dir` through 3 full stages via
/// `cli.wasm::run_bootstrap`, verifies `Stage 2 == Stage 3` fixed-point convergence, and either
/// checks bit-exact equality against the embedded seeds (`check_only`) or writes them to
/// `out_dir` + `plates/cli/.trn/bootstrap/cli.wasm`.
pub(crate) fn cmd_bootstrap(compiler_dir: &Path, out_dir: &Path, check_only: bool) -> Result<()> {
    if !check_only {
        fs::create_dir_all(out_dir)
            .with_context(|| format!("failed to create '{}'", out_dir.display()))?;
    }

    let mut fs_host_mounts = BTreeMap::new();
    fs_host_mounts.insert("compiler".to_owned(), compiler_dir.to_path_buf());
    if out_dir.exists() {
        fs_host_mounts.insert("out".to_owned(), out_dir.to_path_buf());
    }

    let plates_dir = Path::new("plates");
    let has_r0 = plates_dir.is_dir();
    if has_r0 {
        fs_host_mounts.insert("r0".to_owned(), plates_dir.to_path_buf());
    }
    let bootstrap_cli = compiler_dir == Path::new("plates/compiler/.trn")
        && plates_dir.join("cli/_plate.trn.v.md").is_file();

    let mut fs_files = BTreeMap::new();
    for (name, bytes) in BOOTSTRAP_PASSES {
        fs_files.insert(format!("seed/{name}.wasm"), bytes.to_vec());
    }
    fs_files.insert("seed/cli.wasm".to_owned(), BOOTSTRAP_CLI_WASM.to_vec());

    let cfg = RunConfig {
        fuel_limit: 50_000_000_000,
        wasm_exec_max_fuel: 8_000_000_000,
        fs_files,
        fs_host_mounts,
        fs_read_only: check_only,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(BOOTSTRAP_CAP_MASK),
        smt_offline: true,
        ..RunConfig::default()
    };

    let out_label = out_dir.display().to_string();
    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "run_bootstrap",
        &[
            WasmArg::Scalar(i64::from(check_only)),
            WasmArg::Scalar(i64::from(bootstrap_cli)),
            WasmArg::Scalar(i64::from(has_r0)),
            WasmArg::Bytes(out_label.as_bytes()),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::run_bootstrap failed")?;

    let raw = run
        .output_bytes
        .context("cli.wasm::run_bootstrap returned no bytes")?;
    let (&status, msg_bytes) = raw
        .split_first()
        .context("cli.wasm::run_bootstrap returned empty response")?;
    let msg = String::from_utf8_lossy(msg_bytes);
    if status != 0 {
        bail!("{msg}");
    }
    println!("{msg}");
    Ok(())
}
