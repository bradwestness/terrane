//! Persistent `z3 -in -smt2` worker with `(reset)` reuse, hard wall-clock timeout watchdog,
//! and sound BLAKE3-keyed `Proved` (`unsat`) verdict cache.

use crate::smt::{ObligationStatus, SmtError};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const CACHE_DOMAIN: &[u8] = b"terrane-z3-proved-v1\0";
const STATUS_SENTINEL: &str = "__TERRANE_STATUS_END__";
const MODEL_SENTINEL: &str = "__TERRANE_MODEL_END__";

static VERSION_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static MEMORY_PROVED: LazyLock<Mutex<HashSet<[u8; 32]>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

/// Computes the deterministic BLAKE3 cache key for a Z3 version banner and SMT-LIB2 script.
#[must_use]
pub fn proof_cache_key(z3_version: &str, script: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(CACHE_DOMAIN);
    h.update(z3_version.as_bytes());
    h.update(&[0]);
    h.update(script.as_bytes());
    *h.finalize().as_bytes()
}

/// Returns `true` when `TERRANE_NO_Z3_CACHE` disables proof caching.
#[must_use]
pub fn disabled_by_env() -> bool {
    std::env::var("TERRANE_NO_Z3_CACHE")
        .is_ok_and(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
}

/// Probes and caches `z3 --version` for the configured binary path.
pub fn probe_z3_version(binary: &str) -> Result<String, SmtError> {
    if let Ok(guard) = VERSION_CACHE.lock()
        && let Some(ver) = guard.get(binary)
    {
        return Ok(ver.clone());
    }
    let output = Command::new(binary)
        .arg("--version")
        .output()
        .map_err(|source| SmtError::SpawnFailed {
            binary: binary.to_owned(),
            source,
        })?;
    let ver = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if let Ok(mut guard) = VERSION_CACHE.lock() {
        guard.insert(binary.to_owned(), ver.clone());
    }
    Ok(ver)
}

/// Returns `true` if `key` is already known to be `Proved` in memory or on disk.
#[must_use]
pub fn is_proved_cached(key: [u8; 32]) -> bool {
    if let Ok(guard) = MEMORY_PROVED.lock()
        && guard.contains(&key)
    {
        return true;
    }
    let Some(path) = disk_entry_path(key) else {
        return false;
    };
    if path.is_file() {
        if let Ok(mut guard) = MEMORY_PROVED.lock() {
            guard.insert(key);
        }
        return true;
    }
    false
}

/// Records a verified `Proved` (`unsat`) key into both memory and disk caches.
pub fn record_proved_cached(key: [u8; 32]) {
    if let Ok(mut guard) = MEMORY_PROVED.lock() {
        guard.insert(key);
    }
    let Some(path) = disk_entry_path(key) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&path);
}

fn disk_entry_path(key: [u8; 32]) -> Option<PathBuf> {
    let root = crate::spec::oci::resolve_cache_dir("TERRANE_Z3_CACHE", "z3-proved-v1")?;
    let hex = blake3::Hash::from_bytes(key).to_hex();
    let s = hex.as_str();
    Some(root.join(&s[..2]).join(format!("{s}.ok")))
}

/// Configuration for the Z3 SMT solver process.
#[derive(Debug, Clone)]
pub struct Z3Config {
    /// Path or command name for the Z3 executable (default: `"z3"`).
    pub binary: String,
    /// Per-query timeout in milliseconds.
    pub timeout_ms: u32,
    /// Enable BLAKE3-keyed caching of `Proved` (`unsat`) verdicts (default: `true`).
    pub use_cache: bool,
}

impl Default for Z3Config {
    fn default() -> Self {
        Self {
            binary: "z3".to_owned(),
            timeout_ms: 5_000,
            use_cache: true,
        }
    }
}

/// Self-contained SMT-LIB2 query for a single proof obligation.
#[derive(Debug, Clone)]
pub struct SmtQuery {
    /// Function being verified.
    pub function: String,
    /// Kind of obligation.
    pub kind: String,
    /// Description of what is being proved.
    pub description: String,
    /// Source span.
    pub span: crate::ir::Span,
    /// Complete SMT-LIB2 script ending with `(check-sat)`.
    pub script: String,
    /// SMT symbol names to inspect for counterexample values when `sat`.
    pub witness_symbols: Vec<(String, String)>,
}

/// Raw result parsed from Z3 stdout.
#[derive(Debug, Clone)]
pub struct SolverOutcome {
    /// Proof status.
    pub status: ObligationStatus,
    /// Witness parameter values if `Counterexample`.
    pub counterexample: Option<BTreeMap<String, String>>,
    /// Wall-clock Z3 solve time for this obligation in milliseconds (`0` on BLAKE3 cache hit).
    pub elapsed_ms: u64,
}

pub(crate) fn parse_get_value(
    stdout: &str,
    symbols: &[(String, String)],
) -> BTreeMap<String, String> {
    let mut w = crate::wasm::tlv::TlvWriter::with_capacity(stdout.len() + symbols.len() * 32 + 16);
    w.push_u32_str(stdout);
    w.push_str_pairs(symbols.iter().map(|(d, s)| (d, s)));
    let Ok(raw) = crate::wasm::call_cli_bytes(
        "smt_parse_get_value",
        &[crate::wasm::WasmArg::Bytes(&w.into_vec())],
        10_000_000,
    ) else {
        return BTreeMap::new();
    };
    crate::wasm::tlv::TlvReader::new(&raw, "smt_parse_get_value")
        .read_str_map()
        .unwrap_or_default()
}

