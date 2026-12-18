//! Embedded fixed-point self-hosted WebAssembly compiler seeds (`compiler/bootstrap/*.wasm`)
//! and high-level compilation / VC-generation entry points backed exclusively by Terrane's
//! own `.wasm` compiler passes (zero Stage-0 Rust compiler logic).

use crate::ir::{
    Function, Module, ParseError, SExprError, decode_function_meta_tlv, decode_module_meta_tlv,
    format_module,
};
use crate::wasm::bridge::{WasmArg, call_cli_bytes};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::self_host_check::{
    SelfHostCheckOutput, check_complexity_with_wasm, check_module_with_wasm,
};
use crate::wasm::self_host_driver::{
    CompileVerifyOutcome, CompileVerifyRequest, run_compile_verify_self_hosted,
};
use crate::wasm::self_host_orch::SelfHostPipeline;
use crate::wasm::self_host_parse::{ParseSummary, parse_sexpr_summary_with_wasm};
use crate::wasm::self_host_smt::{
    SelfHostVcOutput, SmtMode, generate_vcs_with_wasm, generate_vcs_with_wasm_mode,
};
use std::borrow::Cow;
use std::cell::RefCell;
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
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/ir_opt.trn`.
pub const BOOTSTRAP_IR_OPT_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/ir_opt.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/cli/`.
pub const BOOTSTRAP_CLI_WASM: &[u8] =
    include_bytes!("../../../../plates/cli/.trn/bootstrap/cli.wasm");

/// All 12 embedded fixed-point bootstrap passes in canonical pipeline order.
pub const BOOTSTRAP_PASSES: [(&str, &[u8]); 12] = [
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
    ("ir_opt", BOOTSTRAP_IR_OPT_WASM),
];

pub(crate) const PASS_LEXER: usize = 0;
pub(crate) const PASS_PARSER: usize = 1;
pub(crate) const PASS_CHECKER: usize = 2;
pub(crate) const PASS_VCGEN: usize = 3;
pub(crate) const PASS_EMITTER: usize = 4;
pub(crate) const PASS_SPEC_PARSER: usize = 5;
pub(crate) const PASS_PLATE_LINKER: usize = 6;
pub(crate) const PASS_ORCHESTRATOR: usize = 7;
pub(crate) const PASS_SPEC_VERIFY: usize = 10;
pub(crate) const PASS_IR_OPT: usize = 11;

thread_local! {
    static ACTIVE_OVERRIDE: RefCell<Option<Vec<Vec<u8>>>> = const { RefCell::new(None) };
}

#[must_use]
pub(crate) fn active_seed(pass_idx: usize) -> Cow<'static, [u8]> {
    ACTIVE_OVERRIDE.with(|cell| {
        if let Some(ref seeds) = *cell.borrow()
            && let Some(bytes) = seeds.get(pass_idx)
        {
            return Cow::Owned(bytes.clone());
        }
        Cow::Borrowed(BOOTSTRAP_PASSES[pass_idx].1)
    })
}

struct OverrideGuard {
    prev: Option<Vec<Vec<u8>>>,
}

impl Drop for OverrideGuard {
    fn drop(&mut self) {
        ACTIVE_OVERRIDE.with(|cell| {
            *cell.borrow_mut() = self.prev.take();
        });
    }
}

/// Executes `f` with all `*_self_hosted` compiler calls on the current thread routed to `seeds`
/// (in [`BOOTSTRAP_PASSES`] order) instead of the compiled-in embedded `.wasm` bytes.
pub fn with_bootstrap_override<T>(seeds: &[Vec<u8>], f: impl FnOnce() -> T) -> T {
    let prev = ACTIVE_OVERRIDE.with(|cell| cell.borrow_mut().replace(seeds.to_vec()));
    let _guard = OverrideGuard { prev };
    f()
}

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

/// Parses raw S-expressions using Terrane's embedded `sexpr_lexer.wasm` + `sexpr_parser.wasm`.
pub fn parse_sexpr_summary(source: &str) -> Result<Result<ParseSummary, SExprError>, RuntimeError> {
    Ok(
        parse_sexpr_summary_with_wasm(&active_seed(PASS_LEXER), &active_seed(PASS_PARSER), source)?
            .map(|(s, _)| s),
    )
}

