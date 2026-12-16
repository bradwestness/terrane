//! Pure HTTP/1.1 wire parser/formatter, `std/http/server` envelope decoder, route matcher,
//! and static `## Routes` validator.

use crate::ir::Type;
use crate::spec::ast::Spec;
use crate::spec::verify::VerifyFailure;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Decoded HTTP response returned by [`crate::spec::HttpPlateServer::dispatch_virtual`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code (`100..=599`).
    pub status: u16,
    /// `Content-Type` header value.
    pub content_type: String,
    /// Raw response body bytes.
    pub body: Vec<u8>,
    /// Optional `Allow` header (set on `405 Method Not Allowed`).
    pub allow: Option<String>,
    /// Exact Wasm instruction fuel consumed while handling this request.
    pub fuel_consumed: u64,
}

/// Statically validates all `## Routes` bindings in `spec` against `spec.exports`.
pub fn validate_routes(spec: &Spec, failures: &mut Vec<VerifyFailure>) {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for route in &spec.routes {
        let norm = normalize_route_pattern(&route.path);
        if !seen.insert((route.method.clone(), norm)) {
            failures.push(VerifyFailure {
                stage: "routes".to_owned(),
                message: format!(
                    "duplicate HTTP route '{} {}' in ## Routes",
                    route.method, route.path
                ),
                witness: None,
            });
        }
        let Some(exp) = spec.exports.iter().find(|e| e.name == route.handler) else {
            failures.push(VerifyFailure {
                stage: "routes".to_owned(),
                message: format!(
                    "route '{} {}' references unknown handler '{}' (not declared in ## Behavior)",
                    route.method, route.path, route.handler
                ),
                witness: None,
            });
            continue;
        };
        if exp.ret != Type::Bytes {
            failures.push(VerifyFailure {
                stage: "routes".to_owned(),
                message: format!(
                    "route handler '{}' must return 'bytes' (got '{}')",
                    exp.name, exp.ret
                ),
                witness: None,
            });
        }
        let path_params: BTreeSet<&str> = route_param_names(&route.path).into_iter().collect();
        for p in &exp.params {
            let is_path_param = path_params.contains(p.name.as_str());
            let is_req_field = matches!(p.name.as_str(), "body" | "path" | "query" | "method");
            if !is_path_param && !is_req_field {
                failures.push(VerifyFailure {
                    stage: "routes".to_owned(),
                    message: format!(
                        "route '{} {}' handler '{}' parameter '{}' is neither a :param in the route nor one of body/path/query/method",
                        route.method, route.path, exp.name, p.name
                    ),
                    witness: None,
                });
            } else if is_path_param && !matches!(p.ty, Type::Bytes | Type::I64) {
                failures.push(VerifyFailure {
                    stage: "routes".to_owned(),
                    message: format!(
                        "route handler '{}' path parameter '{}' must have type bytes or int (got '{}')",
                        exp.name, p.name, p.ty
                    ),
                    witness: None,
                });
            } else if !is_path_param && p.ty != Type::Bytes {
                failures.push(VerifyFailure {
                    stage: "routes".to_owned(),
                    message: format!(
                        "route handler '{}' request parameter '{}' must have type bytes (got '{}')",
                        exp.name, p.name, p.ty
                    ),
                    witness: None,
                });
            }
        }
    }
}

pub(crate) fn read_http_request(
    stream: TcpStream,
) -> std::result::Result<(String, String, Vec<u8>), (u16, &'static str)> {
    let mut reader = BufReader::new(stream);
    let mut req_line = String::new();
    let n = reader
        .read_line(&mut req_line)
        .map_err(|_| (400, "failed to read request"))?;
    if n == 0 || n > MAX_HEADER_BYTES {
        return Err((400, "empty or oversized request line"));
    }
    let mut parts = req_line.trim_end_matches(['\r', '\n']).split_whitespace();
    let method = parts.next().ok_or((400, "missing HTTP method"))?.to_owned();
    let target = parts
        .next()
        .ok_or((400, "missing request target"))?
        .to_owned();

    let mut total_hdr = n;
    let mut content_len: usize = 0;
    loop {
        let mut line = String::new();
        let ln = reader
            .read_line(&mut line)
            .map_err(|_| (400, "failed to read header"))?;
        total_hdr = total_hdr.saturating_add(ln);
        if total_hdr > MAX_HEADER_BYTES {
            return Err((431, "request headers too large"));
        }
        if ln == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            content_len = v
                .trim()
                .parse::<usize>()
                .map_err(|_| (400, "invalid Content-Length"))?;
            if content_len > MAX_BODY_BYTES {
                return Err((413, "request body too large"));
            }
        }
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| (400, "truncated request body"))?;
    }
    Ok((method, target, body))
}

