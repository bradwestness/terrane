//! Capability-confined Wasmtime host linker construction and import verification.

use crate::wasm::async_rt::register_async_host_fns;
use crate::wasm::chan_rt::register_chan_host_fns;
use crate::wasm::db_rt::register_db_host_fns;
use crate::wasm::fs_rt::register_fs_host_fns;
use crate::wasm::host_config::RuntimeError;
use crate::wasm::http_rt::register_http_host_fns;
use crate::wasm::net_rt::register_net_host_fns;
use crate::wasm::runtime::VirtualHost;
use crate::wasm::smt_rt::register_smt_host_fns;
use crate::wasm::wasm_exec_rt::register_wasm_exec_host_fns;
use wasmtime::{Caller, Engine, Linker, Module};

/// Maps a host import `(module, name)` to its capability bit and human-readable name.
pub(crate) fn import_capability(module: &str, name: &str) -> Option<(u16, &'static str)> {
    if module != "env" {
        return None;
    }
    if name.starts_with("io.") {
        Some((2, "io"))
    } else if name.starts_with("clock.") {
        Some((4, "clock"))
    } else if name.starts_with("rng.") {
        Some((8, "rng"))
    } else if name.starts_with("async.") || name.starts_with("chan.") {
        Some((16, "async"))
    } else if name.starts_with("fs.") {
        Some((32, "fs"))
    } else if name.starts_with("http.") {
        Some((64, "http"))
    } else if name.starts_with("db.") {
        Some((128, "db"))
    } else if name.starts_with("net.") {
        Some((256, "net"))
    } else if name.starts_with("smt.") {
        Some((512, "smt"))
    } else if name.starts_with("wasm.") {
        Some((1024, "wasm"))
    } else {
        None
    }
}

/// Validates that every import declared by `module` is allowed by `allowed_mask`.
pub(crate) fn verify_module_imports(
    module: &Module,
    allowed_mask: u16,
) -> Result<(), RuntimeError> {
    for imp in module.imports() {
        match import_capability(imp.module(), imp.name()) {
            Some((bit, cap)) if (allowed_mask & bit) == 0 => {
                return Err(RuntimeError::CapabilityDenied {
                    capability: cap.to_owned(),
                    import: format!("{}::{}", imp.module(), imp.name()),
                });
            }
            None => {
                return Err(RuntimeError::CapabilityDenied {
                    capability: "unknown".to_owned(),
                    import: format!("{}::{}", imp.module(), imp.name()),
                });
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Builds a Wasmtime `Linker` registering only host capabilities allowed by `allowed_mask`
/// (`None` registers all virtualized capabilities).
pub(crate) fn build_host_linker_for_mask(
    engine: &Engine,
    allowed_mask: Option<u16>,
) -> Result<Linker<VirtualHost>, RuntimeError> {
    let allow = |bit: u16| allowed_mask.is_none_or(|m| (m & bit) != 0);
    let mut linker: Linker<VirtualHost> = Linker::new(engine);
    if allow(2) {
        register_io_host_fns(&mut linker)?;
    }
    if allow(4) {
        linker
            .func_wrap("env", "clock.now", |mut caller: Caller<'_, VirtualHost>| {
                caller.data_mut().tick_clock()
            })
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    }
    if allow(8) {
        linker
            .func_wrap(
                "env",
                "rng.next_i64",
                |mut caller: Caller<'_, VirtualHost>| caller.data_mut().next_rng(),
            )
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    }
    if allow(16) {
        register_async_host_fns(&mut linker)?;
        register_chan_host_fns(&mut linker)?;
    }
    if allow(32) {
        register_fs_host_fns(&mut linker)?;
    }
    if allow(64) {
        register_http_host_fns(&mut linker)?;
    }
    if allow(128) {
        register_db_host_fns(&mut linker)?;
    }
    if allow(256) {
        register_net_host_fns(&mut linker)?;
    }
    if allow(512) {
        register_smt_host_fns(&mut linker)?;
    }
    if allow(1024) {
        register_wasm_exec_host_fns(&mut linker)?;
    }
    Ok(linker)
}

fn register_io_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "io.write_i64",
            |mut caller: Caller<'_, VirtualHost>, v: i64| {
                caller.data_mut().io_log.push(v);
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "io.write_bytes",
            |mut caller: Caller<'_, VirtualHost>, handle: i64| -> wasmtime::Result<()> {
                let bits = u64::from_ne_bytes(handle.to_ne_bytes());
                let ptr = usize::try_from(bits >> 32).unwrap_or(usize::MAX);
                let len = usize::try_from(bits & 0xFFFF_FFFF).unwrap_or(usize::MAX);
                let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
                    return Err(wasmtime::Error::msg(
                        "io.write_bytes called on module without exported linear memory",
                    ));
                };
                let end = ptr
                    .checked_add(len)
                    .ok_or_else(|| wasmtime::Error::msg("io.write_bytes handle overflow"))?;
                let slice = mem.data(&caller).get(ptr..end).ok_or_else(|| {
                    wasmtime::Error::msg(format!(
                        "io.write_bytes handle ({ptr}..{end}) out of linear memory bounds"
                    ))
                })?;
                let text = String::from_utf8_lossy(slice).into_owned();
                caller.data_mut().stdout.push_str(&text);
                Ok(())
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}