fn call_ir_meta(fn_name: &str, source: &str) -> Result<Vec<u8>, ParseModuleError> {
    if source.len() > 4_194_303 {
        return Err(ParseError::Syntax {
            line: 1,
            col: 1,
            message: "IR source exceeds 4 MiB parser limit".to_owned(),
        }
        .into());
    }
    Ok(call_cli_bytes(
        fn_name,
        &[WasmArg::Bytes(source.as_bytes())],
        1_000_000_000,
    )?)
}

/// Parses a complete Terrane `(module ...)` using self-hosted `cli.wasm::parse_module_meta`.
pub fn parse_module(source: &str) -> Result<Module, ParseModuleError> {
    Ok(decode_module_meta_tlv(&call_ir_meta(
        "parse_module_meta",
        source,
    )?)?)
}

/// Parses a single standalone Terrane `(fn ...)` using self-hosted `cli.wasm::parse_function_meta`.
pub fn parse_function(source: &str) -> Result<Function, ParseModuleError> {
    Ok(decode_function_meta_tlv(&call_ir_meta(
        "parse_function_meta",
        source,
    )?)?)
}

fn call_cli_spec_export(fn_name: &str, spec_md: &str) -> Result<String, RuntimeError> {
    let raw =
        crate::wasm::call_cli_bytes(fn_name, &[WasmArg::Bytes(spec_md.as_bytes())], 50_000_000)?;
    let payload = crate::wasm::tlv::split_status_frame(fn_name, &raw, 0, 1)?
        .map_err(RuntimeError::Wasmtime)?;
    String::from_utf8(payload.to_vec())
        .map_err(|e| RuntimeError::Wasmtime(format!("cli.wasm::{fn_name} invalid UTF-8: {e}")))
}

/// Parses `.trn.v.md` source and emits `OpenAPI` 3.1.0 JSON via `cli.wasm::export_openapi_md`
/// (empty string when the spec declares zero `## Routes`).
pub fn export_openapi_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    call_cli_spec_export("export_openapi_md", spec_md)
}

/// Parses `.trn.v.md` source and emits its `.wit` world via `cli.wasm::export_wit_md`.
pub fn export_wit_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    call_cli_spec_export("export_wit_md", spec_md)
}

/// Checks structural complexity & proof-cost ceilings on unlinked Terrane `source` using
/// embedded `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm::check_complexity`.
pub fn check_complexity_self_hosted(
    source: &str,
    limits: [i64; 5],
) -> Result<SelfHostCheckOutput, RuntimeError> {
    check_complexity_with_wasm(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_CHECKER),
        source,
        limits,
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

/// Compiles `module` into an optimized, validated `.wasm` binary using Terrane's embedded
/// self-hosted `ir_opt.wasm` → `wasm_emit.wasm` compiler, exporting every function in `module`.
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, EmitError> {
    emit_wasm_with_exports(module, None)
}

/// Compiles `module` into an optimized, validated `.wasm` binary using Terrane's embedded
/// self-hosted `ir_opt.wasm` → `wasm_emit.wasm` compiler.
///
/// When `public_exports` is `Some(allow)`, only function exports whose names appear in `allow`
/// remain in the WebAssembly Export Section (non-function exports such as `memory` and
/// `__arena_ptr` are always preserved).
pub fn emit_wasm_with_exports(
    module: &Module,
    public_exports: Option<&BTreeSet<String>>,
) -> Result<Vec<u8>, EmitError> {
    let source = format_module(module);
    let mut req = CompileVerifyRequest::new(&module.name, &source);
    req.do_emit = true;
    req.filter_exports = public_exports;
    let out = run_compile_verify_self_hosted(&req)?;
    if out.outcome == CompileVerifyOutcome::CheckFailed {
        let msgs: Vec<String> = out
            .check
            .diagnostics
            .iter()
            .map(|d| {
                format!(
                    "[{}] ({}:{}): {}",
                    d.code.code_str(),
                    d.span.line,
                    d.span.col,
                    d.message
                )
            })
            .collect();
        return Err(EmitError::ValidationFailed(msgs.join("; ")));
    }
    Ok(out.wasm_bytes)
}
