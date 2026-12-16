//! Deterministic virtualized key-value/table database (`SimDb`) capability host for `Effect::Db`.
//!
//! Provides zero-ambient-connection in-memory database storage with strict key sanitization,
//! prefix confinement (`db_allowed_prefixes`), read-only mode, value-size quotas, and DST
//! offline fault injection.

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use std::collections::{BTreeMap, BTreeSet};
use wasmtime::{Caller, Linker};

/// Maximum allowed virtual database key length in bytes.
const MAX_KEY_BYTES: usize = 256;

/// Deterministic in-memory virtual database state attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct DbHostState {
    pub(crate) entries: BTreeMap<String, Vec<u8>>,
    pub(crate) allowed_prefixes: BTreeSet<String>,
    pub(crate) read_only: bool,
    pub(crate) offline: bool,
    pub(crate) max_value_bytes: usize,
    pub(crate) reads: u64,
    pub(crate) writes: u64,
    pub(crate) blocked: u64,
}

impl DbHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        let mut entries = BTreeMap::new();
        for (k, v) in &cfg.db_entries {
            if let Some(clean) = sanitize_db_key(k) {
                entries.insert(clean, v.clone());
            }
        }
        Self {
            entries,
            allowed_prefixes: cfg.db_allowed_prefixes.clone(),
            read_only: cfg.db_read_only,
            offline: cfg.db_offline,
            max_value_bytes: cfg.db_max_value_bytes,
            reads: 0,
            writes: 0,
            blocked: 0,
        }
    }

    fn is_prefix_allowed(&self, key: &str) -> bool {
        self.allowed_prefixes.is_empty()
            || self
                .allowed_prefixes
                .iter()
                .any(|prefix| key.starts_with(prefix))
    }
}

/// Validates a namespaced virtual database key (e.g. `"users:42"`, `"orders/2026/inv-1"`).
///
/// Rejects empty or oversized (`> 256` bytes) keys, control characters/whitespace/NUL,
/// backslashes, `..` traversal sequences, and leading/trailing `:` or `/`.
#[must_use]
pub fn sanitize_db_key(raw: &str) -> Option<String> {
    if raw.is_empty()
        || raw.len() > MAX_KEY_BYTES
        || raw.starts_with(':')
        || raw.ends_with(':')
        || raw.starts_with('/')
        || raw.ends_with('/')
        || raw.contains('\\')
        || raw.contains("..")
        || raw.bytes().any(|b| b <= 0x20 || b == 0x7F)
    {
        return None;
    }
    Some(raw.to_owned())
}

fn read_sanitized_db_key(
    caller: &mut Caller<'_, VirtualHost>,
    key_handle: i64,
    op_name: &str,
) -> wasmtime::Result<Option<String>> {
    let raw = read_guest_bytes(caller, key_handle, op_name)?;
    let Ok(key_str) = std::str::from_utf8(&raw) else {
        caller.data_mut().db_state.blocked += 1;
        return Ok(None);
    };
    let Some(clean) = sanitize_db_key(key_str) else {
        caller.data_mut().db_state.blocked += 1;
        return Ok(None);
    };
    Ok(Some(clean))
}

/// Registers `env.db.{has, get, put, delete}` on the Wasmtime linker.
pub(crate) fn register_db_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "db.has",
            |mut caller: Caller<'_, VirtualHost>, key_handle: i64| -> wasmtime::Result<i32> {
                let Some(clean) = read_sanitized_db_key(&mut caller, key_handle, "db.has")? else {
                    return Ok(0);
                };
                let db = &mut caller.data_mut().db_state;
                if db.offline || !db.is_prefix_allowed(&clean) {
                    db.blocked += 1;
                    return Ok(0);
                }
                Ok(i32::from(db.entries.contains_key(&clean)))
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "db.get",
            |mut caller: Caller<'_, VirtualHost>, key_handle: i64| -> wasmtime::Result<i64> {
                let Some(clean) = read_sanitized_db_key(&mut caller, key_handle, "db.get")? else {
                    return alloc_guest_bytes(&mut caller, &[], "db.get");
                };
                let data = {
                    let db = &mut caller.data_mut().db_state;
                    if db.offline || !db.is_prefix_allowed(&clean) {
                        db.blocked += 1;
                        Vec::new()
                    } else {
                        db.reads += 1;
                        db.entries.get(&clean).cloned().unwrap_or_default()
                    }
                };
                alloc_guest_bytes(&mut caller, &data, "db.get")
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "db.put",
            |mut caller: Caller<'_, VirtualHost>,
             key_handle: i64,
             val_handle: i64|
             -> wasmtime::Result<i32> {
                let Some(clean) = read_sanitized_db_key(&mut caller, key_handle, "db.put")? else {
                    // Still validate value handle bounds so out-of-bounds handles always trap.
                    let _ = read_guest_bytes(&mut caller, val_handle, "db.put")?;
                    return Ok(0);
                };
                let val = read_guest_bytes(&mut caller, val_handle, "db.put")?;
                let db = &mut caller.data_mut().db_state;
                if db.offline
                    || db.read_only
                    || !db.is_prefix_allowed(&clean)
                    || val.len() > db.max_value_bytes
                {
                    db.blocked += 1;
                    return Ok(0);
                }
                db.writes += 1;
                db.entries.insert(clean, val);
                Ok(1)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "db.delete",
            |mut caller: Caller<'_, VirtualHost>, key_handle: i64| -> wasmtime::Result<i32> {
                let Some(clean) = read_sanitized_db_key(&mut caller, key_handle, "db.delete")?
                else {
                    return Ok(0);
                };
                let db = &mut caller.data_mut().db_state;
                if db.offline || db.read_only || !db.is_prefix_allowed(&clean) {
                    db.blocked += 1;
                    return Ok(0);
                }
                if db.entries.remove(&clean).is_some() {
                    db.writes += 1;
                    Ok(1)
                } else {
                    Ok(0)
                }
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::sanitize_db_key;

    #[test]
    fn sanitize_db_key_rejects_traversal_and_control_chars() {
        assert_eq!(
            sanitize_db_key("tenant_a:orders/2026"),
            Some("tenant_a:orders/2026".to_owned())
        );
        assert_eq!(sanitize_db_key(""), None);
        assert_eq!(sanitize_db_key(":leading"), None);
        assert_eq!(sanitize_db_key("trailing:"), None);
        assert_eq!(sanitize_db_key("../escape"), None);
        assert_eq!(sanitize_db_key("has space"), None);
        assert_eq!(sanitize_db_key("bad\\slash"), None);
    }
}
