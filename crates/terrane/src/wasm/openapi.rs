//! Self-hosted `OpenAPI` 3.1.0 & JSON Schema 2020-12 exporter backed by
//! `compiler/bootstrap/doc_emit.wasm::emit_openapi_json`.

use crate::wasm::seed_override::{PASS_DOC_EMIT, active_seed};
use crate::wasm::{
    OutputKind, RunConfig, RuntimeError, WasmArg, parse_markdown_spec_self_hosted, run_wasm_args,
};

/// Emits an `OpenAPI` 3.1.0 + JSON Schema 2020-12 JSON string from raw `.trn.v.md` bytes and
/// `spec_parser.wasm`'s flat 6-word record buffer (with effective policy header words `4..8`).
/// Returns an empty string when the spec declares zero `## Routes`.
pub fn emit_openapi_json_self_hosted(
    spec_src: &[u8],
    spec_buf: &[i64],
) -> Result<String, RuntimeError> {
    let run = run_wasm_args(
        &active_seed(PASS_DOC_EMIT),
        "emit_openapi_json",
        &[WasmArg::Bytes(spec_src), WasmArg::I64Buf(spec_buf)],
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

/// Parses `.trn.v.md` source via `spec_parser.wasm` and emits its `OpenAPI` 3.1.0 JSON via
/// `doc_emit.wasm::emit_openapi_json`.
pub fn export_openapi_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    let parsed = parse_markdown_spec_self_hosted(spec_md)?.map_err(|e| {
        RuntimeError::Wasmtime(format!(
            "spec parse error at line {}: {}",
            e.line,
            e.describe()
        ))
    })?;
    emit_openapi_json_self_hosted(spec_md.as_bytes(), &parsed.raw_words)
}
