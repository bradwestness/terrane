//! Deterministic virtualized HTTP client (`SimHttp`) and capability-confined single-hop live
//! HTTP/HTTPS transport (`http.request`) for `Effect::Http`.
//!
//! Live networking is **fail-closed** (`RunConfig::http_live == false` by default) and strictly
//! gated by URL sanitization, `http_allowed_hosts`, `http_read_only`, and `http_max_response_bytes`.
//! All HTTP response parsing, redirect handling, Bearer token exchange, and OCI v1.1 protocol
//! state machines execute in verified Terrane (`plates/cli/{http/client,oci/registry}.trn`).

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError, SimHttpRequest, SimHttpResponse};
use crate::wasm::runtime::{VirtualHost, wrap_env};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;
use wasmtime::{Caller, Linker};

const MAX_URL_BYTES: usize = 4096;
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

pub(crate) fn parse_host_port(
    authority: &str,
    require_port: bool,
) -> Option<(String, Option<u16>, bool)> {
    let (host, port_s, ipv6) = if let Some(rest) = authority.strip_prefix('[') {
        let end = rest.find(']')?;
        let after = &rest[end + 1..];
        let port = if after.is_empty() {
            None
        } else {
            Some(after.strip_prefix(':')?)
        };
        (&rest[..end], port, true)
    } else if let Some((h, p)) = authority.split_once(':') {
        (h, Some(p), false)
    } else {
        (authority, None, false)
    };
    let port = match port_s {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            let n: u16 = p.parse().ok()?;
            (n > 0).then_some(n)?
        }
        Some(_) => return None,
        None if require_port => return None,
        None => 0,
    };
    let ok = !host.is_empty()
        && if ipv6 {
            host.bytes()
                .all(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.'))
        } else {
            host.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        };
    ok.then(|| (host.to_ascii_lowercase(), (port > 0).then_some(port), ipv6))
}

/// Validates an HTTP/HTTPS URL and extracts its lowercase host (without port).
#[must_use]
pub fn sanitize_http_url(raw: &str) -> Option<(String, String)> {
    if raw.is_empty() || raw.len() > MAX_URL_BYTES || raw.bytes().any(|b| b <= 0x20 || b == 0x7F) {
        return None;
    }
    let rest = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))?;
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.is_empty() || auth.contains('@') || auth.contains('\\') {
        return None;
    }
    parse_host_port(auth, false).map(|(h, _, _)| (h, raw.to_owned()))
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
        let Some((host, clean_url)) = std::str::from_utf8(raw_url)
            .ok()
            .and_then(sanitize_http_url)
        else {
            self.blocked += 1;
            self.last_status = 400;
            return (Vec::new(), 0);
        };
        if self.offline {
            self.blocked += 1;
            self.last_status = 503;
            return (Vec::new(), 0);
        }
        if method == "POST" && self.read_only {
            self.blocked += 1;
            self.last_status = 405;
            return (Vec::new(), 0);
        }
        if !self.allowed_hosts.is_empty() && !self.allowed_hosts.contains(&host) {
            self.blocked += 1;
            self.last_status = 403;
            return (Vec::new(), 0);
        }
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

fn encode_req_err(msg: &str) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(8 + msg.len());
    w.push_u8(1);
    w.push_u32_str(msg);
    w.into_vec()
}

fn dispatch_http_request(
    caller: &mut Caller<'_, VirtualHost>,
    req_bytes: &[u8],
) -> wasmtime::Result<i64> {
    let resp = match handle_http_request_tlv(caller, req_bytes) {
        Ok(ok) => ok,
        Err(msg) => encode_req_err(&msg),
    };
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
    let (method, url, hcnt) = (r.read_str()?, r.read_str()?, r.read_u32()?);
    if hcnt > 128 {
        return Err(RuntimeError::Wasmtime(
            "http.request: too many headers".to_owned(),
        ));
    }
    let mut headers = Vec::with_capacity(hcnt);
    for _ in 0..hcnt {
        headers.push((r.read_str()?, r.read_str()?));
    }
    Ok((method, url, headers, r.read_u8()? != 0, r.read_bytes()?))
}

