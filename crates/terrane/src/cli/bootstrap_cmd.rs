//! Self-hosted 3-stage fixed-point bootstrap (`terrane bootstrap [--check]`).
//!
//! Supports:
//! 1. **2-tier core-first compilation:** compiles the 5 core IR/codegen passes (`sexpr_lexer`,
//!    `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`) first in Round 1 so newly added
//!    IR features (such as `(elif ...)`) can be used by higher passes in the same bootstrap.
//! 2. **`std`-linked compiler passes:** automatically resolves and tree-shakes any Plate
//!    `## Dependencies` declared in a compiler pass's sibling `.trn.md` spec via
//!    [`resolve_linked_trn_source`].
//! 3. **1-step `plates/cli` bootstrap:** installs the freshly compiled Stage-3 compiler seeds
//!    via [`with_bootstrap_override`] before building `plates/cli/.trn/bootstrap/cli.wasm`,
//!    eliminating two-step rebuilds after `.trn.md` syntax or compiler updates.

use crate::cli::self_host_cmd::print_check_diagnostics;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use terrane::spec::resolve_linked_trn_source;
use terrane::wasm::{
    BOOTSTRAP_CHECKER_WASM, BOOTSTRAP_EMITTER_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM,
    BOOTSTRAP_PASSES, check_module_with_wasm, emit_module_with_wasm, with_bootstrap_override,
};

const CORE_PASS_COUNT: usize = 5;