pub(crate) fn write_http_response(
    stream: &mut TcpStream,
    resp: &HttpResponse,
) -> std::io::Result<()> {
    let reason = status_reason(resp.status);
    let ct = if resp.content_type.is_empty() {
        "application/octet-stream"
    } else {
        &resp.content_type
    };
    write!(
        stream,
        "HTTP/1.1 {} {reason}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nX-Terrane-Fuel: {}\r\n",
        resp.status,
        resp.body.len(),
        resp.fuel_consumed
    )?;
    if let Some(allow) = &resp.allow {
        write!(stream, "Allow: {allow}\r\n")?;
    }
    write!(stream, "Connection: close\r\n\r\n")?;
    stream.write_all(&resp.body)?;
    stream.flush()
}

pub(crate) fn decode_response_envelope(env: &[u8], fuel_consumed: u64) -> HttpResponse {
    if env.len() < 8 {
        return json_error_response(500, "malformed std/http/server response envelope");
    }
    let status = u16::from_le_bytes([env[0], env[1]]);
    let ct_len = usize::from(u16::from_le_bytes([env[2], env[3]]));
    if !(100..=599).contains(&status) || 8 + ct_len > env.len() {
        return json_error_response(500, "invalid status or content-type length in envelope");
    }
    let ct_end = 4 + ct_len;
    let body_len = usize::try_from(u32::from_le_bytes([
        env[ct_end],
        env[ct_end + 1],
        env[ct_end + 2],
        env[ct_end + 3],
    ]))
    .unwrap_or(usize::MAX);
    if ct_end + 4 + body_len != env.len() {
        return json_error_response(500, "mismatched body length in response envelope");
    }
    HttpResponse {
        status,
        content_type: String::from_utf8_lossy(&env[4..ct_end]).into_owned(),
        body: env[ct_end + 4..].to_vec(),
        allow: None,
        fuel_consumed,
    }
}

pub(crate) fn json_error_response(status: u16, msg: &str) -> HttpResponse {
    let body = serde_json::json!({ "error": msg }).to_string().into_bytes();
    HttpResponse {
        status,
        content_type: "application/json".to_owned(),
        body,
        allow: None,
        fuel_consumed: 0,
    }
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

fn route_param_names(pattern: &str) -> Vec<&str> {
    pattern
        .split('/')
        .filter_map(|seg| seg.strip_prefix(':').filter(|s| !s.is_empty()))
        .collect()
}

fn normalize_route_pattern(pattern: &str) -> String {
    pattern
        .split('/')
        .map(|seg| if seg.starts_with(':') { ":" } else { seg })
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn match_route_pattern(pattern: &str, path: &str) -> Option<BTreeMap<String, String>> {
    let p_segs: Vec<&str> = pattern.split('/').skip(1).collect();
    let u_segs: Vec<&str> = path.split('/').skip(1).collect();
    let mut params = BTreeMap::new();
    for (idx, p_seg) in p_segs.iter().enumerate() {
        if *p_seg == "*" {
            return (idx < u_segs.len() && !u_segs[idx].is_empty()).then_some(params);
        }
        let u_seg = *u_segs.get(idx)?;
        if let Some(name) = p_seg.strip_prefix(':') {
            if u_seg.is_empty() {
                return None;
            }
            params.insert(name.to_owned(), u_seg.to_owned());
        } else if *p_seg != u_seg {
            return None;
        }
    }
    (p_segs.len() == u_segs.len()).then_some(params)
}

pub(crate) fn percent_decode(raw: &str) -> Vec<u8> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
