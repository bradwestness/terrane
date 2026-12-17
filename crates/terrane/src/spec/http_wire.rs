//! Thin native TCP & Wasmtime bridge over self-hosted `cli.wasm::http_*` codecs
//! (`plates/cli/http/wire.trn`).

use crate::ir::Type;
use crate::spec::ast::Spec;
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes, run_wasm_with_bytes_slices,
    run_wasm_with_raw_args,
};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

const MAX_HEADER_BYTES: usize = 16 * 1024;

fn wire_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    }
}

fn call_wire_bytes(func: &str, input: &[u8]) -> Result<Vec<u8>, String> {
    run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        func,
        input,
        &[],
        OutputKind::Bytes,
        &wire_cfg(),
    )
    .map_err(|e| format!("cli.wasm::{func} failed: {e}"))?
    .output_bytes
    .ok_or_else(|| format!("cli.wasm::{func} returned no bytes"))
}

/// Decoded HTTP response returned by [`crate::spec::HttpPlateServer::dispatch_virtual`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code (`100..=599`).
    pub status: u16,
    /// `Content-Type` header value.
    pub content_type: String,
    /// Optional custom response headers decoded from the `std/http/server` envelope trailer.
    pub headers: Vec<(String, String)>,
    /// Raw response body bytes.
    pub body: Vec<u8>,
    /// Optional `Allow` header (set on `405 Method Not Allowed`).
    pub allow: Option<String>,
    /// Exact Wasm instruction fuel consumed while handling this request.
    pub fuel_consumed: u64,
}

/// Statically validates all `## Routes` bindings in `spec` against `spec.exports`
/// via `cli.wasm::http_validate_routes`.
pub fn validate_routes(spec: &Spec, failures: &mut Vec<VerifyFailure>) {
    if spec.routes.is_empty() {
        return;
    }
    let mut w = TlvWriter::with_capacity(512);
    w.push_u32(spec.exports.len());
    for exp in &spec.exports {
        w.push_u32_str(&exp.name);
        w.push_u8(u8::from(exp.ret == Type::Bytes));
        w.push_u32_str(&exp.ret.to_string());
        w.push_u32(exp.params.len());
        for p in &exp.params {
            w.push_u32_str(&p.name);
            let kind = match p.ty {
                Type::Bytes => 1u8,
                Type::I64 => 2u8,
                _ => 0u8,
            };
            w.push_u8(kind);
            w.push_u32_str(&p.ty.to_string());
        }
    }
    w.push_u32(spec.routes.len());
    for r in &spec.routes {
        w.push_u32_str(&r.method);
        w.push_u32_str(&r.path);
        w.push_u32_str(&r.handler);
    }
    let Ok(out) = call_wire_bytes("http_validate_routes", &w.into_vec()) else {
        return;
    };
    let mut r = TlvReader::new(&out, "http_validate_routes");
    if let Ok(cnt) = r.read_u32() {
        for _ in 0..cnt {
            if let Ok(message) = r.read_str() {
                failures.push(VerifyFailure::new("routes", message));
            }
        }
    }
}

pub(crate) struct ParsedHttpRequest {
    pub(crate) method: String,
    pub(crate) target: String,
    pub(crate) headers: Vec<u8>,
    pub(crate) body: Vec<u8>,
}

pub(crate) fn read_http_request(
    stream: TcpStream,
) -> std::result::Result<ParsedHttpRequest, (u16, String)> {
    let mut reader = BufReader::new(stream);
    let mut head_buf = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = reader
            .read_until(b'\n', &mut line)
            .map_err(|_| (400, "failed to read request".to_owned()))?;
        if head_buf.len().saturating_add(n) > MAX_HEADER_BYTES {
            return Err((431, "request headers too large".to_owned()));
        }
        head_buf.extend_from_slice(&line);
        if n == 0 || line == b"\r\n" || line == b"\n" {
            break;
        }
    }
    let raw = call_wire_bytes("http_parse_request_head", &head_buf).map_err(|e| (400, e))?;
    let mut r = TlvReader::new(&raw, "http_parse_request_head");
    let status_tag = r.read_u8().map_err(|e| (400, e.to_string()))?;
    if status_tag != 0 {
        let code = u16::try_from(r.read_u16().unwrap_or(400)).unwrap_or(400);
        let msg = r.read_str().unwrap_or_else(|_| "bad request".to_owned());
        return Err((code, msg));
    }
    let method = r.read_str().map_err(|e| (400, e.to_string()))?;
    let target = r.read_str().map_err(|e| (400, e.to_string()))?;
    let content_len = r.read_u32().map_err(|e| (400, e.to_string()))?;
    let headers = r.read_bytes().map_err(|e| (400, e.to_string()))?;
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| (400, "truncated request body".to_owned()))?;
    }
    Ok(ParsedHttpRequest {
        method,
        target,
        headers,
        body,
    })
}

