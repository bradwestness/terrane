//! Embedded fixed-point self-hosted WebAssembly compiler seeds (`compiler/bootstrap/*.wasm`)
//! and high-level compilation / VC-generation entry points backed exclusively by Terrane's
//! own `.wasm` compiler passes (zero Stage-0 Rust compiler logic).

use crate::ir::sexpr::SExprError;
use crate::ir::{
    Function, Module, ParseError, format_module, parse_function_from_sexprs,
    parse_module_from_sexprs,
};
use crate::wasm::bridge::{
    OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_and_i64s,
    run_wasm_with_bytes_i64s_and_bytes, run_wasm_with_raw_bufs,
};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::seed_override::{
    PASS_CHECKER, PASS_DOC_EMIT, PASS_EMITTER, PASS_LEXER, PASS_ORCHESTRATOR, PASS_PARSER,
    PASS_PLATE_LINKER, PASS_SPEC_PARSER, PASS_VCGEN, active_seed,
};
use crate::wasm::self_host_check::{SelfHostCheckOutput, check_module_with_wasm};
use crate::wasm::self_host_emit::emit_module_with_wasm;
use crate::wasm::self_host_link::{
    SelfHostPolicyResult, SelfHostTreeShakeOutput, apply_policy_ceiling_with_wasm,
    check_module_caps_with_wasm, collect_module_callees_with_wasm, detect_plate_cycle_with_wasm,
    rewrite_dep_module_with_wasm, tree_shake_graph_with_wasm,
};
use crate::wasm::self_host_orch::SelfHostPipeline;
use crate::wasm::self_host_parse::{ParseRunOutput, parse_sexprs_with_wasm};
use crate::wasm::self_host_smt::{
    SelfHostVcOutput, SmtMode, generate_vcs_with_wasm, generate_vcs_with_wasm_mode,
};
use crate::wasm::self_host_spec::{
    SelfHostSpecError, SelfHostSpecOutput, parse_markdown_spec_with_wasm,
};
use std::collections::BTreeSet;
use thiserror::Error;

