//! Native Wasmtime WebAssembly Component Model runtime and zero-TLV typed host bridge
//! (`TypedVal <-> wasmtime::component::Val`) with capability-attenuated WIT host imports.

use crate::wasm::component_emit::{lookup_host_cap_by_wit, to_wit_kebab};
use crate::wasm::engine::{
    EngineMode, engine_mode, prepare_store, read_fuel_consumed, shared_runtime,
};
use crate::wasm::fs_rt::sanitize_vfs_path;
use crate::wasm::host_config::{RunConfig, RuntimeError, SimHttpRequest};
use crate::wasm::http_rt::sanitize_http_url;
use crate::wasm::net_rt::sanitize_net_addr;
use crate::wasm::runtime::VirtualHost;
use crate::wasm::typed_val::{TypedRunResult, TypedVal};
use std::collections::BTreeMap;
use wasmtime::component::{
    Component, ComponentNamedList, Lift, Linker, LinkerInstance, Lower, Type as CompType,
    Val as CompVal,
};
use wasmtime::{Engine, StoreContextMut};

/// Precompiles a WebAssembly Component Model binary into native Cranelift AOT machine code
/// (`--component --aot`). When `release` is `true`, uses `OptLevel::Speed` without fuel overhead.
pub fn precompile_component_aot(
    component_bytes: &[u8],
    release: bool,
) -> Result<Vec<u8>, RuntimeError> {
    let mode = if release {
        EngineMode::ReleaseFast
    } else {
        EngineMode::DebugFuel
    };
    let rt = shared_runtime(mode)?;
    rt.engine
        .precompile_component(component_bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))
}

