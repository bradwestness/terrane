//! Canonical WIT host capability import catalog mapping Terrane Core `env::<op>`
//! imports to WIT kebab-case signatures and runtime capability masks.

use crate::wasm::component_abi::{CabType, MAX_FLAT_RESULTS};

/// Static descriptor mapping a Terrane Core `env::<core_name>` capability import to its
/// Canonical WIT import name, capability mask bit, and typed signature.
#[derive(Debug, Clone)]
pub struct HostCapSpec {
    /// Core import name under `"env"` (e.g. `"io.write_bytes"`).
    pub core_name: &'static str,
    /// Canonical WIT import name (e.g. `"io-write-bytes"`), matching `emit_wit`.
    pub wit_name: &'static str,
    /// Capability bitmask (matches `crate::wasm::sandbox::import_capability`).
    pub cap_bit: u16,
    /// Human-readable capability name.
    pub cap_name: &'static str,
    /// Ordered `(wit_param_name, param_type)` list.
    pub params: Vec<(&'static str, CabType)>,
    /// Return type (`CabType::Unit` for void).
    pub ret: CabType,
}

impl HostCapSpec {
    /// Returns `true` iff lowering this host import requires guest `memory` and `cabi_realloc`.
    #[must_use]
    pub fn needs_memory(&self) -> bool {
        self.params.iter().any(|(_, t)| t.uses_memory())
            || self.ret.uses_memory()
            || self.ret.layout().flat.len() > MAX_FLAT_RESULTS
    }
}

/// Looks up the WIT descriptor for a Terrane Core `env::<core_name>` host import.
#[must_use]
pub fn lookup_host_cap_by_core(core_name: &str) -> Option<HostCapSpec> {
    all_host_cap_specs()
        .into_iter()
        .find(|s| s.core_name == core_name)
}

/// Looks up the WIT descriptor for a Canonical WIT host import name (e.g. `"io-write-bytes"`).
#[must_use]
pub fn lookup_host_cap_by_wit(wit_name: &str) -> Option<HostCapSpec> {
    all_host_cap_specs()
        .into_iter()
        .find(|s| s.wit_name == wit_name)
}

fn cap(
    core_name: &'static str,
    wit_name: &'static str,
    cap_bit: u16,
    cap_name: &'static str,
    params: Vec<(&'static str, CabType)>,
    ret: CabType,
) -> HostCapSpec {
    HostCapSpec {
        core_name,
        wit_name,
        cap_bit,
        cap_name,
        params,
        ret,
    }
}

/// Returns all standard Terrane host capability descriptors in canonical order.
#[must_use]
pub fn all_host_cap_specs() -> Vec<HostCapSpec> {
    let mut specs = core_cap_specs();
    specs.extend(fs_http_cap_specs());
    specs.extend(db_net_cap_specs());
    specs
}

fn core_cap_specs() -> Vec<HostCapSpec> {
    use CabType::{Bool, ListU8, S64, Unit};
    vec![
        cap(
            "io.write_i64",
            "io-write-i64",
            2,
            "io",
            vec![("value", S64)],
            Unit,
        ),
        cap(
            "io.write_bytes",
            "io-write-bytes",
            2,
            "io",
            vec![("data", ListU8)],
            Unit,
        ),
        cap("clock.now", "clock-now", 4, "clock", vec![], S64),
        cap("rng.next_i64", "rng-next-i64", 8, "rng", vec![], S64),
        cap(
            "async.sleep_ms",
            "async-sleep-ms",
            16,
            "async",
            vec![("ms", S64)],
            Unit,
        ),
        cap("async.yield", "async-yield", 16, "async", vec![], Unit),
        cap("chan.new", "chan-new", 16, "async", vec![("cap", S64)], S64),
        cap(
            "chan.send",
            "chan-send",
            16,
            "async",
            vec![("ch", S64), ("chunk", ListU8)],
            Bool,
        ),
        cap(
            "chan.recv",
            "chan-recv",
            16,
            "async",
            vec![("ch", S64)],
            ListU8,
        ),
        cap(
            "chan.close",
            "chan-close",
            16,
            "async",
            vec![("ch", S64)],
            Unit,
        ),
        cap("chan.len", "chan-len", 16, "async", vec![("ch", S64)], S64),
        cap(
            "chan.is_closed",
            "chan-is-closed",
            16,
            "async",
            vec![("ch", S64)],
            Bool,
        ),
    ]
}

fn fs_http_cap_specs() -> Vec<HostCapSpec> {
    use CabType::{Bool, ListU8, S64};
    vec![
        cap(
            "fs.exists",
            "fs-exists",
            32,
            "fs",
            vec![("path", ListU8)],
            Bool,
        ),
        cap(
            "fs.read_bytes",
            "fs-read-bytes",
            32,
            "fs",
            vec![("path", ListU8)],
            ListU8,
        ),
        cap(
            "fs.write_bytes",
            "fs-write-bytes",
            32,
            "fs",
            vec![("path", ListU8), ("data", ListU8)],
            Bool,
        ),
        cap(
            "fs.delete",
            "fs-delete",
            32,
            "fs",
            vec![("path", ListU8)],
            Bool,
        ),
        cap(
            "http.get",
            "http-get",
            64,
            "http",
            vec![("url", ListU8)],
            ListU8,
        ),
        cap(
            "http.post",
            "http-post",
            64,
            "http",
            vec![("url", ListU8), ("body", ListU8)],
            ListU8,
        ),
        cap(
            "http.last_status",
            "http-last-status",
            64,
            "http",
            vec![],
            S64,
        ),
    ]
}

fn db_net_cap_specs() -> Vec<HostCapSpec> {
    use CabType::{Bool, ListU8, S64, Unit};
    vec![
        cap("db.has", "db-has", 128, "db", vec![("key", ListU8)], Bool),
        cap("db.get", "db-get", 128, "db", vec![("key", ListU8)], ListU8),
        cap(
            "db.put",
            "db-put",
            128,
            "db",
            vec![("key", ListU8), ("value", ListU8)],
            Bool,
        ),
        cap(
            "db.delete",
            "db-delete",
            128,
            "db",
            vec![("key", ListU8)],
            Bool,
        ),
        cap(
            "net.connect",
            "net-connect",
            256,
            "net",
            vec![("addr", ListU8)],
            S64,
        ),
        cap(
            "net.send",
            "net-send",
            256,
            "net",
            vec![("sock", S64), ("data", ListU8)],
            Bool,
        ),
        cap(
            "net.recv",
            "net-recv",
            256,
            "net",
            vec![("sock", S64)],
            ListU8,
        ),
        cap(
            "net.close",
            "net-close",
            256,
            "net",
            vec![("sock", S64)],
            Unit,
        ),
    ]
}
