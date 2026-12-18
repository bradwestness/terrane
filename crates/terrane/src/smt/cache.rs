//! Sound BLAKE3-keyed cache for Z3 `unsat` (`Proved`) verdicts.
//!
//! An `unsat` verdict for a self-contained SMT-LIB2 script is mathematically immutable
//! across timeouts and runs for a given Z3 binary version. Only `Proved` verdicts are
//! cached; `Counterexample` and `Unknown` outcomes are always re-solved live.

use crate::smt::SmtError;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

const CACHE_DOMAIN: &[u8] = b"terrane-z3-proved-v1\0";

static VERSION_CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
static MEMORY_PROVED: OnceLock<Mutex<HashSet<[u8; 32]>>> = OnceLock::new();

/// Computes the deterministic BLAKE3 cache key for a Z3 version banner and SMT-LIB2 script.
#[must_use]
pub fn proof_cache_key(z3_version: &str, script: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(CACHE_DOMAIN);
    hasher.update(z3_version.as_bytes());
    hasher.update(&[0]);
    hasher.update(script.as_bytes());
    *hasher.finalize().as_bytes()
}

/// Returns `true` when `TERRANE_NO_Z3_CACHE` disables proof caching.
#[must_use]
pub fn disabled_by_env() -> bool {
    std::env::var("TERRANE_NO_Z3_CACHE")
        .is_ok_and(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
}

/// Probes and caches `z3 --version` for the configured binary path.
///
/// Fails with [`SmtError::SpawnFailed`] if the binary cannot be spawned so invalid
/// solver paths are never masked by cache hits.
pub fn probe_z3_version(binary: &str) -> Result<String, SmtError> {
    let table = VERSION_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = table.lock()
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
    if let Ok(mut guard) = table.lock() {
        guard.insert(binary.to_owned(), ver.clone());
    }
    Ok(ver)
}

/// Returns `true` if `key` is already known to be `Proved` in memory or on disk.
#[must_use]
pub fn is_proved_cached(key: [u8; 32]) -> bool {
    let mem = MEMORY_PROVED.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(guard) = mem.lock()
        && guard.contains(&key)
    {
        return true;
    }

    let Some(path) = disk_entry_path(key) else {
        return false;
    };
    if path.is_file() {
        if let Ok(mut guard) = mem.lock() {
            guard.insert(key);
        }
        return true;
    }
    false
}

/// Records a verified `Proved` (`unsat`) key into both memory and disk caches.
pub fn record_proved_cached(key: [u8; 32]) {
    let mem = MEMORY_PROVED.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut guard) = mem.lock() {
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

fn cache_root_dir() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("TERRANE_Z3_CACHE")
        && !explicit.trim().is_empty()
    {
        return Some(PathBuf::from(explicit));
    }
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("terrane").join("z3-proved-v1"));
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return Some(
            PathBuf::from(home)
                .join(".cache")
                .join("terrane")
                .join("z3-proved-v1"),
        );
    }
    None
}

fn disk_entry_path(key: [u8; 32]) -> Option<PathBuf> {
    let root = cache_root_dir()?;
    let hex = blake3::Hash::from_bytes(key).to_hex();
    let hex_str = hex.as_str();
    Some(root.join(&hex_str[..2]).join(format!("{hex_str}.ok")))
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
    pub status: crate::smt::ObligationStatus,
    /// Witness parameter values if `Counterexample`.
    pub counterexample: Option<std::collections::BTreeMap<String, String>>,
    /// Wall-clock Z3 solve time for this obligation in milliseconds (`0` on BLAKE3 cache hit).
    pub elapsed_ms: u64,
}

/// Executes a single [`SmtQuery`] against the persistent Z3 worker pool.
pub fn run_z3_query(
    query: &SmtQuery,
    config: &Z3Config,
) -> Result<SolverOutcome, crate::smt::SmtError> {
    crate::smt::pool::run_pooled_query(query, config)
}

pub(crate) fn parse_get_value(
    stdout: &str,
    symbols: &[(String, String)],
) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    let rest: String = stdout.lines().skip(1).collect::<Vec<_>>().join(" ");
    for (display_name, smt_name) in symbols {
        let needle = format!("({smt_name} ");
        if let Some(start) = rest.find(&needle) {
            let extracted = extract_balanced_value(&rest[start + needle.len()..]);
            map.insert(display_name.clone(), normalize_smt_value(&extracted));
        }
    }
    map
}

fn extract_balanced_value(s: &str) -> String {
    let trimmed = s.trim_start();
    if trimmed.starts_with('(') {
        let (mut depth, mut out) = (0usize, String::new());
        for ch in trimmed.chars() {
            out.push(ch);
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        out
    } else {
        trimmed
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != ')')
            .collect()
    }
}

fn normalize_smt_value(raw: &str) -> String {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix("(- ").and_then(|v| v.strip_suffix(')')) {
        return format!("-{}", inner.trim());
    }
    if let Some(hex) = s.strip_prefix("#x")
        && hex.len() == 16
        && let Ok(bits) = u64::from_str_radix(hex, 16)
    {
        return i64::from_ne_bytes(bits.to_ne_bytes()).to_string();
    }
    if let Some(bin) = s.strip_prefix("#b")
        && bin.len() == 64
        && let Ok(bits) = u64::from_str_radix(bin, 2)
    {
        return i64::from_ne_bytes(bits.to_ne_bytes()).to_string();
    }
    s.to_owned()
}
