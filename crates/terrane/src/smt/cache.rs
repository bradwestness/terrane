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

#[cfg(test)]
mod tests {
    use super::proof_cache_key;

    #[test]
    fn proof_cache_key_is_deterministic_and_version_scoped() {
        let a = proof_cache_key("Z3 version 4.13.0", "(assert false)\n(check-sat)");
        let b = proof_cache_key("Z3 version 4.13.0", "(assert false)\n(check-sat)");
        let c = proof_cache_key("Z3 version 4.14.0", "(assert false)\n(check-sat)");
        let d = proof_cache_key("Z3 version 4.13.0", "(assert true)\n(check-sat)");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }
}
