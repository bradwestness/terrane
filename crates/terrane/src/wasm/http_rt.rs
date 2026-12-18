//! Deterministic virtualized HTTP client (`SimHttp`) and capability-confined single-hop live
//! HTTP/HTTPS transport (`http.request`) for `Effect::Http`.
//!
//! Live networking is **fail-closed** (`RunConfig::http_live == false` by default) and strictly
//! gated by URL sanitization, `http_allowed_hosts`, `http_read_only`, and `http_max_response_bytes`.
//! All HTTP response parsing, redirect handling, Bearer token exchange, and OCI v1.1 protocol
//! state machines execute in verified Terrane (`plates/cli/{http/client,oci/registry}.trn`).

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::runtime::{VirtualHost, wrap_env};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{RunConfig, RuntimeError, SimHttpRequest, SimHttpResponse};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;
use wasmtime::{Caller, Linker};

const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// Deterministic virtual (and optional live) HTTP client state attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct HttpHostState {
    pub(crate) routes: BTreeMap<String, SimHttpResponse>,
    pub(crate) allowed_hosts: BTreeSet<String>,
    pub(crate) read_only: bool,
    pub(crate) offline: bool,
    pub(crate) live: bool,
    pub(crate) max_response_bytes: usize,
    pub(crate) last_status: i64,
    pub(crate) requests: u64,
    pub(crate) blocked: u64,
    pub(crate) request_log: Vec<SimHttpRequest>,
}

impl HttpHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        let allowed_hosts = cfg
            .http_allowed_hosts
            .iter()
            .map(|h| h.to_ascii_lowercase())
            .collect();
        Self {
            routes: cfg.http_routes.clone(),
            allowed_hosts,
            read_only: cfg.http_read_only,
            offline: cfg.http_offline,
            live: cfg.http_live,
            max_response_bytes: cfg.http_max_response_bytes,
            last_status: 0,
            requests: 0,
            blocked: 0,
            request_log: Vec::new(),
        }
    }
}

/// Validates an HTTP/HTTPS URL via `cli.wasm::http_sanitize_authority` and extracts its lowercase host.
#[must_use]
pub fn sanitize_http_url(raw: &str) -> Option<(String, String)> {
    if raw.len() > 8192 {
        return None;
    }
    let bytes = crate::wasm::call_cli_bytes(
        "http_sanitize_authority",
        &[
            crate::wasm::WasmArg::Bytes(raw.as_bytes()),
            crate::wasm::WasmArg::Scalar(0),
        ],
        2_000_000,
    )
    .ok()?;
    let mut r = crate::wasm::tlv::TlvReader::new(&bytes, "http_sanitize_authority");
    (r.read_u8().ok()? == 0)
        .then(|| Some((r.read_str().ok()?, r.read_str().ok()?)))
        .flatten()
}

impl HttpHostState {
    pub(crate) fn dispatch_sim(
        &mut self,
        method: &str,
        raw_url: &[u8],
        raw_body: &[u8],
        truncate_oversize: bool,
    ) -> (Vec<u8>, i64) {
        self.requests += 1;
        let clean_url = match std::str::from_utf8(raw_url)
            .ok()
            .ok_or((400, String::new()))
            .and_then(|u| self.check_request_policy(method, u))
        {
            Ok(url) => url,
            Err((status, _)) => {
                self.blocked += 1;
                self.last_status = status;
                return (Vec::new(), 0);
            }
        };
        self.request_log.push(SimHttpRequest {
            method: method.to_owned(),
            url: clean_url.clone(),
            body: raw_body.to_vec(),
        });
        let method_key = format!("{method} {clean_url}");
        let matched = self
            .routes
            .get(&method_key)
            .or_else(|| self.routes.get(&clean_url))
            .cloned();
        let Some(resp) = matched else {
            self.last_status = 404;
            return (Vec::new(), 0);
        };
        if resp.body.len() > self.max_response_bytes {
            if truncate_oversize {
                self.last_status = i64::from(resp.status);
                return (
                    resp.body[..self.max_response_bytes].to_vec(),
                    resp.latency_ms.max(0),
                );
            }
            self.blocked += 1;
            self.last_status = 502;
            return (Vec::new(), 0);
        }
        self.last_status = i64::from(resp.status);
        (resp.body, resp.latency_ms.max(0))
    }

