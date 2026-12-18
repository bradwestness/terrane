//! Configuration, virtualized host response types, execution results, and runtime errors
//! for the embedded Wasmtime deterministic sandbox.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use thiserror::Error;

/// Runtime errors returned by the embedded Wasmtime host.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Wasmtime engine, compilation, instantiation, or trap error.
    #[error("wasm runtime error: {0}")]
    Wasmtime(String),
    /// Requested export function was not found.
    #[error("exported function '{0}' not found in Wasm module")]
    MissingExport(String),
    /// Argument count mismatch when invoking an export.
    #[error("function '{name}' expects {expected} arg(s), got {actual}")]
    ArityMismatch {
        /// Exported function name.
        name: String,
        /// Expected parameter count.
        expected: usize,
        /// Supplied argument count.
        actual: usize,
    },
    /// Wasm module attempted to import a host capability forbidden by the sandbox mask.
    #[error("sandbox denied capability '{capability}' required by Wasm import '{import}'")]
    CapabilityDenied {
        /// Capability name (e.g. `io`, `fs`, `http`, `net`).
        capability: String,
        /// Wasm import identifier (`module::name`).
        import: String,
    },
}

/// Recorded outbound virtual HTTP request dispatched via `SimHttp` (`Effect::Http`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimHttpRequest {
    /// Uppercase HTTP method (`GET`, `POST`, etc.).
    pub method: String,
    /// Sanitized request URL.
    pub url: String,
    /// Raw request body bytes (empty for `GET`).
    pub body: Vec<u8>,
}

/// Deterministic mock HTTP response configured for `SimHttp` (`Effect::Http`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimHttpResponse {
    /// HTTP status code (e.g. `200`, `201`, `404`, `503`).
    pub status: u16,
    /// Response body bytes.
    pub body: Vec<u8>,
    /// Virtual latency in milliseconds added to the sandbox clock when this route is hit.
    #[serde(default)]
    pub latency_ms: i64,
}

impl SimHttpResponse {
    /// Creates an HTTP `200 OK` response with zero virtual latency.
    #[must_use]
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self::with_status(200, body)
    }

    /// Creates a mock HTTP response with a custom status code and zero virtual latency.
    #[must_use]
    pub fn with_status(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            body: body.into(),
            latency_ms: 0,
        }
    }

    /// Sets the deterministic virtual latency (in ms) for this mock HTTP response.
    #[must_use]
    pub const fn with_latency(mut self, latency_ms: i64) -> Self {
        self.latency_ms = latency_ms;
        self
    }
}

/// Deterministic mock TCP/UDP peer endpoint configured for `SimNet` (`Effect::Net`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimNetPeer {
    /// Ordered scripted replies enqueued into the socket inbox on each delivered `net.send`.
    #[serde(default)]
    pub replies: Vec<Vec<u8>>,
    /// Virtual latency in milliseconds added to the sandbox clock on connect/send.
    #[serde(default)]
    pub latency_ms: i64,
    /// When `true` and `replies` are exhausted, echoes sent frames back into the socket inbox.
    #[serde(default)]
    pub echo: bool,
    /// Deterministic DST packet-drop interval (`N > 0` drops every `N`-th `net.send` attempt).
    #[serde(default)]
    pub drop_every: u64,
}

impl SimNetPeer {
    /// Creates an echo peer with zero latency and zero packet drops.
    #[must_use]
    pub const fn echo() -> Self {
        Self {
            replies: Vec::new(),
            latency_ms: 0,
            echo: true,
            drop_every: 0,
        }
    }

    /// Creates a peer with scripted ordered replies.
    #[must_use]
    pub const fn with_replies(replies: Vec<Vec<u8>>) -> Self {
        Self {
            replies,
            latency_ms: 0,
            echo: false,
            drop_every: 0,
        }
    }

    /// Sets deterministic virtual latency (in ms) for connect and send operations.
    #[must_use]
    pub const fn with_latency(mut self, latency_ms: i64) -> Self {
        self.latency_ms = latency_ms;
        self
    }

    /// Configures deterministic packet-drop fault injection (drops every `n`-th send attempt).
    #[must_use]
    pub const fn with_drop_every(mut self, n: u64) -> Self {
        self.drop_every = n;
        self
    }
}

