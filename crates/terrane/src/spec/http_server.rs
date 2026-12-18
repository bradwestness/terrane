//! Capability-confined HTTP/1.1 server and wire codec bridge hosting verified Terrane HTTP API
//! Plates (`## Routes`) backed by self-hosted `cli.wasm::http_*`.

use crate::ir::{Module, Type};
use crate::spec::executable::{compile_plate_member, compute_runtime_sandbox_self_hosted};
use crate::spec::linker::{ResolvedPlatePlan, inspect_plate};
use crate::spec::plate::{load_planned_member, resolve_plate_target};
use crate::spec::verify::{VerifyConfig, VerifyFailure, verify_module_against_spec};
use crate::spec::{Budget, RouteSpec, Spec};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{RunConfig, RuntimeError, TypedVal, WasmArg, call_cli_bytes, run_wasm_typed};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DEFAULT_SERVE_FUEL: u64 = 1_000_000;
const DEFAULT_SERVE_EPOCH_MS: u64 = 5_000;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const WIRE_FUEL: u64 = 50_000_000;

fn call_wire_bytes(func: &str, input: &[u8]) -> Result<Vec<u8>, String> {
    call_cli_bytes(func, &[WasmArg::Bytes(input)], WIRE_FUEL)
        .map_err(|e| format!("cli.wasm::{func} failed: {e}"))
}

/// Decoded HTTP response returned by [`HttpPlateServer::dispatch_virtual`].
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

/// Statically validates all `## Routes` bindings in `spec` via `cli.wasm::http_validate_routes`.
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
            w.push_u8(match p.ty {
                Type::Bytes => 1,
                Type::I64 => 2,
                _ => 0,
            });
            w.push_u32_str(&p.ty.to_string());
        }
    }
    w.push_u32(spec.routes.len());
    for r in &spec.routes {
        w.push_u32_str(&r.method);
        w.push_u32_str(&r.path);
        w.push_u32_str(&r.handler);
    }
    if let Ok(out) = call_wire_bytes("http_validate_routes", &w.into_vec())
        && let Ok(msgs) = TlvReader::new(&out, "http_validate_routes").read_str_list()
    {
        failures.extend(msgs.into_iter().map(|m| VerifyFailure::new("routes", m)));
    }
}

/// Configuration for [`HttpPlateServer::bind`].
#[derive(Debug, Clone)]
pub struct ServePlateConfig {
    /// Interface address to bind (default `"127.0.0.1"`).
    pub host: String,
    /// TCP port to bind (`0` chooses an OS-assigned ephemeral port).
    pub port: u16,
    /// Root directory used to discover Plates and `## Dependencies`.
    pub plates_root: PathBuf,
    /// Optional confined host directory backing `Effect::Fs`.
    pub fs_root: Option<PathBuf>,
    /// Mount `--fs-root` read-only when `true`.
    pub fs_read_only: bool,
    /// Run full Z3 proof + scenario verification before starting the server.
    pub verify_before_serve: bool,
    /// Path to the `z3` binary (used when `verify_before_serve` is `true`).
    pub z3_binary: String,
    /// Serve requests on the speed-optimized release Wasmtime engine.
    pub release: bool,
}

impl Default for ServePlateConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 8080,
            plates_root: PathBuf::from("plates"),
            fs_root: None,
            fs_read_only: false,
            verify_before_serve: false,
            z3_binary: "z3".to_owned(),
            release: false,
        }
    }
}

/// Live capability-confined HTTP/1.1 server hosting a verified Terrane HTTP API Plate.
pub struct HttpPlateServer {
    plate: String,
    merkle_hash: String,
    spec: Spec,
    module: Module,
    wasm_bytes: Vec<u8>,
    allowed_effects_mask: Option<u16>,
    budget: Budget,
    fs_root: Option<PathBuf>,
    fs_read_only: bool,
    release: bool,
    db_state: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    listener: TcpListener,
}