    fn check_request_policy(&self, method: &str, url: &str) -> Result<String, (i64, String)> {
        let Some((host, clean_url)) = sanitize_http_url(url) else {
            return Err((400, format!("http.request: invalid URL '{url}'")));
        };
        if self.offline {
            return Err((503, "http.request blocked: HTTP offline".to_owned()));
        }
        if !self.allowed_hosts.is_empty() && !self.allowed_hosts.contains(&host) {
            return Err((
                403,
                format!("http.request blocked: host '{host}' not allowed"),
            ));
        }
        if self.read_only && !matches!(method, "GET" | "HEAD") {
            return Err((
                405,
                format!("http.request blocked: read-only mode denies {method}"),
            ));
        }
        Ok(clean_url)
    }
}

fn dispatch_http(
    caller: &mut Caller<'_, VirtualHost>,
    method: &str,
    raw_url: &[u8],
    raw_body: &[u8],
    op_name: &str,
) -> wasmtime::Result<i64> {
    let (body, latency_ms) = caller
        .data_mut()
        .http_state
        .dispatch_sim(method, raw_url, raw_body, false);
    if latency_ms > 0 {
        let host = caller.data_mut();
        host.clock = host.clock.saturating_add(latency_ms);
    }
    alloc_guest_bytes(caller, &body, op_name)
}

fn dispatch_http_request(
    caller: &mut Caller<'_, VirtualHost>,
    req_bytes: &[u8],
) -> wasmtime::Result<i64> {
    let resp = handle_http_request_tlv(caller, req_bytes)
        .unwrap_or_else(|msg| crate::wasm::tlv::encode_err_frame(&msg));
    alloc_guest_bytes(caller, &resp, "http.request")
}

type DecodedHttpReq = (String, String, Vec<(String, String)>, bool, Vec<u8>);

fn decode_http_req_tlv(req_bytes: &[u8]) -> Result<DecodedHttpReq, RuntimeError> {
    let mut r = TlvReader::new(req_bytes, "http.request");
    if r.read_u8()? != 1 {
        return Err(RuntimeError::Wasmtime(
            "http.request: unsupported protocol version".to_owned(),
        ));
    }
    let (method, url) = (r.read_str()?, r.read_str()?);
    let headers = r.read_list(128, |r| Ok((r.read_str()?, r.read_str()?)))?;
    Ok((method, url, headers, r.read_u8()? != 0, r.read_bytes()?))
}

fn handle_http_request_tlv(
    caller: &mut Caller<'_, VirtualHost>,
    req_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    let (method, url, headers, has_body, body) =
        decode_http_req_tlv(req_bytes).map_err(|e| e.to_string())?;
    let http = &mut caller.data_mut().http_state;
    let clean_url = match http.check_request_policy(&method, &url) {
        Ok(u) => u,
        Err((_, msg)) => {
            http.requests += 1;
            http.blocked += 1;
            return Err(msg);
        }
    };
    if !http.live {
        let (rbody, _) = http.dispatch_sim(&method, clean_url.as_bytes(), &body, false);
        let status = u16::try_from(http.last_status).unwrap_or(500);
        let mut w = TlvWriter::with_capacity(16 + rbody.len());
        w.push_u8(0);
        w.push_u8(0);
        w.push_u16_raw(status);
        w.push_u32(0);
        w.push_u32_bytes(&rbody);
        return Ok(w.into_vec());
    }
    http.requests += 1;
    let max_bytes = http.max_response_bytes;
    let body_opt = has_body.then_some(body.as_slice());
    if clean_url.starts_with("https://") {
        send_live_https_curl(&method, &clean_url, &headers, body_opt)
    } else {
        send_live_http_tcp(&method, &clean_url, &headers, body_opt, max_bytes)
    }
}

fn build_live_req_wasm(
    mode: u8,
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    body_path: &str,
) -> Result<Vec<u8>, String> {
    let mut w = TlvWriter::with_capacity(128 + url.len() + body_path.len() + headers.len() * 32);
    w.push_u8(mode);
    w.push_u32_str(method);
    w.push_u32_str(url);
    w.push_u8(u8::from(body.is_some()));
    w.push_u32(body.map_or(0, <[u8]>::len));
    w.push_u32_str(body_path);
    w.push_str_pairs(headers.iter().map(|(k, v)| (k, v)));
    crate::wasm::call_cli_framed_default(
        "http_build_live_req",
        &[crate::wasm::WasmArg::Bytes(&w.into_vec())],
        10_000_000,
    )
}

