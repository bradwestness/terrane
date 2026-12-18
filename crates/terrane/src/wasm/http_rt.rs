//! Deterministic virtualized HTTP client (`SimHttp`) and capability-confined single-hop live
//! HTTP/HTTPS transport (`http.request`) for `Effect::Http`.
//!
//! Live networking is **fail-closed** (`RunConfig::http_live == false` by default) and strictly
//! gated by URL sanitization, `http_allowed_hosts`, `http_read_only`, and `http_max_response_bytes`.
//! All HTTP response parsing, redirect handling, Bearer token exchange, and OCI v1.1 protocol
//! state machines execute in verified Terrane (`plates/cli/{http/client,oci/registry}.trn`).

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError, SimHttpRequest, SimHttpResponse};
use crate::wasm::runtime::VirtualHost;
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

/// Validates an HTTP/HTTPS URL and extracts its lowercase host (without port).
#[must_use]
pub fn sanitize_http_url(raw: &str) -> Option<(String, String)> {
    if raw.is_empty() || raw.len() > MAX_URL_BYTES || raw.bytes().any(|b| b <= 0x20 || b == 0x7F) {
        return None;
    }
    let rest = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }
    let (host_part, port_part, is_ipv6) = if let Some(after_open) = authority.strip_prefix('[') {
        let end = after_open.find(']')?;
        let rest_after = &after_open[end + 1..];
        let port = if rest_after.is_empty() {
            None
        } else {
            Some(rest_after.strip_prefix(':')?)
        };
        (&after_open[..end], port, true)
    } else if let Some((h, p)) = authority.split_once(':') {
        (h, Some(p), false)
    } else {
        (authority, None, false)
    };
    if let Some(p) = port_part {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if p.parse::<u16>().ok()? == 0 {
            return None;
        }
    }
    let valid_host = !host_part.is_empty()
        && if is_ipv6 {
            host_part
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.'))
        } else {
            host_part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        };
    valid_host.then(|| (host_part.to_ascii_lowercase(), raw.to_owned()))
}