/// Configuration for deterministic Wasm execution and capability sandboxing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RunConfig {
    /// Deterministic PRNG seed for `rng.next_i64`.
    pub seed: u64,
    /// Starting virtual clock timestamp for `clock.now`.
    pub start_clock: i64,
    /// Virtual clock tick increment per `clock.now` call.
    pub clock_step: i64,
    /// Maximum Wasm instruction fuel budget before trapping (ignored when `release` is `true`).
    pub fuel_limit: u64,
    /// When `true`, runs on the speed-optimized release Wasmtime engine (`OptLevel::Speed`,
    /// per-instruction fuel metering disabled, optional epoch interruption). Always `false` for
    /// verification, tests, and DST.
    #[serde(default)]
    pub release: bool,
    /// Optional wall-clock runaway timeout in milliseconds enforced via low-overhead Wasmtime
    /// epoch interruption when `release` is `true` (`None` disables the timeout).
    #[serde(default)]
    pub epoch_deadline_ms: Option<u64>,
    /// Pre-populated virtual filesystem files (`path -> bytes`) for `Effect::Fs`.
    #[serde(default)]
    pub fs_files: BTreeMap<String, Vec<u8>>,
    /// When `true`, `fs.write_bytes` and `fs.delete` deterministically return `false`.
    #[serde(default)]
    pub fs_read_only: bool,
    /// Maximum byte size permitted for any single `fs.write_bytes` file.
    #[serde(default = "default_max_payload_bytes")]
    pub fs_max_file_bytes: usize,
    /// Optional real host root directory backing `Effect::Fs` under strict path & symlink
    /// confinement (`None` uses the deterministic in-memory `SimFs` map).
    #[serde(default)]
    pub fs_host_root: Option<PathBuf>,
    /// Optional named multi-root host directory mounts (`prefix -> host_dir`) under strict
    /// path & symlink confinement (e.g. `r0 -> /path/a`, `r1 -> /path/b`).
    #[serde(default)]
    pub fs_host_mounts: BTreeMap<String, PathBuf>,
    /// Deterministic mock HTTP routes keyed by `"GET https://..."`, `"POST https://..."`, or `"https://..."`.
    #[serde(default)]
    pub http_routes: BTreeMap<String, SimHttpResponse>,
    /// Optional scoped host allowlist (lowercase hostnames, e.g. `"api.example.com"`).
    /// When non-empty, requests to any other host return `403` and increment `http_blocked`.
    #[serde(default)]
    pub http_allowed_hosts: BTreeSet<String>,
    /// When `true`, `http.post` is blocked with HTTP `405`.
    #[serde(default)]
    pub http_read_only: bool,
    /// DST fault injection: when `true`, all HTTP requests fail with `503` and empty body.
    #[serde(default)]
    pub http_offline: bool,
    /// Enables live single-hop HTTP/HTTPS transport for `(host http.request ...)` (`false` = offline `SimHttp` only).
    #[serde(default)]
    pub http_live: bool,
    /// Maximum byte size permitted for any HTTP response body.
    #[serde(default = "default_max_payload_bytes")]
    pub http_max_response_bytes: usize,
    /// Pre-populated virtual database key-value entries (`key -> bytes`) for `Effect::Db`.
    #[serde(default)]
    pub db_entries: BTreeMap<String, Vec<u8>>,
    /// Optional scoped key-prefix allowlist (e.g. `"orders:"`, `"tenant_a/"`).
    /// When non-empty, operations outside these prefixes are blocked.
    #[serde(default)]
    pub db_allowed_prefixes: BTreeSet<String>,
    /// When `true`, `db.put` and `db.delete` deterministically return `false`.
    #[serde(default)]
    pub db_read_only: bool,
    /// DST fault injection: when `true`, all `SimDb` operations fail deterministically.
    #[serde(default)]
    pub db_offline: bool,
    /// Maximum byte size permitted for any single `db.put` value.
    #[serde(default = "default_max_payload_bytes")]
    pub db_max_value_bytes: usize,
    /// Maximum byte size permitted for any single `chan.send` stream chunk.
    #[serde(default = "default_max_payload_bytes")]
    pub chan_max_chunk_bytes: usize,
    /// Deterministic mock network peers keyed by `"host:port"` for `Effect::Net`.
    #[serde(default)]
    pub net_peers: BTreeMap<String, SimNetPeer>,
    /// Optional scoped network address allowlist (`"host:port"` or `"host"`).
    /// When non-empty, `net.connect` rejects unlisted addresses with `-1`.
    #[serde(default)]
    pub net_allowed_addrs: BTreeSet<String>,
    /// DST fault injection: when `true`, all `SimNet` operations fail deterministically.
    #[serde(default)]
    pub net_offline: bool,
    /// Maximum byte size permitted for any single `net.send` frame.
    #[serde(default = "default_max_payload_bytes")]
    pub net_max_frame_bytes: usize,
    /// Optional 16-bit capability allowlist enforced at Wasmtime instantiation time
    /// (`1=alloc, 2=io, 4=clock, 8=rng, 16=async, 32=fs, 64=http, 128=db, 256=net, 512=smt, 1024=wasm`).
    /// When `Some(mask)`, host imports outside `mask` are never registered and instantiation fails.
    #[serde(default)]
    pub allowed_effects_mask: Option<u16>,
    /// Z3 binary name or path used by `(host smt.solve ...)` (`Effect::Smt`).
    #[serde(default = "default_smt_z3_binary")]
    pub smt_z3_binary: String,
    /// When `true`, `(host smt.solve ...)` uses Terrane's BLAKE3 `Proved` verdict cache.
    #[serde(default = "default_true")]
    pub smt_use_cache: bool,
    /// Per-query Z3 timeout in milliseconds for `(host smt.solve ...)`.
    #[serde(default = "default_smt_timeout_ms")]
    pub smt_timeout_ms: u32,
    /// DST fault injection: when `true`, `(host smt.solve ...)` fails deterministically without spawning Z3.
    #[serde(default)]
    pub smt_offline: bool,
    /// Current nested `(host wasm.exec ...)` recursion depth (internal guardrail; capped at 4).
    #[serde(default)]
    pub wasm_exec_depth: u8,
    /// Maximum instruction fuel granted to any child module launched by `(host wasm.exec ...)`.
    #[serde(default = "default_wasm_exec_max_fuel")]
    pub wasm_exec_max_fuel: u64,
    /// DST fault injection: when `true`, `(host wasm.exec ...)` fails deterministically.
    #[serde(default)]
    pub wasm_exec_offline: bool,
    /// Optional parsed IR module attached for protocol v2 typed `(host wasm.exec ...)` calls.
    #[serde(skip)]
    pub wasm_exec_typed_module: Option<std::sync::Arc<crate::ir::Module>>,
}