/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/sexpr_lexer.trn`.
pub const BOOTSTRAP_LEXER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/sexpr_lexer.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/sexpr_parser.trn`.
pub const BOOTSTRAP_PARSER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/sexpr_parser.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/ir_checker.trn`.
pub const BOOTSTRAP_CHECKER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/ir_checker.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/smt_vcgen.trn`.
pub const BOOTSTRAP_VCGEN_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/smt_vcgen.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/wasm_emit.trn`.
pub const BOOTSTRAP_EMITTER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/wasm_emit.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/spec_parser.trn`.
pub const BOOTSTRAP_SPEC_PARSER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/spec_parser.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/plate_linker.trn`.
pub const BOOTSTRAP_PLATE_LINKER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/plate_linker.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/orchestrator.trn`.
pub const BOOTSTRAP_ORCHESTRATOR_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/orchestrator.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/doc_emit.trn`.
pub const BOOTSTRAP_DOC_EMIT_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/doc_emit.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/spec_values.trn`.
pub const BOOTSTRAP_SPEC_VALUES_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/spec_values.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/spec_verify.trn`.
pub const BOOTSTRAP_SPEC_VERIFY_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/spec_verify.wasm");

/// Fixed-point bootstrap `.wasm` for `plates/cli/` (`cli/main` + `cli/argv` + `cli/mcp` + `cli/workspace` + `cli/doc`).
pub const BOOTSTRAP_CLI_WASM: &[u8] =
    include_bytes!("../../../../plates/cli/.trn/bootstrap/cli.wasm");

/// All 11 embedded fixed-point bootstrap passes in canonical pipeline order.
pub const BOOTSTRAP_PASSES: [(&str, &[u8]); 11] = [
    ("sexpr_lexer", BOOTSTRAP_LEXER_WASM),
    ("sexpr_parser", BOOTSTRAP_PARSER_WASM),
    ("ir_checker", BOOTSTRAP_CHECKER_WASM),
    ("smt_vcgen", BOOTSTRAP_VCGEN_WASM),
    ("wasm_emit", BOOTSTRAP_EMITTER_WASM),
    ("spec_parser", BOOTSTRAP_SPEC_PARSER_WASM),
    ("plate_linker", BOOTSTRAP_PLATE_LINKER_WASM),
    ("orchestrator", BOOTSTRAP_ORCHESTRATOR_WASM),
    ("doc_emit", BOOTSTRAP_DOC_EMIT_WASM),
    ("spec_values", BOOTSTRAP_SPEC_VALUES_WASM),
    ("spec_verify", BOOTSTRAP_SPEC_VERIFY_WASM),
];

/// Errors encountered during self-hosted WebAssembly emission or export filtering.
#[derive(Debug, Error)]
pub enum EmitError {
    /// Self-hosted compiler pipeline failed at runtime.
    #[error("self-hosted Wasm emission failed: {0}")]
    Runtime(#[from] RuntimeError),
    /// Emitted or export-filtered WebAssembly failed `wasmparser` validation.
    #[error("emitted WebAssembly failed validation: {0}")]
    ValidationFailed(String),
}

/// Errors encountered during self-hosted S-expression lexing/parsing and IR decoding.
#[derive(Debug, Error)]
pub enum ParseModuleError {
    /// Self-hosted `sexpr_lexer.wasm` / `sexpr_parser.wasm` runtime failure.
    #[error("self-hosted parser runtime error: {0}")]
    Runtime(#[from] RuntimeError),
    /// Syntax or structural IR parse error.
    #[error("{0}")]
    Parse(#[from] ParseError),
}

/// Parses raw S-expression trees using Terrane's embedded `sexpr_lexer.wasm` + `sexpr_parser.wasm`.
pub fn parse_sexprs(source: &str) -> Result<Result<ParseRunOutput, SExprError>, RuntimeError> {
    parse_sexprs_with_wasm(&active_seed(PASS_LEXER), &active_seed(PASS_PARSER), source)
}

/// Parses a complete Terrane `(module ...)` using `sexpr_lexer.wasm` + `sexpr_parser.wasm`.
pub fn parse_module(source: &str) -> Result<Module, ParseModuleError> {
    let parsed = parse_sexprs(source)?.map_err(ParseError::SExpr)?;
    Ok(parse_module_from_sexprs(&parsed.exprs)?)
}

/// Parses a single standalone Terrane `(fn ...)` using `sexpr_lexer.wasm` + `sexpr_parser.wasm`.
pub fn parse_function(source: &str) -> Result<Function, ParseModuleError> {
    let parsed = parse_sexprs(source)?.map_err(ParseError::SExpr)?;
    Ok(parse_function_from_sexprs(&parsed.exprs)?)
}

/// Parses a `.trn.md` spec, policy, or plate manifest using embedded `spec_parser.wasm`.
pub fn parse_markdown_spec_self_hosted(
    source: &str,
) -> Result<Result<SelfHostSpecOutput, SelfHostSpecError>, RuntimeError> {
    parse_markdown_spec_with_wasm(&active_seed(PASS_SPEC_PARSER), source)
}

/// Emits a `.wit` package + world string using embedded `orchestrator.wasm::emit_wit`.
pub fn emit_wit_self_hosted(spec_src: &[u8], spec_buf: &[i64]) -> Result<String, RuntimeError> {
    let run = run_wasm_with_bytes_and_i64s(
        &active_seed(PASS_ORCHESTRATOR),
        "emit_wit",
        spec_src,
        spec_buf,
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 5_000_000,
            ..RunConfig::default()
        },
    )?;
    let bytes = run.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("orchestrator::emit_wit returned no bytes".to_owned())
    })?;
    String::from_utf8(bytes).map_err(|e| {
        RuntimeError::Wasmtime(format!(
            "orchestrator::emit_wit returned invalid UTF-8: {e}"
        ))
    })
}

/// Parses `.trn.md` source via `spec_parser.wasm` and emits its `.wit` world via `orchestrator.wasm`.
pub fn export_wit_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    let parsed = parse_markdown_spec_self_hosted(spec_md)?.map_err(|e| {
        RuntimeError::Wasmtime(format!(
            "spec parse error at line {}: {}",
            e.line,
            e.describe()
        ))
    })?;
    emit_wit_self_hosted(spec_md.as_bytes(), &parsed.raw_words)
}

/// Lowers a `.trn.md` inline contract/property expression into a canonical Terrane prefix
/// S-expression via embedded `orchestrator.wasm::lower_inline_expr`.
pub fn lower_inline_expr_self_hosted(input: &str) -> Result<Result<String, String>, RuntimeError> {
    let run = run_wasm_with_bytes(
        &active_seed(PASS_ORCHESTRATOR),
        "lower_inline_expr",
        input.as_bytes(),
        &[],
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 5_000_000,
            ..RunConfig::default()
        },
    )?;
    let bytes = run.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("orchestrator::lower_inline_expr returned no bytes".to_owned())
    })?;
    if bytes.first() == Some(&0) {
        let msg = String::from_utf8_lossy(&bytes[1..]).into_owned();
        return Ok(Err(msg));
    }
    let sexpr = String::from_utf8(bytes).map_err(|e| {
        RuntimeError::Wasmtime(format!(
            "orchestrator::lower_inline_expr returned invalid UTF-8: {e}"
        ))
    })?;
    Ok(Ok(sexpr))
}

/// Emits the static `style.css` stylesheet for `terrane doc` via embedded `doc_emit.wasm`.
pub fn emit_doc_css_self_hosted() -> Result<String, RuntimeError> {
    let run = run_wasm_with_raw_bufs(
        &active_seed(PASS_DOC_EMIT),
        "emit_doc_css",
        &[],
        &[],
        &[],
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 2_000_000,
            ..RunConfig::default()
        },
    )?;
    decode_doc_utf8("emit_doc_css", run.output_bytes)
}

/// Renders the `terrane doc` `index.html` page from a TLV payload via embedded `doc_emit.wasm`.
pub fn render_doc_index_self_hosted(tlv: &[u8]) -> Result<String, RuntimeError> {
    let run = run_wasm_with_bytes(
        &active_seed(PASS_DOC_EMIT),
        "render_index_html",
        tlv,
        &[],
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        },
    )?;
    decode_doc_utf8("render_index_html", run.output_bytes)
}

/// Parses a `.trn.md` spec into the raw flat 6-word `spec_parser.wasm` buffer.
pub fn parse_markdown_spec_raw_self_hosted(input: &str) -> Result<Vec<i64>, RuntimeError> {
    run_wasm_with_bytes(
        &active_seed(PASS_SPEC_PARSER),
        "parse_spec_md",
        input.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        },
    )?
    .output_i64s
    .ok_or_else(|| RuntimeError::Wasmtime("spec_parser::parse_spec_md returned no buf".to_owned()))
}

/// Renders a `terrane doc` module page directly from raw `.trn.md` source bytes,
/// `spec_parser.wasm`'s output buffer (with effective policy header words `4..8`),
/// and a sidebar/policy metadata TLV stream via embedded `doc_emit.wasm`.
pub fn render_doc_module_from_spec_self_hosted(
    spec_src: &[u8],
    spec_buf: &[i64],
    meta_tlv: &[u8],
) -> Result<String, RuntimeError> {
    let run = run_wasm_with_bytes_i64s_and_bytes(
        &active_seed(PASS_DOC_EMIT),
        "render_module_from_spec",
        spec_src,
        spec_buf,
        meta_tlv,
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        },
    )?;
    decode_doc_utf8("render_module_from_spec", run.output_bytes)
}

fn decode_doc_utf8(fn_name: &str, bytes: Option<Vec<u8>>) -> Result<String, RuntimeError> {
    let raw = bytes
        .ok_or_else(|| RuntimeError::Wasmtime(format!("doc_emit::{fn_name} returned no bytes")))?;
    if raw.as_slice() == [0] {
        return Err(RuntimeError::Wasmtime(format!(
            "doc_emit::{fn_name} rejected malformed TLV or output buffer overflow"
        )));
    }
    String::from_utf8(raw).map_err(|e| {
        RuntimeError::Wasmtime(format!("doc_emit::{fn_name} returned invalid UTF-8: {e}"))
    })
}

/// Checks `module_eff_mask` against packed `cap_flags` using embedded `plate_linker.wasm`.
pub fn check_module_caps_self_hosted(
    cap_flags: i64,
    module_eff_mask: u16,
) -> Result<u16, RuntimeError> {
    check_module_caps_with_wasm(&active_seed(PASS_PLATE_LINKER), cap_flags, module_eff_mask)
}

/// Applies ancestor policy header onto child header using embedded `plate_linker.wasm`.
pub fn apply_policy_ceiling_self_hosted(
    policy_hdr: &[i64],
    child_hdr: &[i64],
) -> Result<SelfHostPolicyResult, RuntimeError> {
    apply_policy_ceiling_with_wasm(&active_seed(PASS_PLATE_LINKER), policy_hdr, child_hdr)
}

/// Detects whether a Plate include graph has a cycle using embedded `plate_linker.wasm`.
pub fn detect_plate_cycle_self_hosted(
    node_count: usize,
    edges: &[(usize, usize)],
) -> Result<bool, RuntimeError> {
    detect_plate_cycle_with_wasm(&active_seed(PASS_PLATE_LINKER), node_count, edges)
}

/// Runs capability-attenuated call-graph tree-shaking using embedded `plate_linker.wasm`.
pub fn tree_shake_graph_self_hosted(
    fn_count: usize,
    local_count: usize,
    fn_effs: &[u16],
    edges: &[(usize, usize, Option<u16>)],
) -> Result<SelfHostTreeShakeOutput, RuntimeError> {
    tree_shake_graph_with_wasm(
        &active_seed(PASS_PLATE_LINKER),
        fn_count,
        local_count,
        fn_effs,
        edges,
    )
}

/// Collects `(fn_name, callee_name)` pairs from `source` using embedded `plate_linker.wasm`.
pub fn collect_module_callees_self_hosted(
    source: &str,
) -> Result<Vec<(String, String)>, RuntimeError> {
    collect_module_callees_with_wasm(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_PLATE_LINKER),
        source,
    )
}

/// Rewrites a dependency `.trn` module under namespace `ns` using embedded `plate_linker.wasm`.
pub fn rewrite_dep_module_self_hosted(source: &str, ns: &str) -> Result<String, RuntimeError> {
    rewrite_dep_module_with_wasm(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_PLATE_LINKER),
        source,
        ns,
    )
}

/// Builds a [`SelfHostPipeline`] backed by the 8 embedded fixed-point bootstrap seeds.
#[must_use]
pub fn bootstrap_pipeline() -> SelfHostPipeline {
    SelfHostPipeline {
        lexer_wasm: active_seed(PASS_LEXER).into_owned(),
        parser_wasm: active_seed(PASS_PARSER).into_owned(),
        checker_wasm: active_seed(PASS_CHECKER).into_owned(),
        vcgen_wasm: active_seed(PASS_VCGEN).into_owned(),
        emitter_wasm: active_seed(PASS_EMITTER).into_owned(),
        spec_parser_wasm: active_seed(PASS_SPEC_PARSER).into_owned(),
        plate_linker_wasm: active_seed(PASS_PLATE_LINKER).into_owned(),
        orchestrator_wasm: active_seed(PASS_ORCHESTRATOR).into_owned(),
    }
}

/// Runs the embedded self-hosted 3-pass checker (`sexpr_lexer` → `sexpr_parser` → `ir_checker`).
pub fn check_source_self_hosted(source: &str) -> Result<SelfHostCheckOutput, RuntimeError> {
    check_module_with_wasm(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_CHECKER),
        source,
    )
}

/// Formats `module` canonically and runs the embedded self-hosted 3-pass checker.
pub fn check_module_self_hosted(module: &Module) -> Result<SelfHostCheckOutput, RuntimeError> {
    let source = format_module(module);
    check_source_self_hosted(&source)
}

/// Generates an SMT-LIB2 `;@@QUERY` bundle for `source` using the embedded `smt_vcgen.wasm` (default `Int` mode).
pub fn generate_vcs_for_source(source: &str) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_with_wasm(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_VCGEN),
        source,
    )
}

/// Generates an SMT-LIB2 `;@@QUERY` bundle for `source` under the requested [`SmtMode`].
pub fn generate_vcs_for_source_mode(
    source: &str,
    mode: SmtMode,
) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_with_wasm_mode(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_VCGEN),
        source,
        mode,
    )
}

/// Formats `module` canonically and generates its SMT-LIB2 `;@@QUERY` bundle via `smt_vcgen.wasm` (default `Int` mode).
pub fn generate_vcs_for_module(module: &Module) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_for_module_mode(module, SmtMode::Int)
}

/// Formats `module` canonically and generates its SMT-LIB2 `;@@QUERY` bundle under the requested [`SmtMode`].
pub fn generate_vcs_for_module_mode(
    module: &Module,
    mode: SmtMode,
) -> Result<SelfHostVcOutput, RuntimeError> {
    let source = format_module(module);
    generate_vcs_for_source_mode(&source, mode)
}

/// Compiles `module` into a validated `.wasm` binary using Terrane's embedded self-hosted
/// `wasm_emit.wasm` compiler, exporting every function in `module`.
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, EmitError> {
    emit_wasm_with_exports(module, None)
}

/// Compiles `module` into a validated `.wasm` binary using Terrane's embedded self-hosted
/// `wasm_emit.wasm` compiler.
///
/// When `public_exports` is `Some(allow)`, only function exports whose names appear in `allow`
/// remain in the WebAssembly Export Section (non-function exports such as `memory` and
/// `__arena_ptr` are always preserved).
pub fn emit_wasm_with_exports(
    module: &Module,
    public_exports: Option<&BTreeSet<String>>,
) -> Result<Vec<u8>, EmitError> {
    let source = format_module(module);
    let emitted = emit_module_with_wasm(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_EMITTER),
        &source,
    )?;
    match public_exports {
        None => Ok(emitted.wasm_bytes),
        Some(allowed) => filter_wasm_func_exports(&emitted.wasm_bytes, allowed),
    }
}

/// Filters function exports (kind `0x00`) in a WebAssembly 1.0 module's Export Section
/// (section ID `7`) via Terrane's self-hosted `compiler/bootstrap/plate_linker.wasm::filter_wasm_exports`,
/// preserving all non-function exports (`memory`, `__arena_ptr`, etc.).
fn filter_wasm_func_exports(
    wasm: &[u8],
    allowed_funcs: &BTreeSet<String>,
) -> Result<Vec<u8>, EmitError> {
    let mut allow_buf = Vec::new();
    for name in allowed_funcs {
        let mut nlen = u32::try_from(name.len()).map_err(|_| {
            EmitError::ValidationFailed("export name exceeds u32 length".to_owned())
        })?;
        loop {
            let mut b = (nlen & 0x7F) as u8;
            nlen >>= 7;
            if nlen != 0 {
                b |= 0x80;
            }
            allow_buf.push(b);
            if nlen == 0 {
                break;
            }
        }
        allow_buf.extend_from_slice(name.as_bytes());
    }
    let wasm_len = u32::try_from(wasm.len())
        .map_err(|_| EmitError::ValidationFailed("Wasm module exceeds u32 length".to_owned()))?;
    let allow_len = u32::try_from(allow_buf.len())
        .map_err(|_| EmitError::ValidationFailed("allowlist exceeds u32 length".to_owned()))?;
    let run = run_wasm_with_raw_bufs(
        &active_seed(PASS_PLATE_LINKER),
        "filter_wasm_exports",
        &[],
        &[(wasm, wasm_len), (&allow_buf, allow_len)],
        &[],
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        },
    )?;
    let out = run
        .output_bytes
        .filter(|b| !b.is_empty())
        .ok_or_else(|| EmitError::ValidationFailed("malformed WebAssembly binary".to_owned()))?;
    wasmparser::Validator::new()
        .validate_all(&out)
        .map_err(|e| EmitError::ValidationFailed(e.to_string()))?;
    Ok(out)
}
