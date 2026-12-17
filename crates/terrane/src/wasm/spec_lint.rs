//! Portable `VerifiedMark` linter bridge backed by zero-import `compiler/bootstrap/spec_parser.wasm`.
//!
//! Invokes `spec_parser.wasm::lint_spec_md(src, core_only)` to validate any `VerifiedMark` Core v0.2
//! (`core_only = true`) or WebAssembly Profile (`verifiedmark-wasm/0.2`, `core_only = false`)
//! Markdown specification without running Stage-0 Markdown parsing or Z3.

use crate::wasm::seed_override::{PASS_SPEC_PARSER, active_seed};
use crate::wasm::{OutputKind, RunConfig, RuntimeError, SelfHostSpecError, run_wasm_with_bytes};

const HEADER_LEN: usize = 16;

/// Summary metrics emitted by `spec_parser.wasm::lint_spec_md` on a valid `VerifiedMark` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostLintSummary {
    /// Parsed `# <name>` module or manifest title.
    pub name: String,
    /// Number of exported function or test signatures (`### ...`).
    pub exports: usize,
    /// Number of executable scenarios (table rows, cases, scenarios, fuzz, simulate, mermaid).
    pub scenarios: usize,
    /// Number of contract clauses (`Given`, `When`, `Returns`).
    pub contracts: usize,
}

/// Lints `src` with an explicit `spec_parser.wasm` binary in Core-only (`core_only = true`) or
/// WebAssembly Profile (`core_only = false`) mode.
pub fn lint_markdown_spec_with_wasm(
    spec_parser_wasm: &[u8],
    src: &str,
    core_only: bool,
) -> Result<Result<SelfHostLintSummary, SelfHostSpecError>, RuntimeError> {
    let cfg = RunConfig {
        fuel_limit: 5_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        spec_parser_wasm,
        "lint_spec_md",
        src.as_bytes(),
        &[i64::from(core_only)],
        OutputKind::I64Buf,
        &cfg,
    )?;
    let words = run.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("spec_parser::lint_spec_md returned no i64 buffer".to_owned())
    })?;
    if words.len() < HEADER_LEN {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_parser::lint_spec_md returned truncated header ({} words)",
            words.len()
        )));
    }
    let status = words[0];
    if status != 0 {
        let line = usize::try_from(words[1]).unwrap_or(1);
        return Ok(Err(SelfHostSpecError { code: status, line }));
    }
    let ns = usize::try_from(words[2]).unwrap_or(0);
    let ne = usize::try_from(words[3]).unwrap_or(0);
    let name = src
        .as_bytes()
        .get(ns..ne)
        .and_then(|b| std::str::from_utf8(b).ok())
        .ok_or_else(|| {
            RuntimeError::Wasmtime(format!("invalid name span [{ns}..{ne}] from lint_spec_md"))
        })?
        .to_owned();
    Ok(Ok(SelfHostLintSummary {
        name,
        exports: usize::try_from(words[9]).unwrap_or(0),
        scenarios: usize::try_from(words[12]).unwrap_or(0),
        contracts: usize::try_from(words[14]).unwrap_or(0),
    }))
}

/// Lints `src` using the embedded zero-import `compiler/bootstrap/spec_parser.wasm` module.
pub fn lint_markdown_spec_self_hosted(
    src: &str,
    core_only: bool,
) -> Result<Result<SelfHostLintSummary, SelfHostSpecError>, RuntimeError> {
    lint_markdown_spec_with_wasm(&active_seed(PASS_SPEC_PARSER), src, core_only)
}