const fn default_max_payload_bytes() -> usize {
    1_048_576
}

fn default_smt_z3_binary() -> String {
    "z3".to_owned()
}

const fn default_true() -> bool {
    true
}

const fn default_smt_timeout_ms() -> u32 {
    5_000
}

const fn default_wasm_exec_max_fuel() -> u64 {
    2_000_000_000
}

impl RunConfig {
    /// Creates a default [`RunConfig`] with an explicit Wasm instruction `fuel_limit`.
    #[must_use]
    pub fn with_fuel(fuel_limit: u64) -> Self {
        Self {
            fuel_limit,
            ..Self::default()
        }
    }

    /// Creates a [`RunConfig`] mounting `root` as `fs_host_root` with `read_only` and `fuel_limit`.
    #[must_use]
    pub fn with_fs_root(root: PathBuf, read_only: bool, fuel_limit: u64) -> Self {
        Self {
            fuel_limit,
            fs_host_root: Some(root),
            fs_read_only: read_only,
            ..Self::default()
        }
    }

    pub(crate) fn for_compiler_driver(
        fs_files: BTreeMap<String, Vec<u8>>,
        z3: &crate::smt::Z3Config,
        fuel_limit: u64,
        smt_offline: bool,
    ) -> Self {
        Self {
            fuel_limit,
            wasm_exec_max_fuel: 4_000_000_000,
            fs_files,
            fs_read_only: true,
            fs_max_file_bytes: 16 * 1024 * 1024,
            allowed_effects_mask: Some(crate::wasm::self_host_orch::CLI_VERIFY_CAP_MASK),
            smt_z3_binary: z3.binary.clone(),
            smt_use_cache: z3.use_cache,
            smt_timeout_ms: z3.timeout_ms,
            smt_offline,
            ..Self::default()
        }
    }
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            seed: 0x5EED_CAFE_1234_5678,
            start_clock: 1_000,
            clock_step: 10,
            fuel_limit: 1_000_000,
            release: false,
            epoch_deadline_ms: None,
            fs_files: BTreeMap::new(),
            fs_read_only: false,
            fs_max_file_bytes: default_max_payload_bytes(),
            fs_host_root: None,
            fs_host_mounts: BTreeMap::new(),
            http_routes: BTreeMap::new(),
            http_allowed_hosts: BTreeSet::new(),
            http_read_only: false,
            http_offline: false,
            http_live: false,
            http_max_response_bytes: default_max_payload_bytes(),
            db_entries: BTreeMap::new(),
            db_allowed_prefixes: BTreeSet::new(),
            db_read_only: false,
            db_offline: false,
            db_max_value_bytes: default_max_payload_bytes(),
            chan_max_chunk_bytes: default_max_payload_bytes(),
            net_peers: BTreeMap::new(),
            net_allowed_addrs: BTreeSet::new(),
            net_offline: false,
            net_max_frame_bytes: default_max_payload_bytes(),
            allowed_effects_mask: None,
            smt_z3_binary: default_smt_z3_binary(),
            smt_use_cache: true,
            smt_timeout_ms: default_smt_timeout_ms(),
            smt_offline: false,
            wasm_exec_depth: 0,
            wasm_exec_max_fuel: default_wasm_exec_max_fuel(),
            wasm_exec_offline: false,
            wasm_exec_typed_module: None,
        }
    }
}

