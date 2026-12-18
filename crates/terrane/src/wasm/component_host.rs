//! Typed WebAssembly Component Model host capability linker (`wasmtime::component::Linker`)
//! wiring Terrane's deterministic virtualized capabilities (`io`, `clock`, `rng`, `async`,
//! `fs`, `http`, `db`, `net`) without bespoke TLV serialization.

use crate::wasm::db_rt::sanitize_db_key;
use crate::wasm::fs_rt::sanitize_vfs_path;
use crate::wasm::host_config::{RuntimeError, SimHttpRequest};
use crate::wasm::http_rt::sanitize_http_url;
use crate::wasm::net_rt::sanitize_net_addr;
use crate::wasm::runtime::VirtualHost;
use wasmtime::component::{ComponentNamedList, Lift, Linker, LinkerInstance, Lower};
use wasmtime::{Engine, StoreContextMut};

fn wrap<P, R, F>(
    root: &mut LinkerInstance<'_, VirtualHost>,
    name: &str,
    f: F,
) -> Result<(), RuntimeError>
where
    P: ComponentNamedList + Lift + 'static,
    R: ComponentNamedList + Lower + 'static,
    F: Fn(StoreContextMut<'_, VirtualHost>, P) -> wasmtime::Result<R> + Send + Sync + 'static,
{
    root.func_wrap(name, f)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))
}

fn clean_key(raw: &[u8], f: fn(&str) -> Option<String>) -> Option<String> {
    std::str::from_utf8(raw).ok().and_then(f)
}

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
        wrap(&mut root, "io-write-i64", |mut s, (v,): (i64,)| {
            s.data_mut().io_log.push(v);
            Ok(())
        })?;
        wrap(&mut root, "io-write-bytes", |mut s, (d,): (Vec<u8>,)| {
            s.data_mut().stdout.push_str(&String::from_utf8_lossy(&d));
            Ok(())
        })?;
    }
    if allow(4) {
        wrap(&mut root, "clock-now", |mut s, (): ()| {
            Ok((s.data_mut().tick_clock(),))
        })?;
    }
    if allow(8) {
        wrap(&mut root, "rng-next-i64", |mut s, (): ()| {
            Ok((s.data_mut().next_rng(),))
        })?;
    }
    if allow(16) {
        wrap(&mut root, "async-sleep-ms", |mut s, (ms,): (i64,)| {
            s.data_mut().async_sleep_ms(ms)
        })?;
        wrap(&mut root, "async-yield", |mut s, (): ()| {
            s.data_mut().async_yield();
            Ok(())
        })?;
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

fn register_fs_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    wrap(root, "fs-exists", |s, (p,): (Vec<u8>,)| {
        Ok((clean_key(&p, sanitize_vfs_path)
            .is_some_and(|c| s.data().fs_state.files.contains_key(&c)),))
    })?;
    wrap(root, "fs-read-bytes", |mut s, (p,): (Vec<u8>,)| {
        let fs = &mut s.data_mut().fs_state;
        fs.reads += 1;
        Ok((clean_key(&p, sanitize_vfs_path)
            .and_then(|c| fs.files.get(&c).cloned())
            .unwrap_or_default(),))
    })?;
    wrap(
        root,
        "fs-write-bytes",
        |mut s, (p, d): (Vec<u8>, Vec<u8>)| {
            let fs = &mut s.data_mut().fs_state;
            if fs.read_only || d.len() > fs.max_file_bytes {
                return Ok((false,));
            }
            let Some(c) = clean_key(&p, sanitize_vfs_path) else {
                return Ok((false,));
            };
            fs.files.insert(c, d);
            fs.writes += 1;
            Ok((true,))
        },
    )?;
    wrap(root, "fs-delete", |mut s, (p,): (Vec<u8>,)| {
        let fs = &mut s.data_mut().fs_state;
        if fs.read_only {
            return Ok((false,));
        }
        let ok = clean_key(&p, sanitize_vfs_path).is_some_and(|c| fs.files.remove(&c).is_some());
        if ok {
            fs.writes += 1;
        }
        Ok((ok,))
    })
}

fn register_http_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    wrap(root, "http-get", |mut s, (u,): (Vec<u8>,)| {
        Ok((dispatch_wit_http(s.data_mut(), "GET", &u, &[]),))
    })?;
    wrap(root, "http-post", |mut s, (u, b): (Vec<u8>, Vec<u8>)| {
        Ok((dispatch_wit_http(s.data_mut(), "POST", &u, &b),))
    })?;
    wrap(root, "http-last-status", |s, (): ()| {
        Ok((s.data().http_state.last_status,))
    })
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
        resp.body[..resp.body.len().min(http.max_response_bytes)].to_vec()
    } else {
        http.last_status = 404;
        Vec::new()
    }
}

fn register_db_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    wrap(root, "db-has", |s, (k,): (Vec<u8>,)| {
        Ok((clean_key(&k, sanitize_db_key)
            .is_some_and(|c| s.data().db_state.entries.contains_key(&c)),))
    })?;
    wrap(root, "db-get", |mut s, (k,): (Vec<u8>,)| {
        let db = &mut s.data_mut().db_state;
        db.reads += 1;
        Ok((clean_key(&k, sanitize_db_key)
            .and_then(|c| db.entries.get(&c).cloned())
            .unwrap_or_default(),))
    })?;
    wrap(root, "db-put", |mut s, (k, v): (Vec<u8>, Vec<u8>)| {
        let db = &mut s.data_mut().db_state;
        if db.read_only || v.len() > db.max_value_bytes {
            db.blocked += 1;
            return Ok((false,));
        }
        let Some(c) = clean_key(&k, sanitize_db_key) else {
            db.blocked += 1;
            return Ok((false,));
        };
        db.entries.insert(c, v);
        db.writes += 1;
        Ok((true,))
    })?;
    wrap(root, "db-delete", |mut s, (k,): (Vec<u8>,)| {
        let db = &mut s.data_mut().db_state;
        if db.read_only {
            db.blocked += 1;
            return Ok((false,));
        }
        let Some(c) = clean_key(&k, sanitize_db_key) else {
            db.blocked += 1;
            return Ok((false,));
        };
        let ok = db.entries.remove(&c).is_some();
        if ok {
            db.writes += 1;
        }
        Ok((ok,))
    })
}

fn register_net_wit(root: &mut LinkerInstance<'_, VirtualHost>) -> Result<(), RuntimeError> {
    wrap(root, "net-connect", |mut s, (a,): (Vec<u8>,)| {
        let net = &mut s.data_mut().net_state;
        net.connects += 1;
        if std::str::from_utf8(&a)
            .ok()
            .and_then(sanitize_net_addr)
            .is_none()
            || net.offline
        {
            net.blocked += 1;
            return Ok((-1,));
        }
        Ok((1,))
    })?;
    wrap(root, "net-send", |mut s, (_fd, _d): (i64, Vec<u8>)| {
        s.data_mut().net_state.sends += 1;
        Ok((!s.data().net_state.offline,))
    })?;
    wrap(root, "net-recv", |mut s, (_fd,): (i64,)| {
        s.data_mut().net_state.recvs += 1;
        Ok((Vec::<u8>::new(),))
    })?;
    wrap(root, "net-close", |_s, (_fd,): (i64,)| Ok(()))
}
