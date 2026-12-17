//! Minimal zero-dependency HTTP/HTTPS transport and OCI Distribution Spec v1.1
//! `WWW-Authenticate: Bearer` token exchange client backed by self-hosted
//! `cli.wasm::http_*` codecs (`plates/cli/http/client.trn`).

use crate::spec::http_wire::percent_encode;
use crate::wasm::tlv::TlvReader;
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes, run_wasm_with_bytes_slices,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;

const HTTP_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

fn oci_wasm_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 200_000_000,
        ..RunConfig::default()
    }
}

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

/// Parses `WWW-Authenticate: Bearer realm="...",service="...",scope="..."`
/// via `cli.wasm::http_parse_bearer_challenge`.
#[must_use]
pub fn parse_bearer_challenge(header: &str) -> Option<(String, Option<String>, Option<String>)> {
    let raw = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "http_parse_bearer_challenge",
        header.as_bytes(),
        &[],
        OutputKind::Bytes,
        &oci_wasm_cfg(),
    )
    .ok()?
    .output_bytes?;
    let mut r = TlvReader::new(&raw, "http_parse_bearer_challenge");
    if r.read_u8().ok()? != 1 {
        return None;
    }
    let realm = r.read_str().ok()?;
    let (has_s, svc) = (r.read_u8().ok()? != 0, r.read_str().ok()?);
    let (has_c, scope) = (r.read_u8().ok()? != 0, r.read_str().ok()?);
    Some((realm, has_s.then_some(svc), has_c.then_some(scope)))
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
            let (same_origin, next_url) = resolve_redirect_wasm(&cur_url, loc)?;
            if !same_origin {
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

fn resolve_redirect_wasm(base: &str, loc: &str) -> Result<(bool, String), String> {
    let raw = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "http_resolve_redirect",
        &[base.as_bytes(), loc.as_bytes()],
        &[],
        OutputKind::Bytes,
        &oci_wasm_cfg(),
    )
    .map_err(|e| format!("cli.wasm::http_resolve_redirect failed: {e}"))?
    .output_bytes
    .ok_or_else(|| "cli.wasm::http_resolve_redirect returned no bytes".to_owned())?;
    let mut r = TlvReader::new(&raw, "http_resolve_redirect");
    let same_origin = r.read_u8().map_err(|e| e.to_string())? != 0;
    let next_url = r.read_str().map_err(|e| e.to_string())?;
    Ok((same_origin, next_url))
}

fn decode_status_headers(r: &mut TlvReader<'_>) -> Result<(u16, BTreeMap<String, String>), String> {
    let tag = r.read_u8().map_err(|e| e.to_string())?;
    if tag != 0 {
        let msg = r
            .read_str()
            .unwrap_or_else(|_| "malformed HTTP response".to_owned());
        return Err(msg);
    }
    let status = u16::try_from(r.read_u16().map_err(|e| e.to_string())?).unwrap_or(0);
    let hcnt = r.read_u32().map_err(|e| e.to_string())?;
    let mut headers = BTreeMap::new();
    for _ in 0..hcnt {
        let k = r.read_str().map_err(|e| e.to_string())?;
        let v = r.read_str().map_err(|e| e.to_string())?;
        headers.insert(k, v);
    }
    Ok((status, headers))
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
        .map_err(|e| format!("failed sending OCI HTTP request: {e}"))?;

    let mut raw = Vec::new();
    stream
        .take(u64::try_from(MAX_RESPONSE_BYTES).unwrap_or(u64::MAX))
        .read_to_end(&mut raw)
        .map_err(|e| format!("failed reading OCI HTTP response: {e}"))?;
    let out = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "http_parse_response",
        &raw,
        &[i64::from(method == "HEAD")],
        OutputKind::Bytes,
        &oci_wasm_cfg(),
    )
    .map_err(|e| format!("cli.wasm::http_parse_response failed: {e}"))?
    .output_bytes
    .ok_or_else(|| "cli.wasm::http_parse_response returned no bytes".to_owned())?;
    let mut r = TlvReader::new(&out, "http_parse_response");
    let (status, resp_headers) = decode_status_headers(&mut r)?;
    let resp_body = r.read_bytes().map_err(|e| e.to_string())?;
    Ok(HttpResponse {
        status,
        headers: resp_headers,
        body: resp_body,
    })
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
    let hdr_bytes = std::fs::read(hdr_file)
        .map_err(|e| format!("failed reading HTTPS response headers: {e}"))?;
    let out = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "http_parse_curl_headers",
        &hdr_bytes,
        &[],
        OutputKind::Bytes,
        &oci_wasm_cfg(),
    )
    .map_err(|e| format!("cli.wasm::http_parse_curl_headers failed: {e}"))?
    .output_bytes
    .ok_or_else(|| "cli.wasm::http_parse_curl_headers returned no bytes".to_owned())?;
    let mut r = TlvReader::new(&out, "http_parse_curl_headers");
    let (status, headers) = decode_status_headers(&mut r)?;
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
