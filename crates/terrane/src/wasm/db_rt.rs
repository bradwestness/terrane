//! Deterministic virtualized key-value database (`SimDb`) capability host for `Effect::Db`.

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::{VirtualHost, wrap_env};
use std::collections::{BTreeMap, BTreeSet};
use wasmtime::{Caller, Linker};

const MAX_KEY_BYTES: usize = 256;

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
        let entries = cfg
            .db_entries
            .iter()
            .filter_map(|(k, v)| sanitize_db_key(k).map(|c| (c, v.clone())))
            .collect();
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

    fn clean_allowed(&mut self, raw: &[u8]) -> Option<String> {
        let clean = std::str::from_utf8(raw).ok().and_then(sanitize_db_key);
        let ok = clean.as_deref().is_some_and(|k| {
            !self.offline
                && (self.allowed_prefixes.is_empty()
                    || self.allowed_prefixes.iter().any(|p| k.starts_with(p)))
        });
        if ok {
            clean
        } else {
            self.blocked += 1;
            None
        }
    }

    pub(crate) fn has(&mut self, raw: &[u8]) -> bool {
        self.clean_allowed(raw)
            .is_some_and(|k| self.entries.contains_key(&k))
    }

    pub(crate) fn get(&mut self, raw: &[u8]) -> Vec<u8> {
        let Some(k) = self.clean_allowed(raw) else {
            return Vec::new();
        };
        self.reads += 1;
        self.entries.get(&k).cloned().unwrap_or_default()
    }

    pub(crate) fn put(&mut self, raw: &[u8], val: Vec<u8>) -> bool {
        let Some(k) = self.clean_allowed(raw) else {
            return false;
        };
        if self.read_only || val.len() > self.max_value_bytes {
            self.blocked += 1;
            return false;
        }
        self.writes += 1;
        self.entries.insert(k, val);
        true
    }

    pub(crate) fn delete(&mut self, raw: &[u8]) -> bool {
        let Some(k) = self.clean_allowed(raw) else {
            return false;
        };
        if self.read_only {
            self.blocked += 1;
            return false;
        }
        let ok = self.entries.remove(&k).is_some();
        if ok {
            self.writes += 1;
        }
        ok
    }
}

/// Validates a namespaced virtual database key (e.g. `"users:42"`, `"orders/2026/inv-1"`).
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

pub(crate) fn register_db_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "db.has",
        |mut c: Caller<'_, VirtualHost>, kh: i64| -> wasmtime::Result<i32> {
            let raw = read_guest_bytes(&mut c, kh, "db.has")?;
            Ok(i32::from(c.data_mut().db_state.has(&raw)))
        },
    )?;
    wrap_env(
        linker,
        "db.get",
        |mut c: Caller<'_, VirtualHost>, kh: i64| -> wasmtime::Result<i64> {
            let raw = read_guest_bytes(&mut c, kh, "db.get")?;
            let data = c.data_mut().db_state.get(&raw);
            alloc_guest_bytes(&mut c, &data, "db.get")
        },
    )?;
    wrap_env(
        linker,
        "db.put",
        |mut c: Caller<'_, VirtualHost>, kh: i64, vh: i64| -> wasmtime::Result<i32> {
            let raw = read_guest_bytes(&mut c, kh, "db.put")?;
            let val = read_guest_bytes(&mut c, vh, "db.put")?;
            Ok(i32::from(c.data_mut().db_state.put(&raw, val)))
        },
    )?;
    wrap_env(
        linker,
        "db.delete",
        |mut c: Caller<'_, VirtualHost>, kh: i64| -> wasmtime::Result<i32> {
            let raw = read_guest_bytes(&mut c, kh, "db.delete")?;
            Ok(i32::from(c.data_mut().db_state.delete(&raw)))
        },
    )
}
