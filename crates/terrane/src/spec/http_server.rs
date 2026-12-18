//! Capability-confined HTTP/1.1 server hosting verified Terrane HTTP API Plates (`## Routes`).
//!
//! Compiles a Plate declaring `## Routes`, validates every route binding statically, and serves
//! incoming HTTP/1.1 requests over `std::net::TcpListener` with per-request Wasmtime sandboxing,
//! capability confinement, fuel/memory ceilings, and atomic transactional `SimDb` persistence.

use crate::ir::Module;
use crate::smt::Z3Config;
use crate::spec::ast::{Budget, RouteSpec, Spec};
use crate::spec::bindings::collect_ancestor_bindings;
use crate::spec::executable::{compile_plate_member, compute_runtime_sandbox_self_hosted};
use crate::spec::http_wire::{
    HttpResponse, decode_response_envelope, dispatch_route_self_hosted, json_error_response,
    read_http_request, validate_routes, write_http_response,
};
use crate::spec::parse_spec;
use crate::spec::plate_discover::resolve_plate_target;
use crate::spec::plate_plan::inspect_plate;
use crate::spec::verify::{VerifyConfig, verify_module_against_spec};
use crate::wasm::{RunConfig, TypedVal, parse_module, run_wasm_typed};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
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
        let (handler, args) =
            match dispatch_route_self_hosted(&self.spec, method, target, headers, body) {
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
                    let msg = format!("{e}");
                    let status = if msg.contains("fuel")
                        || msg.contains("epoch")
                        || msg.contains("interrupt")
                    {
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
        let mod_src = crate::spec::read_module_source(&mod_path).map_err(anyhow::Error::msg)?;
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
    let mut roots = crate::spec::test_runner::infer_plate_search_roots(
        plates_root,
        &[plates_root.to_path_buf()],
    );
    let std_plates = PathBuf::from("plates");
    if std_plates.is_dir() && !roots.iter().any(|r| r == &std_plates) {
        roots.push(std_plates);
    }
    roots
}
