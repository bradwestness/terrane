//! Capability-confined HTTP/1.1 server hosting verified Terrane HTTP API Plates (`## Routes`).
//!
//! Compiles a Plate declaring `## Routes`, validates every route binding statically, and serves
//! incoming HTTP/1.1 requests over `std::net::TcpListener` with per-request Wasmtime sandboxing,
//! capability confinement, fuel/memory ceilings, and atomic transactional `SimDb` persistence.

use crate::ir::{Module, Type, format_module};
use crate::smt::Z3Config;
use crate::spec::ast::{Budget, RouteSpec, Spec};
use crate::spec::bindings::collect_ancestor_bindings;
use crate::spec::http_wire::{
    HttpResponse, decode_response_envelope, json_error_response, match_route_pattern,
    percent_decode, read_http_request, validate_routes, write_http_response,
};
use crate::spec::linker::resolve_and_link;
use crate::spec::parse_spec;
use crate::spec::plate::PLATE_FILENAME;
use crate::spec::plate_discover::resolve_plate_target;
use crate::spec::plate_plan::inspect_plate;
use crate::spec::policy::{effects_to_mask, pack_cap_flags};
use crate::spec::verify::{VerifyConfig, verify_module_against_spec};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, CompileVerifyOutcome, CompileVerifyRequest, RunConfig, SmtMode, TypedVal,
    check_module_caps_self_hosted, parse_module, run_compile_verify_self_hosted, run_wasm_typed,
};
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DEFAULT_SERVE_FUEL: u64 = 1_000_000;
const DEFAULT_SERVE_EPOCH_MS: u64 = 5_000;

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
    /// Serve requests on the speed-optimized release Wasmtime engine (fuel OFF,
    /// Cranelift `OptLevel::Speed`, 5 s per-request epoch deadline).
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
        validate_routes_or_bail(&plan.name, &spec)?;

        let mut search_roots = collect_search_roots(&plates_root);
        if cfg.plates_root.is_dir() && !search_roots.contains(&cfg.plates_root) {
            search_roots.push(cfg.plates_root.clone());
        }
        if cfg.verify_before_serve {
            verify_before_serve(&plan.name, &spec, &module, &search_roots, &cfg.z3_binary)?;
        }

        let (linked_mod, wasm_bytes) =
            compile_routes_plate(&plan.name, &spec, &module, &search_roots)?;
        let allowed_effects_mask = compute_sandbox_mask(&spec);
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
        let method_upper = method.to_ascii_uppercase();
        let (raw_path, query) = target.split_once('?').unwrap_or((target, ""));
        let (route, params) = match resolve_route(&self.spec.routes, &method_upper, raw_path) {
            Ok(m) => m,
            Err(resp) => return resp,
        };
        let args = match bind_handler_args(
            &self.spec,
            route,
            &params,
            &method_upper,
            raw_path,
            query,
            headers,
            body,
        ) {
            Ok(a) => a,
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

        let run_res = match run_wasm_typed(
            &self.wasm_bytes,
            &self.module,
            &route.handler,
            &args,
            &run_cfg,
        ) {
            Ok(r) => r,
            Err(e) => {
                let msg = format!("{e}");
                let status =
                    if msg.contains("fuel") || msg.contains("epoch") || msg.contains("interrupt") {
                        503
                    } else {
                        500
                    };
                return json_error_response(status, &msg);
            }
        };

        *db_guard = run_res.db_entries;
        drop(db_guard);

        let TypedVal::Bytes(envelope) = run_res.return_val else {
            return json_error_response(500, "handler returned non-bytes response");
        };
        decode_response_envelope(&envelope, run_res.fuel_consumed)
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

fn resolve_route<'a>(
    routes: &'a [RouteSpec],
    method_upper: &str,
    raw_path: &str,
) -> std::result::Result<(&'a RouteSpec, BTreeMap<String, String>), HttpResponse> {
    let mut allowed_methods: Vec<&str> = Vec::new();
    for route in routes {
        if let Some(params) = match_route_pattern(&route.path, raw_path) {
            if route.method == method_upper {
                return Ok((route, params));
            }
            if !allowed_methods.contains(&route.method.as_str()) {
                allowed_methods.push(&route.method);
            }
        }
    }
    if !allowed_methods.is_empty() {
        return Err(HttpResponse {
            status: 405,
            content_type: "application/json".to_owned(),
            headers: Vec::new(),
            body: br#"{"error":"method not allowed"}"#.to_vec(),
            allow: Some(allowed_methods.join(", ")),
            fuel_consumed: 0,
        });
    }
    Err(json_error_response(404, "not found"))
}