pub(crate) fn hard_query_timeout(timeout_ms: u32) -> Duration {
    Duration::from_millis(u64::from(timeout_ms).saturating_mul(3).max(250))
}

pub(crate) enum WorkerErr {
    HardTimeout,
    Broken(std::io::Error),
    Protocol(String),
}

pub(crate) struct Z3Worker {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    rx: Receiver<std::io::Result<String>>,
    pub(crate) tainted: bool,
}

impl Z3Worker {
    pub(crate) fn spawn(binary: &str) -> Result<Self, SmtError> {
        let mut child = Command::new(binary)
            .args(["-in", "-smt2"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| SmtError::SpawnFailed {
                binary: binary.to_owned(),
                source,
            })?;
        let stdin = child.stdin.take().ok_or_else(|| {
            SmtError::SolverProtocol(format!("failed to capture stdin for '{binary}'"))
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            SmtError::SolverProtocol(format!("failed to capture stdout for '{binary}'"))
        })?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) if tx.send(Ok(line.clone())).is_err() => break,
                    Ok(_) => {}
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                }
            }
        });
        Ok(Self {
            child,
            stdin: BufWriter::new(stdin),
            rx,
            tainted: false,
        })
    }

    pub(crate) fn run_query(
        &mut self,
        query: &SmtQuery,
        timeout_ms: u32,
    ) -> Result<SolverOutcome, WorkerErr> {
        let script = query.script.trim_end();
        if !script.contains("(check-sat)") {
            return Err(WorkerErr::Protocol(format!(
                "truncated SMT-LIB2 script for '{}' ({} at {}:{}) missing (check-sat)",
                query.function, query.kind, query.span.line, query.span.col
            )));
        }
        let deadline = Instant::now() + hard_query_timeout(timeout_ms);
        writeln!(
            self.stdin,
            "(reset)\n(set-option :timeout {timeout_ms})\n{script}\n(echo \"{STATUS_SENTINEL}\")",
        )
        .and_then(|()| self.stdin.flush())
        .map_err(WorkerErr::Broken)?;

        let lines = self.read_until_sentinel(STATUS_SENTINEL, deadline)?;
        if let Some(err_line) = lines.iter().find(|l| l.starts_with("(error")) {
            self.tainted = true;
            return Err(WorkerErr::Protocol(format!(
                "Z3 error: {}",
                err_line.trim()
            )));
        }
        let verdict = lines
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        let mk = |status, counterexample| {
            Ok(SolverOutcome {
                status,
                counterexample,
                elapsed_ms: 0,
            })
        };
        match verdict {
            "unsat" => mk(ObligationStatus::Proved, None),
            "unknown" => mk(ObligationStatus::Unknown, None),
            "sat" => {
                let model = if query.witness_symbols.is_empty() {
                    BTreeMap::new()
                } else {
                    self.fetch_witness_model(&query.witness_symbols, deadline)?
                };
                mk(ObligationStatus::Counterexample, Some(model))
            }
            other => {
                self.tainted = true;
                Err(WorkerErr::Protocol(format!(
                    "unexpected Z3 response '{other}' for '{}' ({} at {}:{})",
                    query.function, query.kind, query.span.line, query.span.col
                )))
            }
        }
    }

    fn fetch_witness_model(
        &mut self,
        symbols: &[(String, String)],
        deadline: Instant,
    ) -> Result<BTreeMap<String, String>, WorkerErr> {
        let names: Vec<&str> = symbols.iter().map(|(_, s)| s.as_str()).collect();
        writeln!(
            self.stdin,
            "(get-value ({}))\n(echo \"{MODEL_SENTINEL}\")",
            names.join(" ")
        )
        .and_then(|()| self.stdin.flush())
        .map_err(WorkerErr::Broken)?;
        let model_lines = self.read_until_sentinel(MODEL_SENTINEL, deadline)?;
        Ok(parse_get_value(
            &format!("sat\n{}", model_lines.join("\n")),
            symbols,
        ))
    }

    fn read_until_sentinel(
        &mut self,
        sentinel: &str,
        deadline: Instant,
    ) -> Result<Vec<String>, WorkerErr> {
        let mut collected = Vec::new();
        loop {
            let received = deadline
                .checked_duration_since(Instant::now())
                .map_or(Err(RecvTimeoutError::Timeout), |rem| {
                    self.rx.recv_timeout(rem)
                });
            match received {
                Ok(Ok(line)) => {
                    let trimmed = line.trim();
                    if trimmed.trim_matches('"') == sentinel {
                        return Ok(collected);
                    }
                    collected.push(trimmed.to_owned());
                }
                Ok(Err(io_err)) => {
                    self.tainted = true;
                    return Err(WorkerErr::Broken(io_err));
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.tainted = true;
                    let _ = self.child.kill();
                    return Err(WorkerErr::HardTimeout);
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.tainted = true;
                    return Err(WorkerErr::Broken(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "Z3 process exited unexpectedly",
                    )));
                }
            }
        }
    }
}

impl Drop for Z3Worker {
    fn drop(&mut self) {
        let _ = self.stdin.flush();
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
