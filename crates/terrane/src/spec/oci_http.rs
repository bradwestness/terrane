//! Minimal zero-dependency HTTP/HTTPS transport and OCI Distribution Spec v1.1
//! `WWW-Authenticate: Bearer` token exchange client.
//!
//! - Plain `http://` URLs (including loopback mock registries in tests) execute natively
//!   over `std::net::TcpStream` with zero subprocesses.
//! - `https://` URLs (such as `ghcr.io`) delegate TLS transport to system `curl`, passing
//!   URLs and `Authorization` headers strictly over stdin (`--config -`) so credentials
//!   never appear in process `argv`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;

const HTTP_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

/// Parsed HTTP response from an OCI registry endpoint.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// HTTP status code (e.g. `200`, `201`, `202`, `401`, `404`).
    pub status: u16,
    /// Lowercased response header map.
    pub headers: BTreeMap<String, String>,
    /// Raw response body bytes.
    pub body: Vec<u8>,
}

/// Sends an HTTP/HTTPS request, automatically performing one OCI `WWW-Authenticate: Bearer`
/// token exchange if the registry responds with `401 Unauthorized`.
pub fn oci_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    auth_token: Option<&str>,
) -> Result<HttpResponse, String> {
    let mut initial_headers: Vec<(String, String)> = headers
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    if let Some(tok) = auth_token
        && !tok.is_empty()
    {
        initial_headers.push(("Authorization".to_owned(), format!("Bearer {tok}")));
    }

    let resp = send_http(method, url, &initial_headers, body)?;
    if resp.status != 401 {
        return Ok(resp);
    }

    let Some(www_auth) = resp.headers.get("www-authenticate") else {
        return Ok(resp);
    };
    let Some((realm, service, scope)) = parse_bearer_challenge(www_auth) else {
        return Ok(resp);
    };
    let bearer = fetch_bearer_token(&realm, service.as_deref(), scope.as_deref(), auth_token)?;

    let mut retry_headers: Vec<(String, String)> = headers
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    retry_headers.push(("Authorization".to_owned(), format!("Bearer {bearer}")));
    send_http(method, url, &retry_headers, body)
}

/// Parses `WWW-Authenticate: Bearer realm="...",service="...",scope="..."`.
#[must_use]
pub fn parse_bearer_challenge(header: &str) -> Option<(String, Option<String>, Option<String>)> {
    let rest = header
        .trim()
        .strip_prefix("Bearer ")
        .or_else(|| header.trim().strip_prefix("bearer "))?;
    let mut realm = None;
    let mut service = None;
    let mut scope = None;
    for part in split_auth_params(rest) {
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').to_owned();
            match key.as_str() {
                "realm" => realm = Some(val),
                "service" => service = Some(val),
                "scope" => scope = Some(val),
                _ => {}
            }
        }
    }
    realm.map(|r| (r, service, scope))
}