/// Self-compiles all 11 compiler passes in `compiler_dir` through 3 full stages, verifies
/// `Stage 2 == Stage 3` fixed-point convergence, and either checks bit-exact equality against
/// the embedded seeds (`check_only`) or writes them to `out_dir` + `plates/cli/.trn/bootstrap/cli.wasm`.
pub(crate) fn cmd_bootstrap(compiler_dir: &Path, out_dir: &Path, check_only: bool) -> Result<()> {
    let mut sources: Vec<(&str, String)> = Vec::with_capacity(BOOTSTRAP_PASSES.len());
    for (name, _) in BOOTSTRAP_PASSES {
        let p = compiler_dir.join(format!("{name}.trn"));
        let src = resolve_linked_trn_source(&p)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("failed to load compiler pass '{}'", p.display()))?;
        sources.push((name, src));
    }

    // Round 1 (core passes 0..5): check & compile core compiler passes with embedded seeds so
    // any new IR features in `ir_checker`/`wasm_emit` are live before checking passes 5..11.
    let mut stage1_core: Vec<Vec<u8>> = Vec::with_capacity(CORE_PASS_COUNT);
    for (name, src) in &sources[..CORE_PASS_COUNT] {
        let p = compiler_dir.join(format!("{name}.trn"));
        let chk = check_module_with_wasm(
            BOOTSTRAP_LEXER_WASM,
            BOOTSTRAP_PARSER_WASM,
            BOOTSTRAP_CHECKER_WASM,
            src,
        )?;
        if !chk.ok {
            print_check_diagnostics(&p, &chk);
            bail!(
                "bootstrap checker rejected core compiler pass '{name}' ({} diagnostic(s))",
                chk.diag_count
            );
        }
        let emitted = emit_module_with_wasm(
            BOOTSTRAP_LEXER_WASM,
            BOOTSTRAP_PARSER_WASM,
            BOOTSTRAP_EMITTER_WASM,
            src,
        )
        .with_context(|| format!("round-1 self-compile failed for '{name}'"))?;
        stage1_core.push(emitted.wasm_bytes);
    }

    // Round 2: check & compile ALL 11 passes with freshly built Stage-1 core compiler.
    let mut stage2: Vec<Vec<u8>> = Vec::with_capacity(sources.len());
    for (name, src) in &sources {
        let p = compiler_dir.join(format!("{name}.trn"));
        let chk = check_module_with_wasm(&stage1_core[0], &stage1_core[1], &stage1_core[2], src)?;
        if !chk.ok {
            print_check_diagnostics(&p, &chk);
            bail!(
                "stage-1 checker rejected compiler pass '{name}' ({} diagnostic(s))",
                chk.diag_count
            );
        }
        let emitted = emit_module_with_wasm(&stage1_core[0], &stage1_core[1], &stage1_core[4], src)
            .with_context(|| format!("round-2 self-compile failed for '{name}'"))?;
        stage2.push(emitted.wasm_bytes);
    }

    // Round 3: compile ALL 11 passes with Stage-2 compiler -> must match Stage 2 bit-for-bit!
    for (idx, (name, src)) in sources.iter().enumerate() {
        let emitted = emit_module_with_wasm(&stage2[0], &stage2[1], &stage2[4], src)
            .with_context(|| format!("round-3 fixed-point compile failed for '{name}'"))?;
        if emitted.wasm_bytes != stage2[idx] {
            bail!(
                "fixed-point mismatch on '{name}': stage2={}B vs stage3={}B",
                stage2[idx].len(),
                emitted.wasm_bytes.len()
            );
        }
        if check_only && emitted.wasm_bytes.as_slice() != BOOTSTRAP_PASSES[idx].1 {
            bail!(
                "bootstrap seed drift on '{name}.wasm': embedded={}B vs fresh={}B (run `terrane bootstrap`)",
                BOOTSTRAP_PASSES[idx].1.len(),
                emitted.wasm_bytes.len()
            );
        }
    }

    if !check_only {
        fs::create_dir_all(out_dir)
            .with_context(|| format!("failed to create '{}'", out_dir.display()))?;
        for ((name, _), bytes) in BOOTSTRAP_PASSES.iter().zip(stage2.iter()) {
            let dest = out_dir.join(format!("{name}.wasm"));
            fs::write(&dest, bytes)
                .with_context(|| format!("failed to write '{}'", dest.display()))?;
        }
    }

    // Compile `plates/cli` using the freshly verified Stage-3 compiler seeds in memory!
    let cli_bytes_total =
        with_bootstrap_override(&stage2, || bootstrap_cli_seed(compiler_dir, check_only))?;
    let pass_count = BOOTSTRAP_PASSES.len();
    let total_bytes: usize = stage2.iter().map(Vec::len).sum();
    if check_only {
        println!(
            "bootstrap check ok: all {pass_count} passes match embedded seeds bit-for-bit ({total_bytes} bytes total; cli.wasm={cli_bytes_total}B)"
        );
    } else {
        println!(
            "bootstrap ok: wrote {pass_count} fixed-point verified passes to {} ({total_bytes} bytes total; cli.wasm={cli_bytes_total}B)",
            out_dir.display()
        );
    }
    Ok(())
}

fn bootstrap_cli_seed(compiler_dir: &Path, check_only: bool) -> Result<usize> {
    let cli_plate_dir = Path::new("plates/cli");
    if compiler_dir != Path::new("plates/compiler/.trn")
        || !cli_plate_dir.join("_plate.trn.md").is_file()
    {
        return Ok(0);
    }
    let built = terrane::spec::build_executable_plate(
        "cli",
        Path::new("plates"),
        &[Path::new("plates").to_path_buf()],
        None,
    )
    .map_err(anyhow::Error::msg)
    .context("failed to self-compile plates/cli")?;
    if check_only {
        if built.wasm_bytes.as_slice() != crate::cli::cli_bridge::BOOTSTRAP_CLI_WASM {
            bail!(
                "bootstrap seed drift on 'plates/cli/.trn/bootstrap/cli.wasm': embedded={}B vs fresh={}B (run `terrane bootstrap`)",
                crate::cli::cli_bridge::BOOTSTRAP_CLI_WASM.len(),
                built.wasm_bytes.len()
            );
        }
    } else {
        let cli_seed = cli_plate_dir.join(".trn/bootstrap/cli.wasm");
        if let Some(parent) = cli_seed.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&cli_seed, &built.wasm_bytes)
            .with_context(|| format!("failed to write '{}'", cli_seed.display()))?;
    }
    Ok(built.wasm_bytes.len())
}