pub(crate) fn write_http_response(
    stream: &mut TcpStream,
    resp: &HttpResponse,
) -> std::io::Result<()> {
    let mut hw = TlvWriter::with_capacity(64);
    hw.push_u32(resp.headers.len());
    for (k, v) in &resp.headers {
        hw.push_u32_str(k);
        hw.push_u32_str(v);
    }
    let htlv = hw.into_vec();
    let res = run_wasm_with_raw_args(
        BOOTSTRAP_CLI_WASM,
        "http_format_response_head",
        &[
            i64::from(resp.status),
            i64::try_from(resp.body.len()).unwrap_or(0),
            i64::try_from(resp.fuel_consumed).unwrap_or(0),
        ],
        &[
            resp.content_type.as_bytes(),
            resp.allow.as_deref().unwrap_or("").as_bytes(),
            &htlv,
        ],
        &[],
        OutputKind::Bytes,
        &wire_cfg(),
    )
    .map_err(|e| {
        std::io::Error::other(format!("cli.wasm::http_format_response_head failed: {e}"))
    })?;
    let head_bytes = res.output_bytes.ok_or_else(|| {
        std::io::Error::other("cli.wasm::http_format_response_head returned no bytes")
    })?;
    stream.write_all(&head_bytes)?;
    stream.write_all(&resp.body)?;
    stream.flush()
}

pub(crate) fn decode_response_envelope(env: &[u8], fuel_consumed: u64) -> HttpResponse {
    let Ok(out) = call_wire_bytes("http_decode_envelope", env) else {
        return json_error_response(500, "cli.wasm::http_decode_envelope failed");
    };
    let mut r = TlvReader::new(&out, "http_decode_envelope");
    if r.read_u8().unwrap_or(1) != 0 {
        let msg = r
            .read_str()
            .unwrap_or_else(|_| "malformed std/http/server response envelope".to_owned());
        return json_error_response(500, &msg);
    }
    let Ok(status_u) = r.read_u16() else {
        return json_error_response(500, "truncated envelope status");
    };
    let Ok(content_type) = r.read_str() else {
        return json_error_response(500, "truncated envelope content-type");
    };
    let Ok(body) = r.read_bytes() else {
        return json_error_response(500, "truncated envelope body");
    };
    let hcnt = r.read_u32().unwrap_or(0);
    let mut headers = Vec::with_capacity(hcnt.min(32));
    for _ in 0..hcnt {
        if let (Ok(k), Ok(v)) = (r.read_str(), r.read_str()) {
            headers.push((k, v));
        }
    }
    HttpResponse {
        status: u16::try_from(status_u).unwrap_or(500),
        content_type,
        headers,
        body,
        allow: None,
        fuel_consumed,
    }
}

pub(crate) fn json_error_response(status: u16, msg: &str) -> HttpResponse {
    let body = serde_json::json!({ "error": msg }).to_string().into_bytes();
    HttpResponse {
        status,
        content_type: "application/json".to_owned(),
        headers: Vec::new(),
        body,
        allow: None,
        fuel_consumed: 0,
    }
}

pub(crate) fn match_route_pattern(pattern: &str, path: &str) -> Option<BTreeMap<String, String>> {
    let res = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "http_match_route",
        &[pattern.as_bytes(), path.as_bytes()],
        &[],
        OutputKind::Bytes,
        &wire_cfg(),
    )
    .ok()?
    .output_bytes?;
    let mut r = TlvReader::new(&res, "http_match_route");
    if r.read_u8().ok()? == 0 {
        return None;
    }
    let cnt = r.read_u32().ok()?;
    let mut params = BTreeMap::new();
    for _ in 0..cnt {
        params.insert(r.read_str().ok()?, r.read_str().ok()?);
    }
    Some(params)
}

pub(crate) fn percent_decode(raw: &str) -> Vec<u8> {
    call_wire_bytes("http_percent_decode", raw.as_bytes())
        .unwrap_or_else(|_| raw.as_bytes().to_vec())
}

pub(crate) fn percent_encode(raw: &str) -> String {
    call_wire_bytes("http_percent_encode", raw.as_bytes())
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_else(|| raw.to_owned())
}