impl HttpPlateServer {
    /// Compiles the target HTTP API Plate, verifies its `## Routes` bindings, and binds a TCP listener.
    pub fn bind(target: Option<&Path>, cfg: &ServePlateConfig) -> Result<Self> {
        let (plate_name, plates_root) =
            resolve_plate_target(target, &cfg.plates_root).map_err(anyhow::Error::msg)?;
        let plan = inspect_plate(&plate_name, &plates_root)
            .map_err(|e| anyhow::anyhow!("failed to inspect plate '{plate_name}': {e}"))?;
        let (spec, module) = load_routes_member(&plan, &plates_root)?;
        if spec.routes.is_empty() {
            bail!("plate '{}' declares no ## Routes", plan.name);
        }
        let mut rerrs = Vec::new();
        validate_routes(&spec, &mut rerrs);
        if !rerrs.is_empty() {
            let msgs = rerrs
                .iter()
                .map(|f| f.message.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            bail!("invalid ## Routes in plate '{}': {msgs}", plan.name);
        }
        let mut search_roots = crate::spec::test_runner::infer_plate_search_roots(
            &plates_root,
            std::slice::from_ref(&plates_root),
        );
        search_roots.extend(
            [PathBuf::from("plates"), cfg.plates_root.clone()]
                .into_iter()
                .filter(|d| d.is_dir()),
        );
        if cfg.verify_before_serve {
            let mut vcfg = VerifyConfig::with_z3(cfg.z3_binary.clone());
            vcfg.plate_search_roots.clone_from(&search_roots);
            let vrep = verify_module_against_spec(&spec, &module, &vcfg);
            if !vrep.passed {
                let msgs: Vec<_> = vrep
                    .failures
                    .iter()
                    .map(|f| format!("[{}] {}", f.stage, f.message))
                    .collect();
                bail!(
                    "plate '{}' failed verification before serve: {}",
                    plan.name,
                    msgs.join("; ")
                );
            }
        }
        let (linked_mod, wasm_bytes) =
            compile_plate_member(&plan.name, &spec, &module, &search_roots)
                .map_err(anyhow::Error::msg)?;
        let (_, allowed_effects_mask) =
            compute_runtime_sandbox_self_hosted(&spec.capabilities).map_err(anyhow::Error::msg)?;
        let listener = TcpListener::bind((cfg.host.as_str(), cfg.port))
            .with_context(|| format!("failed to bind {}:{}", cfg.host, cfg.port))?;
        Ok(Self {
            plate: plan.name,
            merkle_hash: plan.merkle_hash,
            spec,
            module: linked_mod,
            wasm_bytes,
            allowed_effects_mask,
            budget: plan.budget,
            fs_root: cfg.fs_root.clone(),
            fs_read_only: cfg.fs_read_only,
            release: cfg.release,
            db_state: Arc::new(Mutex::new(BTreeMap::new())),
            listener,
        })
    }

    /// Returns the Plate namespace being served.
    #[must_use]
    pub fn plate_name(&self) -> &str {
        &self.plate
    }

    /// Returns the Plate's deterministic BLAKE3 Merkle root.
    #[must_use]
    pub fn merkle_hash(&self) -> &str {
        &self.merkle_hash
    }

    /// Returns the bound local TCP socket address.
    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.listener.local_addr().context("read local_addr")
    }

    /// Returns the declared `## Routes`.
    #[must_use]
    pub fn routes(&self) -> &[RouteSpec] {
        &self.spec.routes
    }

    /// Dispatches a single HTTP request in-process against the compiled Wasm handlers.
    #[must_use]
    pub fn dispatch_virtual(&self, method: &str, target: &str, body: &[u8]) -> HttpResponse {
        self.dispatch_virtual_with_headers(method, target, b"", body)
    }

