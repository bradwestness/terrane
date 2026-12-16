//! Deterministic virtualized HTTP client (`SimHttp`) capability host for `Effect::Http`.
//!
//! Provides zero-ambient-network mock HTTP routing with strict URL sanitization,
//! host allowlist confinement, read-only mode, virtual clock latency injection,
//! and DST offline fault injection.

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError, SimHttpRequest, SimHttpResponse};
use crate::wasm::runtime::VirtualHost;
use std::collections::{BTreeMap, BTreeSet};
use wasmtime::{Caller, Linker};

/// Maximum allowed virtual HTTP URL length in bytes.
const MAX_URL_BYTES: usize = 512;

/// Deterministic in-memory virtual HTTP client state attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct HttpHostState {
    pub(crate) routes: BTreeMap<String, SimHttpResponse>,
    pub(crate) allowed_hosts: BTreeSet<String>,
    pub(crate) read_only: bool,
    pub(crate) offline: bool,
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
            max_response_bytes: cfg.http_max_response_bytes,
            last_status: 0,
            requests: 0,
            blocked: 0,
            request_log: Vec::new(),
        }
    }
}

/// Validates an HTTP/HTTPS URL and extracts its lowercase host (without port).
///
/// Rejects empty or oversized (`> 512` bytes) URLs, non-`http://`/`https://` schemes,
/// control characters/whitespace/NUL, embedded userinfo (`@` in authority), and empty hosts.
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
        let port_num: u16 = p.parse().ok()?;
        if port_num == 0 {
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
    if !valid_host {
        return None;
    }
    Some((host_part.to_ascii_lowercase(), raw.to_owned()))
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

/// Registers `env.http.{get, post, last_status}` on the Wasmtime linker.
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
                // Validate body handle bounds even when mocked so out-of-bounds handles always trap.
                let raw_body = read_guest_bytes(&mut caller, body_handle, "http.post")?;
                dispatch_http(&mut caller, "POST", &raw_url, &raw_body, "http.post")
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
