//! Portable `VerifiedMark` linter and raw-word parser bridge backed by zero-import
//! `compiler/bootstrap/spec_parser.wasm`.
//!
//! Invokes `spec_parser.wasm::{lint_spec_md,parse_spec_md}` to validate any `VerifiedMark` Core
//! v0.2 (`core_only = true`) or WebAssembly Profile (`verifiedmark-wasm/0.2`, `core_only = false`)
//! Markdown specification without running Stage-0 Markdown parsing or Z3.

use crate::wasm::seed_override::{PASS_SPEC_PARSER, active_seed};
use crate::wasm::{OutputKind, RunConfig, RuntimeError, run_wasm_with_bytes};
use serde::{Deserialize, Serialize};

const HEADER_LEN: usize = 16;

/// Parse error reported by `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecError {
    /// Numeric error code (`1..=17`).
    pub code: i64,
    /// 1-based line number where parsing failed.
    pub line: usize,
}

impl SelfHostSpecError {
    /// Returns a concise human-readable description of this error code.
    #[must_use]
    pub fn describe(&self) -> &'static str {
        const MSGS: [&str; 17] = [
            "missing top-level '# <spec_name>' heading",
            "duplicate '# <spec_name>' heading",
            "invalid spec namespace",
            "unclosed fenced code block '```'",
            "duplicate or conflicting Permissions, Limits, Dependencies, Constants, Bindings, or Behavior/Interface/Tests section",
            "invalid or conflicting Permissions directive",
            "invalid, duplicate, or out-of-range/overflow Limits directive",
            "invalid export signature or reserved parameter name 'result'",
            "invalid or misplaced subsection heading",
            "invalid contract bullet or unsafe @file(...) fixture path",
            "invalid Examples Markdown table",
            "invalid Mermaid block (stateDiagram-v2, flowchart, or sequenceDiagram)",
            "invalid Constants bullet",
            "invalid Dependencies, Includes, Entrypoint, or Bindings bullet",
            "invalid Simulate section",
            "invalid Fuzz section",
            "spec record buffer capacity exceeded",
        ];
        usize::try_from(self.code.saturating_sub(1))
            .ok()
            .and_then(|idx| MSGS.get(idx).copied())
            .unwrap_or("spec parse error")
    }
}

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

/// Runs `spec_parser_wasm::parse_spec_md` and returns its flat 16-word header + 6-word record buffer.
pub fn parse_spec_words_with_wasm(
    spec_parser_wasm: &[u8],
    src: &str,
) -> Result<Result<Vec<i64>, SelfHostSpecError>, RuntimeError> {
    let cfg = RunConfig {
        fuel_limit: 5_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        spec_parser_wasm,
        "parse_spec_md",
        src.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &cfg,
    )?;
    let words = run
        .output_i64s
        .ok_or_else(|| RuntimeError::Wasmtime("spec_parser returned no i64 buffer".to_owned()))?;
    if words.len() < HEADER_LEN {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_parser returned truncated header ({} words)",
            words.len()
        )));
    }
    if words[0] != 0 {
        let line = usize::try_from(words[1]).unwrap_or(1);
        return Ok(Err(SelfHostSpecError {
            code: words[0],
            line,
        }));
    }
    Ok(Ok(words))
}

/// Runs the embedded `spec_parser.wasm::parse_spec_md` on `src`.
pub fn parse_spec_words_self_hosted(
    src: &str,
) -> Result<Result<Vec<i64>, SelfHostSpecError>, RuntimeError> {
    parse_spec_words_with_wasm(&active_seed(PASS_SPEC_PARSER), src)
}

/// Lints `src` using the embedded zero-import `compiler/bootstrap/spec_parser.wasm` module.
pub fn lint_markdown_spec_self_hosted(
    src: &str,
    core_only: bool,
) -> Result<Result<SelfHostLintSummary, SelfHostSpecError>, RuntimeError> {
    let cfg = RunConfig {
        fuel_limit: 5_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        &active_seed(PASS_SPEC_PARSER),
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