fn send_live_http_tcp(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let built = build_live_req_wasm(0, method, url, headers, body, "")?;
    let mut r = TlvReader::new(&built, "http_build_live_req");
    let e = |err: RuntimeError| err.to_string();
    let (addr, head) = (r.read_str().map_err(e)?, r.read_bytes().map_err(e)?);
    let mut stream =
        TcpStream::connect(&addr).map_err(|e| format!("failed to connect to '{addr}': {e}"))?;
    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
    stream
        .write_all(&head)
        .and_then(|()| stream.write_all(body.unwrap_or(&[])))
        .and_then(|()| stream.flush())
        .map_err(|e| format!("failed sending HTTP request: {e}"))?;
    let mut raw = Vec::new();
    stream
        .take(u64::try_from(max_bytes).unwrap_or(u64::MAX))
        .read_to_end(&mut raw)
        .map_err(|e| format!("failed reading HTTP response: {e}"))?;
    let mut w = TlvWriter::with_capacity(8 + raw.len());
    w.push_u8(0);
    w.push_u8(1);
    w.push_u32_bytes(&raw);
    Ok(w.into_vec())
}

fn send_live_https_curl(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    let tmp_dir = crate::spec::oci::unique_temp_dir("terrane_http")?;
    let (hdr_file, body_out, body_in) = (
        tmp_dir.join("headers.txt"),
        tmp_dir.join("body.bin"),
        tmp_dir.join("req.bin"),
    );
    if let Some(payload) = body {
        std::fs::write(&body_in, payload).map_err(|e| format!("write request body: {e}"))?;
    }
    let built = build_live_req_wasm(1, method, url, headers, body, &body_in.to_string_lossy())?;
    let cfg = TlvReader::new(&built, "http_build_live_req")
        .read_bytes()
        .map_err(|e| e.to_string())?;
    let mut child = Command::new("curl")
        .args(["--config", "-", "--dump-header"])
        .arg(&hdr_file)
        .args(["--output"])
        .arg(&body_out)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to invoke 'curl' for HTTPS request: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&cfg)
            .map_err(|e| format!("curl stdin: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl failed: {e}"))?;
    let res = if out.status.success() {
        let h = std::fs::read(&hdr_file).map_err(|e| format!("read HTTPS headers: {e}"))?;
        let b = if method == "HEAD" {
            Vec::new()
        } else {
            std::fs::read(&body_out).unwrap_or_default()
        };
        let mut w = TlvWriter::with_capacity(16 + h.len() + b.len());
        w.push_u8(0);
        w.push_u8(2);
        w.push_u32_bytes(&h);
        w.push_u32_bytes(&b);
        Ok(w.into_vec())
    } else {
        Err(format!(
            "HTTPS request failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    };
    let _ = std::fs::remove_dir_all(&tmp_dir);
    res
}

pub(crate) fn register_http_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "http.get",
        |mut c: Caller<'_, VirtualHost>, uh: i64| {
            let u = read_guest_bytes(&mut c, uh, "http.get")?;
            dispatch_http(&mut c, "GET", &u, &[], "http.get")
        },
    )?;
    wrap_env(
        linker,
        "http.post",
        |mut c: Caller<'_, VirtualHost>, uh: i64, bh: i64| {
            let u = read_guest_bytes(&mut c, uh, "http.post")?;
            let b = read_guest_bytes(&mut c, bh, "http.post")?;
            dispatch_http(&mut c, "POST", &u, &b, "http.post")
        },
    )?;
    wrap_env(
        linker,
        "http.request",
        |mut c: Caller<'_, VirtualHost>, rh: i64| {
            let r = read_guest_bytes(&mut c, rh, "http.request")?;
            dispatch_http_request(&mut c, &r)
        },
    )?;
    wrap_env(linker, "http.last_status", |c: Caller<'_, VirtualHost>| {
        c.data().http_state.last_status
    })
}