fn dispatch_http(
    caller: &mut Caller<'_, VirtualHost>,
    method: &str,
    raw_url: &[u8],
    raw_body: &[u8],
    op_name: &str,
) -> wasmtime::Result<i64> {
    let Ok(url_str) = std::str::from_utf8(raw_url) else {
        let http = &mut caller.data_mut().http_state;
        http.requests += 1;
        http.blocked += 1;
        http.last_status = 400;
        return alloc_guest_bytes(caller, &[], op_name);
    };
    let Some((host, clean_url)) = sanitize_http_url(url_str) else {
        let http = &mut caller.data_mut().http_state;
        http.requests += 1;
        http.blocked += 1;
        http.last_status = 400;
        return alloc_guest_bytes(caller, &[], op_name);
    };

    let (body, latency_ms) = {
        let http = &mut caller.data_mut().http_state;
        http.requests += 1;
        if http.offline {
            http.blocked += 1;
            http.last_status = 503;
            (Vec::new(), 0)
        } else if !http.allowed_hosts.is_empty() && !http.allowed_hosts.contains(&host) {
            http.blocked += 1;
            http.last_status = 403;
            (Vec::new(), 0)
        } else if method == "POST" && http.read_only {
            http.blocked += 1;
            http.last_status = 405;
            (Vec::new(), 0)
        } else {
            http.request_log.push(SimHttpRequest {
                method: method.to_owned(),
                url: clean_url.clone(),
                body: raw_body.to_vec(),
            });
            let method_key = format!("{method} {clean_url}");
            let matched = http
                .routes
                .get(&method_key)
                .or_else(|| http.routes.get(&clean_url))
                .cloned();
            if let Some(resp) = matched {
                if resp.body.len() > http.max_response_bytes {
                    http.blocked += 1;
                    http.last_status = 502;
                    (Vec::new(), 0)
                } else {
                    http.last_status = i64::from(resp.status);
                    (resp.body, resp.latency_ms.max(0))
                }
            } else {
                http.last_status = 404;
                (Vec::new(), 0)
            }
        }
    };

    if latency_ms > 0 {
        let host_data = caller.data_mut();
        host_data.clock = host_data.clock.saturating_add(latency_ms);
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

fn handle_http_request_tlv(
    caller: &mut Caller<'_, VirtualHost>,
    req_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    let mut r = TlvReader::new(req_bytes, "http.request");
    let map_e = |e: RuntimeError| e.to_string();
    if r.read_u8().map_err(map_e)? != 1 {
        return Err("http.request: unsupported protocol version".to_owned());
    }
    let method = r.read_str().map_err(map_e)?;
    let url = r.read_str().map_err(map_e)?;
    let hcnt = r.read_u32().map_err(map_e)?;
    if hcnt > 128 {
        return Err("http.request: too many headers".to_owned());
    }
    let mut headers = Vec::with_capacity(hcnt);
    for _ in 0..hcnt {
        headers.push((r.read_str().map_err(map_e)?, r.read_str().map_err(map_e)?));
    }
    let has_body = r.read_u8().map_err(map_e)? != 0;
    let body = r.read_bytes().map_err(map_e)?;
    let Some((host, clean_url)) = sanitize_http_url(&url) else {
        let http = &mut caller.data_mut().http_state;
        http.requests += 1;
        http.blocked += 1;
        return Err(format!("http.request: invalid URL '{url}'"));
    };

    let (live, max_bytes) = {
        let http = &mut caller.data_mut().http_state;
        http.requests += 1;
        if http.offline {
            http.blocked += 1;
            return Err("http.request blocked: HTTP offline".to_owned());
        }
        if !http.allowed_hosts.is_empty() && !http.allowed_hosts.contains(&host) {
            http.blocked += 1;
            return Err(format!("http.request blocked: host '{host}' not allowed"));
        }
        if http.read_only && !matches!(method.as_str(), "GET" | "HEAD") {
            http.blocked += 1;
            return Err(format!(
                "http.request blocked: read-only mode denies {method}"
            ));
        }
        if !http.live {
            http.request_log.push(SimHttpRequest {
                method: method.clone(),
                url: clean_url.clone(),
                body: body.clone(),
            });
            let key = format!("{method} {clean_url}");
            let matched = http
                .routes
                .get(&key)
                .or_else(|| http.routes.get(&clean_url))
                .cloned();
            let (status, rbody) = match matched {
                Some(resp) if resp.body.len() <= http.max_response_bytes => {
                    (resp.status, resp.body)
                }
                Some(_) => (502, Vec::new()),
                None => (404, Vec::new()),
            };
            http.last_status = i64::from(status);
            let mut w = TlvWriter::with_capacity(16 + rbody.len());
            w.push_u8(0);
            w.push_u8(0);
            w.push_u16_raw(status);
            w.push_u32(0);
            w.push_u32_bytes(&rbody);
            return Ok(w.into_vec());
        }
        (true, http.max_response_bytes)
    };
    debug_assert!(live);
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
    let output = child
        .wait_with_output()
        .map_err(|e| format!("curl process failed: {e}"))?;
    let res = if output.status.success() {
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
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    };
    let _ = std::fs::remove_dir_all(&tmp_dir);
    res
}

/// Registers `env.http.{get, post, request, last_status}` on the Wasmtime linker.
pub(crate) fn register_http_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "http.get",
            |mut caller: Caller<'_, VirtualHost>, url_handle: i64| -> wasmtime::Result<i64> {
                let raw_url = read_guest_bytes(&mut caller, url_handle, "http.get")?;
                dispatch_http(&mut caller, "GET", &raw_url, &[], "http.get")
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "http.post",
            |mut caller: Caller<'_, VirtualHost>,
             url_handle: i64,
             body_handle: i64|
             -> wasmtime::Result<i64> {
                let raw_url = read_guest_bytes(&mut caller, url_handle, "http.post")?;
                let raw_body = read_guest_bytes(&mut caller, body_handle, "http.post")?;
                dispatch_http(&mut caller, "POST", &raw_url, &raw_body, "http.post")
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "http.request",
            |mut caller: Caller<'_, VirtualHost>, req_handle: i64| -> wasmtime::Result<i64> {
                let req = read_guest_bytes(&mut caller, req_handle, "http.request")?;
                dispatch_http_request(&mut caller, &req)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "http.last_status",
            |caller: Caller<'_, VirtualHost>| caller.data().http_state.last_status,
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::sanitize_http_url;

    #[test]
    fn sanitize_http_url_validates_host_ipv6_and_ports() {
        assert_eq!(
            sanitize_http_url("https://API.Example.COM:8443/v1?q=1"),
            Some((
                "api.example.com".to_owned(),
                "https://API.Example.COM:8443/v1?q=1".to_owned(),
            ))
        );
        assert_eq!(
            sanitize_http_url("http://[::1]:8080/health"),
            Some(("::1".to_owned(), "http://[::1]:8080/health".to_owned()))
        );
        assert_eq!(sanitize_http_url("https://api.example.com:0/x"), None);
        assert_eq!(sanitize_http_url("https://api.example.com:99999/x"), None);
        assert_eq!(sanitize_http_url("https://api.example.com:bad/x"), None);
        assert_eq!(sanitize_http_url("https://[::1]evil/x"), None);
        assert_eq!(sanitize_http_url("https://user@api.example.com/x"), None);
        assert_eq!(sanitize_http_url("file:///etc/passwd"), None);
    }
}