#[allow(clippy::too_many_arguments)]
fn bind_handler_args(
    spec: &Spec,
    route: &RouteSpec,
    params: &BTreeMap<String, String>,
    method_upper: &str,
    raw_path: &str,
    query: &str,
    headers: &[u8],
    body: &[u8],
) -> std::result::Result<Vec<TypedVal>, HttpResponse> {
    let Some(exp) = spec.exports.iter().find(|e| e.name == route.handler) else {
        return Err(json_error_response(500, "route handler missing"));
    };
    let mut args = Vec::with_capacity(exp.params.len());
    for p in &exp.params {
        if let Some(raw_val) = params.get(&p.name) {
            let decoded = percent_decode(raw_val);
            if p.ty == Type::I64 {
                let s = std::str::from_utf8(&decoded)
                    .map_err(|_| json_error_response(400, "invalid integer path parameter"))?;
                let n = s
                    .parse::<i64>()
                    .map_err(|_| json_error_response(400, "invalid integer path parameter"))?;
                args.push(TypedVal::I64(n));
            } else {
                args.push(TypedVal::Bytes(decoded));
            }
        } else {
            match p.name.as_str() {
                "body" => args.push(TypedVal::Bytes(body.to_vec())),
                "path" => args.push(TypedVal::Bytes(raw_path.as_bytes().to_vec())),
                "query" => args.push(TypedVal::Bytes(query.as_bytes().to_vec())),
                "method" => args.push(TypedVal::Bytes(method_upper.as_bytes().to_vec())),
                "headers" => args.push(TypedVal::Bytes(headers.to_vec())),
                _ => return Err(json_error_response(500, "unbound handler parameter")),
            }
        }
    }
    Ok(args)
}

fn handle_tcp_stream(server: &HttpPlateServer, stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let resp = match read_http_request(stream) {
        Ok(req) => {
            server.dispatch_virtual_with_headers(&req.method, &req.target, &req.headers, &req.body)
        }
        Err((status, msg)) => json_error_response(status, &msg),
    };
    let _ = write_http_response(&mut writer, &resp);
}