fn split_auth_params(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut in_quotes = false;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            out.push(&s[start..i]);
            start = i + 1;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn fetch_bearer_token(
    realm: &str,
    service: Option<&str>,
    scope: Option<&str>,
    auth_token: Option<&str>,
) -> Result<String, String> {
    let mut token_url = realm.to_owned();
    let mut sep = if token_url.contains('?') { '&' } else { '?' };
    if let Some(svc) = service {
        token_url.push(sep);
        token_url.push_str("service=");
        token_url.push_str(&percent_encode(svc));
        sep = '&';
    }
    if let Some(sc) = scope {
        token_url.push(sep);
        token_url.push_str("scope=");
        token_url.push_str(&percent_encode(sc));
    }
    let mut hdrs = vec![("Accept".to_owned(), "application/json".to_owned())];
    if let Some(tok) = auth_token
        && !tok.is_empty()
    {
        hdrs.push(("Authorization".to_owned(), format!("Bearer {tok}")));
    }
    let resp = send_http("GET", &token_url, &hdrs, None)?;
    if resp.status < 200 || resp.status >= 300 {
        return Err(format!(
            "OCI bearer token request to '{realm}' failed with HTTP {}",
            resp.status
        ));
    }
    let val: serde_json::Value = serde_json::from_slice(&resp.body)
        .map_err(|e| format!("invalid JSON from OCI token endpoint: {e}"))?;
    val.get("token")
        .or_else(|| val.get("access_token"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "OCI token response missing 'token' / 'access_token'".to_owned())
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn send_http(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<HttpResponse, String> {
    if url.starts_with("https://") {
        return send_https_via_curl(method, url, headers, body);
    }
    let mut cur_url = url.to_owned();
    let mut cur_headers = headers.to_vec();
    for _ in 0..=MAX_REDIRECTS {
        let resp = send_plain_http_once(method, &cur_url, &cur_headers, body)?;
        if matches!(resp.status, 301 | 302 | 303 | 307 | 308)
            && let Some(loc) = resp.headers.get("location")
        {
            let next_url = resolve_redirect(&cur_url, loc);
            // Strip Authorization header on cross-origin redirects (e.g., CDN blob downloads).
            if origin_of(&next_url) != origin_of(&cur_url) {
                cur_headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
            }
            if next_url.starts_with("https://") {
                return send_https_via_curl(method, &next_url, &cur_headers, body);
            }
            cur_url = next_url;
            continue;
        }
        return Ok(resp);
    }
    Err(format!("too many HTTP redirects requesting '{url}'"))
}

fn origin_of(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.split('/').next().unwrap_or(rest)
}

fn resolve_redirect(base: &str, loc: &str) -> String {
    if loc.starts_with("http://") || loc.starts_with("https://") {
        return loc.to_owned();
    }
    let scheme = if base.starts_with("https://") {
        "https://"
    } else {
        "http://"
    };
    let origin = origin_of(base);
    if loc.starts_with('/') {
        format!("{scheme}{origin}{loc}")
    } else {
        format!("{scheme}{origin}/{loc}")
    }
}

fn send_plain_http_once(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<HttpResponse, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| format!("expected http:// URL, got '{url}'"))?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let connect_addr = if authority.contains(':') {
        authority.to_owned()
    } else {
        format!("{authority}:80")
    };

    let mut stream = TcpStream::connect(&connect_addr)
        .map_err(|e| format!("failed to connect to OCI registry '{connect_addr}': {e}"))?;
    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));

    let payload = body.unwrap_or(&[]);
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n");
    for (k, v) in headers {
        if k.contains('\r') || k.contains('\n') || v.contains('\r') || v.contains('\n') {
            return Err("invalid CR/LF in HTTP header".to_owned());
        }
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    if body.is_some() || matches!(method, "POST" | "PUT") {
        let _ = write!(req, "Content-Length: {}\r\n", payload.len());
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .and_then(|()| stream.write_all(payload))
        .and_then(|()| stream.flush())
        .map_err(|e| format!("failed sending OCI HTTP request: {e}"))?;

    let mut raw = Vec::new();
    stream
        .take(u64::try_from(MAX_RESPONSE_BYTES).unwrap_or(u64::MAX))
        .read_to_end(&mut raw)
        .map_err(|e| format!("failed reading OCI HTTP response: {e}"))?;
    parse_http_response(&raw, method == "HEAD")
}

fn parse_http_response(raw: &[u8], is_head: bool) -> Result<HttpResponse, String> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response (missing header terminator)".to_owned())?;
    let head_str = std::str::from_utf8(&raw[..sep])
        .map_err(|e| format!("non-UTF-8 HTTP response headers: {e}"))?;
    let mut lines = head_str.lines();
    let status_line = lines
        .next()
        .ok_or_else(|| "empty HTTP response status line".to_owned())?;
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid HTTP status line '{status_line}'"))?;
    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let body_raw = if is_head { &[][..] } else { &raw[sep + 4..] };
    let is_chunked = headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let body = if is_chunked {
        decode_chunked(body_raw)?
    } else {
        body_raw.to_vec()
    };
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

fn decode_chunked(mut src: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let Some(crlf) = src.windows(2).position(|w| w == b"\r\n") else {
            return Err("truncated chunked HTTP body".to_owned());
        };
        let size_str = std::str::from_utf8(&src[..crlf])
            .map_err(|_| "invalid chunk size encoding".to_owned())?
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_len = usize::from_str_radix(size_str, 16)
            .map_err(|_| format!("invalid hex chunk size '{size_str}'"))?;
        src = &src[crlf + 2..];
        if chunk_len == 0 {
            break;
        }
        if src.len() < chunk_len + 2 {
            return Err("truncated chunked HTTP payload".to_owned());
        }
        out.extend_from_slice(&src[..chunk_len]);
        src = &src[chunk_len + 2..];
    }
    Ok(out)
}

fn send_https_via_curl(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<HttpResponse, String> {
    let nonce = format!(
        "terrane_oci_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let tmp_dir = std::env::temp_dir().join(nonce);
    std::fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("failed to create temp dir for HTTPS transport: {e}"))?;
    let hdr_file = tmp_dir.join("headers.txt");
    let body_out = tmp_dir.join("body.bin");
    let body_in = tmp_dir.join("req.bin");

    let mut cfg = format!(
        "url = \"{}\"\nrequest = \"{}\"\nmax-time = 60\nlocation\nsilent\nshow-error\n",
        escape_curl_cfg(url),
        escape_curl_cfg(method)
    );
    if method == "HEAD" {
        cfg.push_str("head\n");
    }
    for (k, v) in headers {
        let _ = writeln!(
            cfg,
            "header = \"{}: {}\"",
            escape_curl_cfg(k),
            escape_curl_cfg(v)
        );
    }
    if let Some(payload) = body {
        std::fs::write(&body_in, payload)
            .map_err(|e| format!("failed to write request body: {e}"))?;
        let _ = writeln!(
            cfg,
            "data-binary = \"@{}\"",
            escape_curl_cfg(&body_in.to_string_lossy())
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
        .map_err(|e| format!("failed to invoke 'curl' for HTTPS OCI request: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg.as_bytes())
            .map_err(|e| format!("failed writing curl config: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("curl process failed: {e}"))?;
    let result = if output.status.success() {
        parse_curl_files(&hdr_file, &body_out, method == "HEAD")
    } else {
        Err(format!(
            "HTTPS OCI request failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    };
    let _ = std::fs::remove_dir_all(&tmp_dir);
    result
}

fn escape_curl_cfg(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn parse_curl_files(
    hdr_file: &std::path::Path,
    body_file: &std::path::Path,
    is_head: bool,
) -> Result<HttpResponse, String> {
    let hdr_text = std::fs::read_to_string(hdr_file)
        .map_err(|e| format!("failed reading HTTPS response headers: {e}"))?;
    // When redirects occur, curl dumps multiple header blocks separated by blank lines; take the last.
    let last_block = hdr_text
        .replace("\r\n", "\n")
        .split("\n\n")
        .filter(|b| b.trim_start().starts_with("HTTP/"))
        .last()
        .ok_or_else(|| "missing HTTP status block from curl".to_owned())?
        .to_owned();
    let mut lines = last_block.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid HTTPS status line '{status_line}'"))?;
    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let body = if is_head {
        Vec::new()
    } else {
        std::fs::read(body_file).unwrap_or_default()
    };
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}