    /// Dispatches a single HTTP request with normalized `name: value\n` headers in-process.
    #[must_use]
    pub fn dispatch_virtual_with_headers(
        &self,
        method: &str,
        target: &str,
        headers: &[u8],
        body: &[u8],
    ) -> HttpResponse {
        let (handler, args) = match dispatch_route(&self.spec, method, target, headers, body) {
            Ok(m) => m,
            Err(resp) => return resp,
        };
        let Ok(mut db_guard) = self.db_state.lock() else {
            return json_error_response(500, "database lock poisoned");
        };
        let run_cfg = RunConfig {
            fuel_limit: self.budget.max_fuel.unwrap_or(DEFAULT_SERVE_FUEL),
            release: self.release,
            epoch_deadline_ms: self.release.then_some(DEFAULT_SERVE_EPOCH_MS),
            allowed_effects_mask: self.allowed_effects_mask,
            fs_host_root: self.fs_root.clone(),
            fs_read_only: self.fs_read_only,
            db_entries: db_guard.clone(),
            ..RunConfig::default()
        };
        let run_res =
            match run_wasm_typed(&self.wasm_bytes, &self.module, &handler, &args, &run_cfg) {
                Ok(r) => r,
                Err(e) => {
                    let msg = e.to_string();
                    let busy = ["fuel", "epoch", "interrupt"]
                        .iter()
                        .any(|k| msg.contains(k));
                    return json_error_response(if busy { 503 } else { 500 }, &msg);
                }
            };
        *db_guard = run_res.db_entries;
        drop(db_guard);
        match run_res.return_val {
            TypedVal::Bytes(env) => decode_response_envelope(&env, run_res.fuel_consumed),
            _ => json_error_response(500, "handler returned non-bytes response"),
        }
    }

    /// Accepts and handles a single incoming HTTP/1.1 TCP connection.
    pub fn serve_one(&self) -> Result<()> {
        let (stream, _) = self.listener.accept().context("accept TCP connection")?;
        handle_tcp_stream(self, stream);
        Ok(())
    }

    /// Serves incoming HTTP/1.1 connections indefinitely.
    pub fn serve_forever(&self) -> Result<()> {
        for conn in self.listener.incoming() {
            match conn {
                Ok(stream) => handle_tcp_stream(self, stream),
                Err(e) => eprintln!("terrane serve accept error: {e}"),
            }
        }
        Ok(())
    }
}

fn handle_tcp_stream(server: &HttpPlateServer, stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let resp = match read_http_request(stream) {
        Ok((method, target, headers, body)) => {
            server.dispatch_virtual_with_headers(&method, &target, &headers, &body)
        }
        Err((status, msg)) => json_error_response(status, &msg),
    };
    let _ = write_http_response(&mut writer, &resp);
}

fn load_routes_member(plan: &ResolvedPlatePlan, plates_root: &Path) -> Result<(Spec, Module)> {
    let mut found = None;
    for m in &plan.members {
        let (_, _, spec, module) =
            load_planned_member(plates_root, m).map_err(anyhow::Error::msg)?;
        if spec.routes.is_empty() {
            continue;
        }
        if found.is_some() {
            bail!(
                "plate '{}' has multiple modules declaring ## Routes; keep ## Routes in a single entrypoint module",
                plan.name
            );
        }
        found = Some((spec, module));
    }
    found.ok_or_else(|| anyhow::anyhow!("plate '{}' has no module declaring ## Routes", plan.name))
}

type RawHttpReq = (String, String, Vec<u8>, Vec<u8>);

fn read_http_request(stream: TcpStream) -> Result<RawHttpReq, (u16, String)> {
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
    let e400 = |err: RuntimeError| (400, err.to_string());
    if r.read_u8().map_err(e400)? != 0 {
        let code = u16::try_from(r.read_u16().unwrap_or(400)).unwrap_or(400);
        return Err((
            code,
            r.read_str().unwrap_or_else(|_| "bad request".to_owned()),
        ));
    }
    let (method, target, content_len, headers) = (|| -> Result<_, RuntimeError> {
        Ok((r.read_str()?, r.read_str()?, r.read_u32()?, r.read_bytes()?))
    })()
    .map_err(e400)?;
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| (400, "truncated request body".to_owned()))?;
    }
    Ok((method, target, headers, body))
}

fn write_http_response(stream: &mut TcpStream, resp: &HttpResponse) -> std::io::Result<()> {
    let mut hw = TlvWriter::with_capacity(64);
    hw.push_u32(resp.headers.len());
    for (k, v) in &resp.headers {
        hw.push_u32_str(k);
        hw.push_u32_str(v);
    }
    let head = call_cli_bytes(
        "http_format_response_head",
        &[
            WasmArg::Scalar(i64::from(resp.status)),
            WasmArg::Scalar(i64::try_from(resp.body.len()).unwrap_or(0)),
            WasmArg::Scalar(i64::try_from(resp.fuel_consumed).unwrap_or(0)),
            WasmArg::Bytes(resp.content_type.as_bytes()),
            WasmArg::Bytes(resp.allow.as_deref().unwrap_or("").as_bytes()),
            WasmArg::Bytes(&hw.into_vec()),
        ],
        WIRE_FUEL,
    )
    .map_err(|e| std::io::Error::other(format!("http_format_response_head failed: {e}")))?;
    stream.write_all(&head)?;
    stream.write_all(&resp.body)?;
    stream.flush()
}

