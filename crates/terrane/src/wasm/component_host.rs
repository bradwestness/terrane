//! Typed WebAssembly Component Model host capability linker (`wasmtime::component::Linker`)
//! wiring Terrane's deterministic virtualized capabilities (`io`, `clock`, `rng`, `async`,
//! `fs`, `http`, `db`, `net`) without bespoke TLV serialization.

use crate::wasm::db_rt::sanitize_db_key;
use crate::wasm::fs_rt::sanitize_vfs_path;
use crate::wasm::host_config::{RuntimeError, SimHttpRequest};
use crate::wasm::http_rt::sanitize_http_url;
use crate::wasm::net_rt::sanitize_net_addr;
use crate::wasm::runtime::VirtualHost;
use wasmtime::component::{Linker, LinkerInstance};
use wasmtime::{Engine, StoreContextMut};

/// Builds a Wasmtime Component `Linker` registering typed WIT host capability functions
/// filtered strictly by `allowed_mask` (`None` enables all virtualized capabilities).
pub(crate) fn build_component_host_linker(
    engine: &Engine,
    allowed_mask: Option<u16>,
) -> Result<Linker<VirtualHost>, RuntimeError> {
    let allow = |bit: u16| allowed_mask.is_none_or(|m| (m & bit) != 0);
    let mut linker: Linker<VirtualHost> = Linker::new(engine);
    let mut root = linker.root();

    if allow(2) {
        register_io_wit(&mut root)?;
    }
    if allow(4) {
        root.func_wrap(
            "clock-now",
            |mut store: StoreContextMut<'_, VirtualHost>, (): ()| -> wasmtime::Result<(i64,)> {
                Ok((store.data_mut().tick_clock(),))
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    }
    if allow(8) {
        root.func_wrap(
            "rng-next-i64",
            |mut store: StoreContextMut<'_, VirtualHost>, (): ()| -> wasmtime::Result<(i64,)> {
                Ok((store.data_mut().next_rng(),))
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    }
    if allow(16) {
        register_async_wit(&mut root)?;
    }
    if allow(32) {
        register_fs_wit(&mut root)?;
    }
    if allow(64) {
        register_http_wit(&mut root)?;
    }
    if allow(128) {
        register_db_wit(&mut root)?;
    }
    if allow(256) {
        register_net_wit(&mut root)?;
    }

    Ok(linker)
}

fn register_io_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    root.func_wrap(
        "io-write-i64",
        |mut store: StoreContextMut<'_, VirtualHost>, (v,): (i64,)| -> wasmtime::Result<()> {
            store.data_mut().io_log.push(v);
            Ok(())
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "io-write-bytes",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (data,): (Vec<u8>,)|
         -> wasmtime::Result<()> {
            store
                .data_mut()
                .stdout
                .push_str(&String::from_utf8_lossy(&data));
            Ok(())
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}

fn register_async_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    root.func_wrap(
        "async-sleep-ms",
        |mut store: StoreContextMut<'_, VirtualHost>, (ms,): (i64,)| -> wasmtime::Result<()> {
            store.data_mut().async_sleep_ms(ms)
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "async-yield",
        |mut store: StoreContextMut<'_, VirtualHost>, (): ()| -> wasmtime::Result<()> {
            store.data_mut().async_yield();
            Ok(())
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}

fn register_fs_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    root.func_wrap(
        "fs-exists",
        |store: StoreContextMut<'_, VirtualHost>,
         (path,): (Vec<u8>,)|
         -> wasmtime::Result<(bool,)> {
            let ok = std::str::from_utf8(&path)
                .ok()
                .and_then(sanitize_vfs_path)
                .is_some_and(|clean| store.data().fs_state.files.contains_key(&clean));
            Ok((ok,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "fs-read-bytes",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (path,): (Vec<u8>,)|
         -> wasmtime::Result<(Vec<u8>,)> {
            let fs = &mut store.data_mut().fs_state;
            fs.reads += 1;
            let bytes = std::str::from_utf8(&path)
                .ok()
                .and_then(sanitize_vfs_path)
                .and_then(|clean| fs.files.get(&clean).cloned())
                .unwrap_or_default();
            Ok((bytes,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "fs-write-bytes",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (path, data): (Vec<u8>, Vec<u8>)|
         -> wasmtime::Result<(bool,)> {
            let fs = &mut store.data_mut().fs_state;
            if fs.read_only || data.len() > fs.max_file_bytes {
                return Ok((false,));
            }
            let Some(clean) = std::str::from_utf8(&path).ok().and_then(sanitize_vfs_path) else {
                return Ok((false,));
            };
            fs.files.insert(clean, data);
            fs.writes += 1;
            Ok((true,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "fs-delete",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (path,): (Vec<u8>,)|
         -> wasmtime::Result<(bool,)> {
            let fs = &mut store.data_mut().fs_state;
            if fs.read_only {
                return Ok((false,));
            }
            let Some(clean) = std::str::from_utf8(&path).ok().and_then(sanitize_vfs_path) else {
                return Ok((false,));
            };
            let removed = fs.files.remove(&clean).is_some();
            if removed {
                fs.writes += 1;
            }
            Ok((removed,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}

fn register_http_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    root.func_wrap(
        "http-get",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (url,): (Vec<u8>,)|
         -> wasmtime::Result<(Vec<u8>,)> {
            Ok((dispatch_wit_http(store.data_mut(), "GET", &url, &[]),))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "http-post",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (url, body): (Vec<u8>, Vec<u8>)|
         -> wasmtime::Result<(Vec<u8>,)> {
            Ok((dispatch_wit_http(store.data_mut(), "POST", &url, &body),))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "http-last-status",
        |store: StoreContextMut<'_, VirtualHost>, (): ()| -> wasmtime::Result<(i64,)> {
            Ok((store.data().http_state.last_status,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}

fn dispatch_wit_http(host: &mut VirtualHost, method: &str, url: &[u8], body: &[u8]) -> Vec<u8> {
    let http = &mut host.http_state;
    http.requests += 1;
    let Some((host_name, clean_url)) = std::str::from_utf8(url).ok().and_then(sanitize_http_url)
    else {
        http.blocked += 1;
        http.last_status = 400;
        return Vec::new();
    };
    if http.offline || (method == "POST" && http.read_only) {
        http.blocked += 1;
        http.last_status = if http.offline { 503 } else { 405 };
        return Vec::new();
    }
    if !http.allowed_hosts.is_empty() && !http.allowed_hosts.contains(&host_name) {
        http.blocked += 1;
        http.last_status = 403;
        return Vec::new();
    }
    http.request_log.push(SimHttpRequest {
        method: method.to_owned(),
        url: clean_url.clone(),
        body: body.to_vec(),
    });
    if let Some(resp) = http.routes.get(&clean_url) {
        http.last_status = i64::from(resp.status);
        let max_len = http.max_response_bytes;
        resp.body[..resp.body.len().min(max_len)].to_vec()
    } else {
        http.last_status = 404;
        Vec::new()
    }
}

fn register_db_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    root.func_wrap(
        "db-has",
        |store: StoreContextMut<'_, VirtualHost>,
         (key,): (Vec<u8>,)|
         -> wasmtime::Result<(bool,)> {
            let ok = std::str::from_utf8(&key)
                .ok()
                .and_then(sanitize_db_key)
                .is_some_and(|k| store.data().db_state.entries.contains_key(&k));
            Ok((ok,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "db-get",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (key,): (Vec<u8>,)|
         -> wasmtime::Result<(Vec<u8>,)> {
            let db = &mut store.data_mut().db_state;
            db.reads += 1;
            let bytes = std::str::from_utf8(&key)
                .ok()
                .and_then(sanitize_db_key)
                .and_then(|k| db.entries.get(&k).cloned())
                .unwrap_or_default();
            Ok((bytes,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "db-put",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (key, val): (Vec<u8>, Vec<u8>)|
         -> wasmtime::Result<(bool,)> {
            let db = &mut store.data_mut().db_state;
            if db.read_only || val.len() > db.max_value_bytes {
                db.blocked += 1;
                return Ok((false,));
            }
            let Some(k) = std::str::from_utf8(&key).ok().and_then(sanitize_db_key) else {
                db.blocked += 1;
                return Ok((false,));
            };
            db.entries.insert(k, val);
            db.writes += 1;
            Ok((true,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "db-delete",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (key,): (Vec<u8>,)|
         -> wasmtime::Result<(bool,)> {
            let db = &mut store.data_mut().db_state;
            if db.read_only {
                db.blocked += 1;
                return Ok((false,));
            }
            let Some(k) = std::str::from_utf8(&key).ok().and_then(sanitize_db_key) else {
                db.blocked += 1;
                return Ok((false,));
            };
            let removed = db.entries.remove(&k).is_some();
            if removed {
                db.writes += 1;
            }
            Ok((removed,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}

fn register_net_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    root.func_wrap(
        "net-connect",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (addr,): (Vec<u8>,)|
         -> wasmtime::Result<(i64,)> {
            let net = &mut store.data_mut().net_state;
            net.connects += 1;
            let valid = std::str::from_utf8(&addr)
                .ok()
                .and_then(sanitize_net_addr)
                .is_some();
            if !valid || net.offline {
                net.blocked += 1;
                return Ok((-1,));
            }
            Ok((1,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "net-send",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (_sock, _data): (i64, Vec<u8>)|
         -> wasmtime::Result<(bool,)> {
            store.data_mut().net_state.sends += 1;
            Ok((!store.data().net_state.offline,))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "net-recv",
        |mut store: StoreContextMut<'_, VirtualHost>,
         (_sock,): (i64,)|
         -> wasmtime::Result<(Vec<u8>,)> {
            store.data_mut().net_state.recvs += 1;
            Ok((Vec::new(),))
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    root.func_wrap(
        "net-close",
        |_store: StoreContextMut<'_, VirtualHost>, (_sock,): (i64,)| -> wasmtime::Result<()> {
            Ok(())
        },
    )
    .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}
