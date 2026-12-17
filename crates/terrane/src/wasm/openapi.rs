//! Self-hosted `OpenAPI` 3.1.0 & JSON Schema 2020-12 exporter backed by
//! `compiler/bootstrap/doc_emit.wasm::emit_openapi_json`.

use crate::wasm::seed_override::{PASS_DOC_EMIT, active_seed};
use crate::wasm::{
    OutputKind, RunConfig, RuntimeError, WasmArg, parse_markdown_spec_self_hosted, run_wasm_args,
};

/// Parses `.trn.v.md` source via `spec_parser.wasm` and emits its `OpenAPI` 3.1.0 JSON via
/// `doc_emit.wasm::emit_openapi_json` (empty string when the spec declares zero `## Routes`).
pub fn export_openapi_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    let parsed = parse_markdown_spec_self_hosted(spec_md)?.map_err(|e| {
        RuntimeError::Wasmtime(format!(
            "spec parse error at line {}: {}",
            e.line,
            e.describe()
        ))
    })?;
    let run = run_wasm_args(
        &active_seed(PASS_DOC_EMIT),
        "emit_openapi_json",
        &[
            WasmArg::Bytes(spec_md.as_bytes()),
            WasmArg::I64Buf(&parsed.raw_words),
        ],
        OutputKind::Bytes,
        &RunConfig {
            fuel_limit: 20_000_000,
            ..RunConfig::default()
        },
    )?;
    let bytes = run.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("doc_emit::emit_openapi_json returned no bytes".to_owned())
    })?;
    String::from_utf8(bytes).map_err(|e| {
        RuntimeError::Wasmtime(format!(
            "doc_emit::emit_openapi_json returned invalid UTF-8: {e}"
        ))
    })
}