fn handle_http_request_tlv(
    caller: &mut Caller<'_, VirtualHost>,
    req_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    let (method, url, headers, has_body, body) =
        decode_http_req_tlv(req_bytes).map_err(|e| e.to_string())?;
    let http = &mut caller.data_mut().http_state;
    let Some((host, clean_url)) = sanitize_http_url(&url) else {
        http.requests += 1;
        http.blocked += 1;
        return Err(format!("http.request: invalid URL '{url}'"));
    };
    if http.offline {
        http.requests += 1;
        http.blocked += 1;
        return Err("http.request blocked: HTTP offline".to_owned());
    }
    if !http.allowed_hosts.is_empty() && !http.allowed_hosts.contains(&host) {
        http.requests += 1;
        http.blocked += 1;
        return Err(format!("http.request blocked: host '{host}' not allowed"));
    }
    if http.read_only && !matches!(method.as_str(), "GET" | "HEAD") {
        http.requests += 1;
        http.blocked += 1;
        return Err(format!(
            "http.request blocked: read-only mode denies {method}"
        ));
    }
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

fn send_live_http_tcp(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| format!("expected http:// URL, got '{url}'"))?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let addr = if authority.contains(':') {
        authority.to_owned()
    } else {
        format!("{authority}:80")
    };
    let mut stream =
        TcpStream::connect(&addr).map_err(|e| format!("failed to connect to '{addr}': {e}"))?;
    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
    let payload = body.unwrap_or(&[]);
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n");
    for (k, v) in headers {
        if k.contains('\r') || k.contains('\n') || v.contains('\r') || v.contains('\n') {
            return Err("invalid CR/LF in HTTP header".to_owned());
        }
        let _ = write!(req, "{k}: {v}\r\n");
    }
    if body.is_some() || matches!(method, "POST" | "PUT") {
        let _ = write!(req, "Content-Length: {}\r\n", payload.len());
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .and_then(|()| stream.write_all(payload))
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
    let nonce = format!(
        "terrane_http_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let tmp_dir = std::env::temp_dir().join(nonce);
    std::fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("failed to create temp dir for HTTPS transport: {e}"))?;
    let (hdr_file, body_out, body_in) = (
        tmp_dir.join("headers.txt"),
        tmp_dir.join("body.bin"),
        tmp_dir.join("req.bin"),
    );
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut cfg = format!(
        "url = \"{}\"\nrequest = \"{}\"\nmax-time = 60\nsilent\nshow-error\n",
        esc(url),
        esc(method)
    );
    if method == "HEAD" {
        cfg.push_str("head\n");
    }
    for (k, v) in headers {
        let _ = writeln!(cfg, "header = \"{}: {}\"", esc(k), esc(v));
    }
    if let Some(payload) = body {
        std::fs::write(&body_in, payload)
            .map_err(|e| format!("failed to write request body: {e}"))?;
        let _ = writeln!(
            cfg,
            "data-binary = \"@{}\"",
            esc(&body_in.to_string_lossy())
        );
    }
    let mut child = Command::new("curl")
        .args(["--config", "-", "--dump-header"])
        .arg(&hdr_file)
        .arg("--output")
        .arg(&body_out)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to invoke 'curl' for HTTPS request: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg.as_bytes())
            .map_err(|e| format!("failed writing curl config: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl process failed: {e}"))?;
    let res = if out.status.success() {
        let h = std::fs::read(&hdr_file)
            .map_err(|e| format!("failed reading HTTPS response headers: {e}"))?;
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

/// Registers `env.http.{get, post, request, last_status}` on the Wasmtime linker.
pub(crate) fn register_http_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "http.get",
        |mut c: Caller<'_, VirtualHost>, uh: i64| -> wasmtime::Result<i64> {
            let u = read_guest_bytes(&mut c, uh, "http.get")?;
            dispatch_http(&mut c, "GET", &u, &[], "http.get")
        },
    )?;
    wrap_env(
        linker,
        "http.post",
        |mut c: Caller<'_, VirtualHost>, uh: i64, bh: i64| -> wasmtime::Result<i64> {
            let u = read_guest_bytes(&mut c, uh, "http.post")?;
            let b = read_guest_bytes(&mut c, bh, "http.post")?;
            dispatch_http(&mut c, "POST", &u, &b, "http.post")
        },
    )?;
    wrap_env(
        linker,
        "http.request",
        |mut c: Caller<'_, VirtualHost>, rh: i64| -> wasmtime::Result<i64> {
            let r = read_guest_bytes(&mut c, rh, "http.request")?;
            dispatch_http_request(&mut c, &r)
        },
    )?;
    wrap_env(linker, "http.last_status", |c: Caller<'_, VirtualHost>| {
        c.data().http_state.last_status
    })
}