fn validate_routes_or_bail(plate_name: &str, spec: &Spec) -> Result<()> {
    if spec.routes.is_empty() {
        bail!(
            "plate '{plate_name}' declares no ## Routes; add a ## Routes section to serve HTTP requests"
        );
    }
    let mut route_failures = Vec::new();
    validate_routes(spec, &mut route_failures);
    if !route_failures.is_empty() {
        let msgs = route_failures
            .iter()
            .map(|f| f.message.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        bail!("invalid ## Routes in plate '{plate_name}': {msgs}");
    }
    Ok(())
}

fn verify_before_serve(
    plate_name: &str,
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
    z3_binary: &str,
) -> Result<()> {
    let vcfg = VerifyConfig {
        z3: Z3Config {
            binary: z3_binary.to_owned(),
            ..Z3Config::default()
        },
        plate_search_roots: search_roots.to_vec(),
        ..VerifyConfig::default()
    };
    let vrep = verify_module_against_spec(spec, module, &vcfg);
    if !vrep.passed {
        let msgs = vrep
            .failures
            .iter()
            .map(|f| format!("[{}] {}", f.stage, f.message))
            .collect::<Vec<_>>()
            .join("; ");
        bail!("plate '{plate_name}' failed verification before serve: {msgs}");
    }
    Ok(())
}

fn compile_routes_plate(
    plate_name: &str,
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
) -> Result<(Module, Vec<u8>)> {
    let linked = resolve_and_link(spec, module, search_roots)
        .map_err(|fs| anyhow::anyhow!("link failed: {}", fs[0].message))?;
    let formatted_src = format_module(&linked.module);
    let public_exports: BTreeSet<String> = spec.exports.iter().map(|e| e.name.clone()).collect();
    let req = CompileVerifyRequest {
        module_name: &linked.module.name,
        mod_src: &formatted_src,
        do_overlay: false,
        do_prove: false,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: Some(&public_exports),
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: None,
    };
    let compiled =
        run_compile_verify_self_hosted(&req).map_err(|e| anyhow::anyhow!("compile failed: {e}"))?;
    if compiled.outcome != CompileVerifyOutcome::Ok {
        bail!("plate '{plate_name}' failed compilation for serve");
    }
    let mut used_effs = BTreeSet::new();
    for f in &linked.module.functions {
        for e in &f.effects {
            used_effs.insert(*e);
        }
    }
    let bad_caps = check_module_caps_self_hosted(
        pack_cap_flags(&spec.capabilities),
        effects_to_mask(&used_effs),
    )
    .map_err(|e| anyhow::anyhow!("capability check failed: {e}"))?;
    if bad_caps != 0 {
        bail!("plate '{plate_name}' violated capability policy (disallowed mask {bad_caps:#x})");
    }
    Ok((linked.module, compiled.wasm_bytes))
}

fn load_routes_member(
    plan: &crate::spec::plate_plan::ResolvedPlatePlan,
    plates_root: &Path,
) -> Result<(Spec, Module)> {
    let mut found: Option<(Spec, Module)> = None;
    for m in &plan.members {
        let spec_path = plates_root.join(&m.spec_rel);
        let mod_path = plates_root.join(&m.module_rel);
        let spec_src = fs::read_to_string(&spec_path)
            .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
        let mut spec = parse_spec(&spec_src)
            .with_context(|| format!("failed to parse '{}'", spec_path.display()))?;
        if spec.routes.is_empty() {
            continue;
        }
        spec.capabilities = m.capabilities.clone();
        spec.budget = m.budget.clone();
        collect_ancestor_bindings(&spec_path, &mut spec.bindings);
        let mod_src = fs::read_to_string(&mod_path)
            .with_context(|| format!("failed to read '{}'", mod_path.display()))?;
        let module = parse_module(&mod_src)
            .with_context(|| format!("failed to parse '{}'", mod_path.display()))?;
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

fn collect_search_roots(plates_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![plates_root.to_path_buf()];
    let abs = fs::canonicalize(plates_root).unwrap_or_else(|_| plates_root.to_path_buf());
    for anc in abs.ancestors().skip(1) {
        if anc.file_name().and_then(|n| n.to_str()) == Some("plates")
            && !roots.iter().any(|r| r == anc)
        {
            roots.push(anc.to_path_buf());
        }
        if anc.join(PLATE_FILENAME).is_file() && !roots.iter().any(|r| r == anc) {
            roots.push(anc.to_path_buf());
        }
    }
    let std_plates = PathBuf::from("plates");
    if std_plates.is_dir() && !roots.iter().any(|r| r == &std_plates) {
        roots.push(std_plates);
    }
    roots
}

fn compute_sandbox_mask(spec: &Spec) -> Option<u16> {
    let cap_flags = pack_cap_flags(&spec.capabilities);
    let res = crate::wasm::run_wasm(
        BOOTSTRAP_CLI_WASM,
        "compute_runtime_sandbox_mask",
        &[cap_flags],
        &RunConfig::default(),
    )
    .ok()?;
    let raw = res.return_value?.parse::<i64>().ok()?;
    if raw >= 0 {
        u16::try_from(raw).ok()
    } else if spec.capabilities.has_allowlist {
        Some(effects_to_mask(&spec.capabilities.allow))
    } else {
        None
    }
}