fn decode_response_envelope(env: &[u8], fuel_consumed: u64) -> HttpResponse {
    let Ok(out) = call_wire_bytes("http_decode_envelope", env) else {
        return json_error_response(500, "cli.wasm::http_decode_envelope failed");
    };
    let mut r = TlvReader::new(&out, "http_decode_envelope");
    if r.read_u8().unwrap_or(1) != 0 {
        return json_error_response(
            500,
            &r.read_str()
                .unwrap_or_else(|_| "malformed response envelope".to_owned()),
        );
    }
    let (Ok(status_u), Ok(content_type), Ok(body)) = (r.read_u16(), r.read_str(), r.read_bytes())
    else {
        return json_error_response(500, "truncated response envelope");
    };
    let hcnt = r.read_u32().unwrap_or(0);
    let headers = (0..hcnt)
        .filter_map(|_| Some((r.read_str().ok()?, r.read_str().ok()?)))
        .collect();
    HttpResponse {
        status: u16::try_from(status_u).unwrap_or(500),
        content_type,
        headers,
        body,
        allow: None,
        fuel_consumed,
    }
}

fn json_error_response(status: u16, msg: &str) -> HttpResponse {
    HttpResponse {
        status,
        content_type: "application/json".to_owned(),
        headers: Vec::new(),
        body: serde_json::json!({ "error": msg }).to_string().into_bytes(),
        allow: None,
        fuel_consumed: 0,
    }
}

fn dispatch_route(
    spec: &Spec,
    method: &str,
    target: &str,
    headers: &[u8],
    body: &[u8],
) -> Result<(String, Vec<TypedVal>), HttpResponse> {
    let mut w = TlvWriter::with_capacity(256 + body.len());
    w.push_u32_str(method);
    w.push_u32_str(target);
    w.push_u32_bytes(headers);
    w.push_u32_bytes(body);
    w.push_u32(spec.routes.len());
    for route in &spec.routes {
        w.push_u32_str(&route.method);
        w.push_u32_str(&route.path);
        w.push_u32_str(&route.handler);
        let params = spec
            .exports
            .iter()
            .find(|e| e.name == route.handler)
            .map_or(&[][..], |e| e.params.as_slice());
        w.push_u32(params.len());
        for p in params {
            w.push_u32_str(&p.name);
            w.push_u8(u8::from(p.ty == Type::I64));
        }
    }
    let raw = call_wire_bytes("http_dispatch_route", &w.into_vec())
        .map_err(|e| json_error_response(500, &e))?;
    let mut r = TlvReader::new(&raw, "http_dispatch_route");
    if r.read_u8()
        .map_err(|_| json_error_response(500, "empty dispatch reply"))?
        != 0
    {
        let status = u16::try_from(r.read_u16().unwrap_or(500)).unwrap_or(500);
        let allow = r.read_str().unwrap_or_default();
        let mut resp = json_error_response(
            status,
            &r.read_str().unwrap_or_else(|_| "dispatch error".to_owned()),
        );
        resp.allow = (!allow.is_empty()).then_some(allow);
        return Err(resp);
    }
    (|| -> Result<_, RuntimeError> {
        let (handler, cnt) = (r.read_str()?, r.read_u32()?);
        let mut args = Vec::with_capacity(cnt);
        for _ in 0..cnt {
            args.push(match r.read_u8()? {
                1 => TypedVal::I64(r.read_i64()?),
                4 => TypedVal::Bytes(r.read_bytes()?),
                _ => return Err(RuntimeError::Wasmtime("unsupported arg tag".to_owned())),
            });
        }
        Ok((handler, args))
    })()
    .map_err(|e| json_error_response(500, &e.to_string()))
}