/// Deterministic execution result and resource profile from running a Terrane Wasm module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunResult {
    /// Executed export function name.
    pub function: String,
    /// Return value formatted as a string (`None` for `unit`).
    pub return_value: Option<String>,
    /// Exact Wasm instructions (fuel) consumed.
    pub fuel_consumed: u64,
    /// Captured `io.write_i64` outputs in deterministic order.
    pub io_log: Vec<i64>,
    /// Captured UTF-8 text output from `io.write_bytes`.
    pub stdout: String,
    /// Number of `clock.now` calls made.
    pub clock_reads: u64,
    /// Number of `rng.next_i64` calls made.
    pub rng_draws: u64,
    /// Bytes bump-allocated in linear memory arena (0 if no arena used).
    pub arena_bytes_used: u32,
    /// Number of losing `(race ...)` branches deterministically cancelled.
    #[serde(default)]
    pub async_cancellations: u64,
    /// Number of `fs.read_bytes` calls executed.
    #[serde(default)]
    pub fs_reads: u64,
    /// Number of successful `fs.write_bytes` / `fs.delete` calls executed.
    #[serde(default)]
    pub fs_writes: u64,
    /// Final deterministic virtual filesystem snapshot after execution.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fs_files: BTreeMap<String, Vec<u8>>,
    /// Number of `http.get` / `http.post` calls executed.
    #[serde(default)]
    pub http_requests: u64,
    /// Number of HTTP requests blocked by confinement, read-only mode, or DST offline faults.
    #[serde(default)]
    pub http_blocked: u64,
    /// Number of `db.get` calls executed.
    #[serde(default)]
    pub db_reads: u64,
    /// Number of successful `db.put` / `db.delete` calls executed.
    #[serde(default)]
    pub db_writes: u64,
    /// Number of database operations blocked by prefix confinement, read-only mode, or DST faults.
    #[serde(default)]
    pub db_blocked: u64,
    /// Final deterministic virtual database snapshot after execution.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub db_entries: BTreeMap<String, Vec<u8>>,
    /// Number of successful `chan.send` stream pushes executed.
    #[serde(default)]
    pub chan_sends: u64,
    /// Number of successful `chan.recv` stream pops executed.
    #[serde(default)]
    pub chan_recvs: u64,
    /// Number of backpressure/closed/oversized rejections on `chan.send`.
    #[serde(default)]
    pub chan_backpressure: u64,
    /// Number of successful `net.connect` calls executed.
    #[serde(default)]
    pub net_connects: u64,
    /// Number of delivered `net.send` frames.
    #[serde(default)]
    pub net_sends: u64,
    /// Number of received `net.recv` frames.
    #[serde(default)]
    pub net_recvs: u64,
    /// Number of `net.send` frames dropped by deterministic DST fault injection.
    #[serde(default)]
    pub net_drops: u64,
    /// Number of `SimNet` calls blocked by address confinement, invalid address, or offline mode.
    #[serde(default)]
    pub net_blocked: u64,
}