/// Executes exported WIT function `fn_name` inside a WebAssembly Component Model binary
/// (`\0asm\x0d\x00\x01\x00`) using native `wasmtime::component::Val` marshalling (zero TLV).
pub fn run_component_typed(
    component_bytes: &[u8],
    fn_name: &str,
    args: &[TypedVal],
    run_cfg: &RunConfig,
) -> Result<TypedRunResult, RuntimeError> {
    let mode = engine_mode(run_cfg);
    let engine = &shared_runtime(mode)?.engine;
    let component = Component::new(engine, component_bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
    if let Some(mask) = run_cfg.allowed_effects_mask {
        verify_component_imports(engine, &component, mask)?;
    }
    let linker = build_component_host_linker(engine, run_cfg.allowed_effects_mask)?;
    let mut store = prepare_store(engine, mode, run_cfg)?;

    let instance = linker
        .instantiate(&mut store, &component)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
    if !run_cfg.release {
        store
            .set_fuel(run_cfg.fuel_limit)
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    }

    let kebab = to_wit_kebab(fn_name);
    let func = instance
        .get_func(&mut store, fn_name)
        .or_else(|| instance.get_func(&mut store, &kebab))
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;

    let func_ty = func.ty(&store);
    let param_tys: Vec<CompType> = func_ty.params().map(|(_, ty)| ty).collect();
    if param_tys.len() != args.len() {
        return Err(RuntimeError::ArityMismatch {
            name: fn_name.to_owned(),
            expected: param_tys.len(),
            actual: args.len(),
        });
    }

    let mut comp_args = Vec::with_capacity(args.len());
    for (val, ty) in args.iter().zip(param_tys.iter()) {
        comp_args.push(typed_to_comp_val(val, ty)?);
    }

    let result_tys: Vec<CompType> = func_ty.results().collect();
    let mut comp_results = vec![CompVal::Bool(false); result_tys.len()];
    func.call(&mut store, &comp_args, &mut comp_results)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;

    let return_val = match comp_results.as_slice() {
        [] => TypedVal::Unit,
        [single] => comp_val_to_typed(single)?,
        many => {
            let fields = many
                .iter()
                .enumerate()
                .map(|(i, v)| Ok((format!("r{i}"), comp_val_to_typed(v)?)))
                .collect::<Result<Vec<_>, RuntimeError>>()?;
            TypedVal::Struct { name: None, fields }
        }
    };

    let fuel_consumed = read_fuel_consumed(&store, run_cfg)?;
    Ok(crate::wasm::typed_bridge::build_typed_run_result(
        fn_name,
        return_val,
        fuel_consumed,
        0,
        store.data(),
    ))
}

fn verify_component_imports(
    engine: &Engine,
    component: &Component,
    allowed_mask: u16,
) -> Result<(), RuntimeError> {
    let comp_ty = component.component_type();
    for (name, _) in comp_ty.imports(engine) {
        match lookup_host_cap_by_wit(name) {
            Some(spec) if (allowed_mask & spec.cap_bit) == 0 => {
                return Err(RuntimeError::CapabilityDenied {
                    capability: spec.cap_name.to_owned(),
                    import: name.to_owned(),
                });
            }
            None => {
                return Err(RuntimeError::CapabilityDenied {
                    capability: "unknown".to_owned(),
                    import: name.to_owned(),
                });
            }
            Some(_) => {}
        }
    }
    Ok(())
}

fn typed_to_comp_val(val: &TypedVal, ty: &CompType) -> Result<CompVal, RuntimeError> {
    match (ty, val) {
        (CompType::Bool, TypedVal::Bool(b)) => Ok(CompVal::Bool(*b)),
        (CompType::Bool, TypedVal::I64(v)) if *v == 0 || *v == 1 => Ok(CompVal::Bool(*v != 0)),
        (CompType::S32, TypedVal::I32(v)) => Ok(CompVal::S32(*v)),
        (CompType::S32, TypedVal::I64(v)) => i32::try_from(*v)
            .map(CompVal::S32)
            .map_err(|_| RuntimeError::Wasmtime(format!("s32 argument {v} out of range"))),
        (CompType::S64, TypedVal::I64(v)) => Ok(CompVal::S64(*v)),
        (CompType::S64, TypedVal::I32(v)) => Ok(CompVal::S64(i64::from(*v))),
        (CompType::String, TypedVal::Bytes(b)) => String::from_utf8(b.clone())
            .map(CompVal::String)
            .map_err(|e| RuntimeError::Wasmtime(format!("non-UTF-8 string argument: {e}"))),
        (CompType::List(list_ty), TypedVal::Bytes(b)) if list_ty.ty() == CompType::U8 => {
            Ok(CompVal::List(b.iter().map(|&x| CompVal::U8(x)).collect()))
        }
        (CompType::List(list_ty), TypedVal::Buf(v)) if list_ty.ty() == CompType::S64 => {
            Ok(CompVal::List(v.iter().map(|&x| CompVal::S64(x)).collect()))
        }
        (CompType::Record(rec_ty), TypedVal::Struct { fields, .. }) => {
            let by_kebab: BTreeMap<String, &TypedVal> =
                fields.iter().map(|(k, v)| (to_wit_kebab(k), v)).collect();
            let mut out = Vec::new();
            for field in rec_ty.fields() {
                let fval = by_kebab.get(field.name).ok_or_else(|| {
                    RuntimeError::Wasmtime(format!(
                        "missing record field '{}' in argument {val}",
                        field.name
                    ))
                })?;
                out.push((field.name.to_owned(), typed_to_comp_val(fval, &field.ty)?));
            }
            Ok(CompVal::Record(out))
        }
        (CompType::Enum(en_ty), TypedVal::Enum { variant, fields }) if fields.is_empty() => {
            let kebab = to_wit_kebab(variant);
            if en_ty.names().any(|n| n == kebab) {
                Ok(CompVal::Enum(kebab))
            } else {
                Err(RuntimeError::Wasmtime(format!(
                    "unknown WIT enum variant '{variant}'"
                )))
            }
        }
        (CompType::Enum(en_ty), TypedVal::I64(idx)) => {
            let names: Vec<&str> = en_ty.names().collect();
            usize::try_from(*idx)
                .ok()
                .and_then(|i| names.get(i))
                .map(|&n| CompVal::Enum(n.to_owned()))
                .ok_or_else(|| {
                    RuntimeError::Wasmtime(format!("enum discriminant {idx} out of range"))
                })
        }
        (CompType::Variant(var_ty), TypedVal::Enum { variant, fields }) => {
            let kebab = to_wit_kebab(variant);
            let case = var_ty.cases().find(|c| c.name == kebab).ok_or_else(|| {
                RuntimeError::Wasmtime(format!("unknown WIT variant case '{variant}'"))
            })?;
            let payload = match (&case.ty, fields.as_slice()) {
                (None, []) => None,
                (Some(CompType::Tuple(tup_ty)), vals) => {
                    let elem_tys: Vec<CompType> = tup_ty.types().collect();
                    if elem_tys.len() != vals.len() {
                        return Err(RuntimeError::Wasmtime(format!(
                            "variant '{variant}' expects {} payload field(s), got {}",
                            elem_tys.len(),
                            vals.len()
                        )));
                    }
                    let elems = vals
                        .iter()
                        .zip(elem_tys.iter())
                        .map(|(v, t)| typed_to_comp_val(v, t))
                        .collect::<Result<Vec<_>, _>>()?;
                    Some(Box::new(CompVal::Tuple(elems)))
                }
                (Some(single_ty), [single_val]) => {
                    Some(Box::new(typed_to_comp_val(single_val, single_ty)?))
                }
                _ => {
                    return Err(RuntimeError::Wasmtime(format!(
                        "variant '{variant}' payload arity mismatch"
                    )));
                }
            };
            Ok(CompVal::Variant(kebab, payload))
        }
        _ => Err(RuntimeError::Wasmtime(format!(
            "cannot convert {val} to WIT type {ty:?}"
        ))),
    }
}

fn comp_val_to_typed(val: &CompVal) -> Result<TypedVal, RuntimeError> {
    match val {
        CompVal::Bool(b) => Ok(TypedVal::Bool(*b)),
        CompVal::S32(v) => Ok(TypedVal::I32(*v)),
        CompVal::S64(v) => Ok(TypedVal::I64(*v)),
        CompVal::U8(v) => Ok(TypedVal::I64(i64::from(*v))),
        CompVal::U32(v) => Ok(TypedVal::I64(i64::from(*v))),
        CompVal::String(s) => Ok(TypedVal::Bytes(s.as_bytes().to_vec())),
        CompVal::List(items) => {
            if let Some(bytes) = items
                .iter()
                .map(|v| match v {
                    CompVal::U8(b) => Some(*b),
                    _ => None,
                })
                .collect::<Option<Vec<u8>>>()
            {
                return Ok(TypedVal::Bytes(bytes));
            }
            if let Some(nums) = items
                .iter()
                .map(|v| match v {
                    CompVal::S64(n) => Some(*n),
                    _ => None,
                })
                .collect::<Option<Vec<i64>>>()
            {
                return Ok(TypedVal::Buf(nums));
            }
            Err(RuntimeError::Wasmtime(format!(
                "unsupported WIT list element type in {val:?}"
            )))
        }
        CompVal::Record(fields) => {
            let mut out = Vec::with_capacity(fields.len());
            for (k, v) in fields {
                out.push((k.clone(), comp_val_to_typed(v)?));
            }
            Ok(TypedVal::Struct {
                name: None,
                fields: out,
            })
        }
        CompVal::Enum(name) => Ok(TypedVal::Enum {
            variant: name.clone(),
            fields: Vec::new(),
        }),
        CompVal::Variant(name, payload) => {
            let fields = match payload.as_deref() {
                None => Vec::new(),
                Some(CompVal::Tuple(elems)) => elems
                    .iter()
                    .map(comp_val_to_typed)
                    .collect::<Result<Vec<_>, _>>()?,
                Some(single) => vec![comp_val_to_typed(single)?],
            };
            Ok(TypedVal::Enum {
                variant: name.clone(),
                fields,
            })
        }
        other => Err(RuntimeError::Wasmtime(format!(
            "unsupported WIT return value: {other:?}"
        ))),
    }
}

fn wrap_wit<P, R, F>(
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

fn build_component_host_linker(
    engine: &Engine,
    allowed_mask: Option<u16>,
) -> Result<Linker<VirtualHost>, RuntimeError> {
    let allow = |bit: u16| allowed_mask.is_none_or(|m| (m & bit) != 0);
    let mut linker: Linker<VirtualHost> = Linker::new(engine);
    let mut root = linker.root();
    if allow(2) {
        wrap_wit(&mut root, "io-write-i64", |mut s, (v,): (i64,)| {
            s.data_mut().io_log.push(v);
            Ok(())
        })?;
        wrap_wit(&mut root, "io-write-bytes", |mut s, (d,): (Vec<u8>,)| {
            s.data_mut().stdout.push_str(&String::from_utf8_lossy(&d));
            Ok(())
        })?;
    }
    if allow(4) {
        wrap_wit(&mut root, "clock-now", |mut s, (): ()| {
            Ok((s.data_mut().tick_clock(),))
        })?;
    }
    if allow(8) {
        wrap_wit(&mut root, "rng-next-i64", |mut s, (): ()| {
            Ok((s.data_mut().next_rng(),))
        })?;
    }
    if allow(16) {
        wrap_wit(&mut root, "async-sleep-ms", |mut s, (ms,): (i64,)| {
            s.data_mut().async_sleep_ms(ms)
        })?;
        wrap_wit(&mut root, "async-yield", |mut s, (): ()| {
            s.data_mut().async_yield();
            Ok(())
        })?;
    }
    if allow(32) {
        wrap_wit(&mut root, "fs-exists", |s, (p,): (Vec<u8>,)| {
            Ok((std::str::from_utf8(&p)
                .ok()
                .and_then(sanitize_vfs_path)
                .is_some_and(|c| s.data().fs_state.exists(&c)),))
        })?;
        wrap_wit(&mut root, "fs-read-bytes", |mut s, (p,): (Vec<u8>,)| {
            let out = std::str::from_utf8(&p)
                .ok()
                .and_then(sanitize_vfs_path)
                .map_or_else(Vec::new, |c| s.data_mut().fs_state.read_bytes(&c));
            Ok((out,))
        })?;
        wrap_wit(
            &mut root,
            "fs-write-bytes",
            |mut s, (p, d): (Vec<u8>, Vec<u8>)| {
                Ok((std::str::from_utf8(&p)
                    .ok()
                    .and_then(sanitize_vfs_path)
                    .is_some_and(|c| s.data_mut().fs_state.write_bytes(c, d)),))
            },
        )?;
        wrap_wit(&mut root, "fs-delete", |mut s, (p,): (Vec<u8>,)| {
            Ok((std::str::from_utf8(&p)
                .ok()
                .and_then(sanitize_vfs_path)
                .is_some_and(|c| s.data_mut().fs_state.delete(&c)),))
        })?;
    }
    register_wit_io_caps(&mut root, allow)?;
    Ok(linker)
}

fn register_wit_io_caps(
    root: &mut LinkerInstance<'_, VirtualHost>,
    allow: impl Fn(u16) -> bool,
) -> Result<(), RuntimeError> {
    if allow(64) {
        wrap_wit(root, "http-get", |mut s, (u,): (Vec<u8>,)| {
            Ok((dispatch_wit_http(s.data_mut(), "GET", &u, &[]),))
        })?;
        wrap_wit(root, "http-post", |mut s, (u, b): (Vec<u8>, Vec<u8>)| {
            Ok((dispatch_wit_http(s.data_mut(), "POST", &u, &b),))
        })?;
        wrap_wit(root, "http-last-status", |s, (): ()| {
            Ok((s.data().http_state.last_status,))
        })?;
    }
    if allow(128) {
        wrap_wit(root, "db-has", |mut s, (k,): (Vec<u8>,)| {
            Ok((s.data_mut().db_state.has(&k),))
        })?;
        wrap_wit(root, "db-get", |mut s, (k,): (Vec<u8>,)| {
            Ok((s.data_mut().db_state.get(&k),))
        })?;
        wrap_wit(root, "db-put", |mut s, (k, v): (Vec<u8>, Vec<u8>)| {
            Ok((s.data_mut().db_state.put(&k, v),))
        })?;
        wrap_wit(root, "db-delete", |mut s, (k,): (Vec<u8>,)| {
            Ok((s.data_mut().db_state.delete(&k),))
        })?;
    }
    if allow(256) {
        wrap_wit(root, "net-connect", |mut s, (a,): (Vec<u8>,)| {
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
        wrap_wit(root, "net-send", |mut s, (_fd, _d): (i64, Vec<u8>)| {
            s.data_mut().net_state.sends += 1;
            Ok((!s.data().net_state.offline,))
        })?;
        wrap_wit(root, "net-recv", |mut s, (_fd,): (i64,)| {
            s.data_mut().net_state.recvs += 1;
            Ok((Vec::<u8>::new(),))
        })?;
        wrap_wit(root, "net-close", |_s, (_fd,): (i64,)| Ok(()))?;
    }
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
        resp.body[..resp.body.len().min(http.max_response_bytes)].to_vec()
    } else {
        http.last_status = 404;
        Vec::new()
    }
}
