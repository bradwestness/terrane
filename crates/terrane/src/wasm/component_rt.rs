//! Native Wasmtime WebAssembly Component Model runtime and zero-TLV typed host bridge
//! (`TypedVal <-> wasmtime::component::Val`) with capability-attenuated WIT host imports.

use crate::wasm::fs_rt::sanitize_vfs_path;
use crate::wasm::net_rt::sanitize_net_addr;
use crate::wasm::runtime::{
    EngineMode, VirtualHost, engine_mode, prepare_store, read_fuel_consumed, shared_runtime,
};
use crate::wasm::tlv::rt_err;
use crate::wasm::typed_val::{TypedRunResult, TypedVal, to_wit_kebab};
use crate::wasm::{RunConfig, RuntimeError};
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
    shared_runtime(mode)?
        .engine
        .precompile_component(component_bytes)
        .map_err(|e| rt_err(format!("{e:#}")))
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
    let component =
        Component::new(engine, component_bytes).map_err(|e| rt_err(format!("{e:#}")))?;
    if let Some(mask) = run_cfg.allowed_effects_mask {
        for (name, _) in component.component_type().imports(engine) {
            crate::wasm::runtime::check_import_cap("wit", name, mask, name.to_owned())?;
        }
    }
    let linker = build_component_host_linker(engine, run_cfg.allowed_effects_mask)?;
    let mut store = prepare_store(engine, mode, run_cfg)?;

    let instance = linker
        .instantiate(&mut store, &component)
        .map_err(|e| crate::wasm::runtime::map_instantiate_err(&store, mode, &e))?;
    if mode == EngineMode::DebugFuel {
        store
            .set_fuel(run_cfg.fuel_limit)
            .map_err(|e| rt_err(e.to_string()))?;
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

    let comp_args = args
        .iter()
        .zip(param_tys.iter())
        .map(|(v, t)| typed_to_comp_val(v, t))
        .collect::<Result<Vec<_>, _>>()?;

    let result_tys: Vec<CompType> = func_ty.results().collect();
    let mut comp_results = vec![CompVal::Bool(false); result_tys.len()];
    func.call(&mut store, &comp_args, &mut comp_results)
        .map_err(|e| rt_err(format!("{e:#}")))?;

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

fn typed_to_comp_val(val: &TypedVal, ty: &CompType) -> Result<CompVal, RuntimeError> {
    match (ty, val) {
        (CompType::Bool, TypedVal::Bool(b)) => Ok(CompVal::Bool(*b)),
        (CompType::Bool, TypedVal::I64(v)) if *v == 0 || *v == 1 => Ok(CompVal::Bool(*v != 0)),
        (CompType::S32, TypedVal::I32(v)) => Ok(CompVal::S32(*v)),
        (CompType::S32, TypedVal::I64(v)) => i32::try_from(*v)
            .map(CompVal::S32)
            .map_err(|_| rt_err(format!("s32 argument {v} out of range"))),
        (CompType::S64, TypedVal::I64(v)) => Ok(CompVal::S64(*v)),
        (CompType::S64, TypedVal::I32(v)) => Ok(CompVal::S64(i64::from(*v))),
        (CompType::String, TypedVal::Bytes(b)) => String::from_utf8(b.clone())
            .map(CompVal::String)
            .map_err(|e| rt_err(format!("non-UTF-8 string argument: {e}"))),
        (CompType::List(l), TypedVal::Bytes(b)) if l.ty() == CompType::U8 => {
            Ok(CompVal::List(b.iter().map(|&x| CompVal::U8(x)).collect()))
        }
        (CompType::List(l), TypedVal::Buf(v)) if l.ty() == CompType::S64 => {
            Ok(CompVal::List(v.iter().map(|&x| CompVal::S64(x)).collect()))
        }
        (CompType::Record(rec_ty), TypedVal::Struct { fields, .. }) => {
            let by_k: BTreeMap<String, &TypedVal> =
                fields.iter().map(|(k, v)| (to_wit_kebab(k), v)).collect();
            let out = rec_ty
                .fields()
                .map(|f| {
                    let fv = by_k.get(f.name).ok_or_else(|| {
                        rt_err(format!(
                            "missing record field '{}' in argument {val}",
                            f.name
                        ))
                    })?;
                    Ok((f.name.to_owned(), typed_to_comp_val(fv, &f.ty)?))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(CompVal::Record(out))
        }
        (CompType::Enum(en_ty), TypedVal::Enum { variant, fields }) if fields.is_empty() => {
            let k = to_wit_kebab(variant);
            en_ty
                .names()
                .any(|n| n == k)
                .then_some(CompVal::Enum(k))
                .ok_or_else(|| rt_err(format!("unknown WIT enum variant '{variant}'")))
        }
        (CompType::Enum(en_ty), TypedVal::I64(idx)) => usize::try_from(*idx)
            .ok()
            .and_then(|i| en_ty.names().nth(i))
            .map(|n| CompVal::Enum(n.to_owned()))
            .ok_or_else(|| rt_err(format!("enum discriminant {idx} out of range"))),
        (CompType::Variant(var_ty), TypedVal::Enum { variant, fields }) => {
            let k = to_wit_kebab(variant);
            let case = var_ty
                .cases()
                .find(|c| c.name == k)
                .ok_or_else(|| rt_err(format!("unknown WIT variant case '{variant}'")))?;
            let payload = match (&case.ty, fields.as_slice()) {
                (None, []) => None,
                (Some(CompType::Tuple(tup_ty)), vals) => {
                    let tys: Vec<CompType> = tup_ty.types().collect();
                    if tys.len() != vals.len() {
                        return Err(rt_err(format!(
                            "variant '{variant}' expects {} payload field(s), got {}",
                            tys.len(),
                            vals.len()
                        )));
                    }
                    let elems = vals
                        .iter()
                        .zip(&tys)
                        .map(|(v, t)| typed_to_comp_val(v, t))
                        .collect::<Result<Vec<_>, _>>()?;
                    Some(Box::new(CompVal::Tuple(elems)))
                }
                (Some(t), [v]) => Some(Box::new(typed_to_comp_val(v, t)?)),
                _ => {
                    return Err(rt_err(format!(
                        "variant '{variant}' payload arity mismatch"
                    )));
                }
            };
            Ok(CompVal::Variant(k, payload))
        }
        _ => Err(rt_err(format!("cannot convert {val} to WIT type {ty:?}"))),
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
        CompVal::List(items) => items
            .iter()
            .map(|v| match v {
                CompVal::U8(b) => Some(*b),
                _ => None,
            })
            .collect::<Option<Vec<u8>>>()
            .map(TypedVal::Bytes)
            .or_else(|| {
                items
                    .iter()
                    .map(|v| match v {
                        CompVal::S64(n) => Some(*n),
                        _ => None,
                    })
                    .collect::<Option<Vec<i64>>>()
                    .map(TypedVal::Buf)
            })
            .ok_or_else(|| {
                RuntimeError::Wasmtime(format!("unsupported WIT list element type in {val:?}"))
            }),
        CompVal::Record(fields) => Ok(TypedVal::Struct {
            name: None,
            fields: fields
                .iter()
                .map(|(k, v)| Ok((k.clone(), comp_val_to_typed(v)?)))
                .collect::<Result<Vec<_>, RuntimeError>>()?,
        }),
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
        other => Err(rt_err(format!("unsupported WIT return value: {other:?}"))),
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
    root.func_wrap(name, f).map_err(|e| rt_err(e.to_string()))
}

fn build_component_host_linker(
    engine: &Engine,
    allowed_mask: Option<u16>,
) -> Result<Linker<VirtualHost>, RuntimeError> {
    let allow = |bit: u16| allowed_mask.is_none_or(|m| (m & bit) != 0);
    let mut linker: Linker<VirtualHost> = Linker::new(engine);
    let mut r = linker.root();
    if allow(2) {
        wrap_wit(&mut r, "io-write-i64", |mut s, (v,): (i64,)| {
            s.data_mut().io_log.push(v);
            Ok(())
        })?;
        wrap_wit(&mut r, "io-write-bytes", |mut s, (d,): (Vec<u8>,)| {
            s.data_mut().stdout.push_str(&String::from_utf8_lossy(&d));
            Ok(())
        })?;
    }
    if allow(4) {
        wrap_wit(&mut r, "clock-now", |mut s, (): ()| {
            Ok((s.data_mut().tick_clock(),))
        })?;
    }
    if allow(8) {
        wrap_wit(&mut r, "rng-next-i64", |mut s, (): ()| {
            Ok((s.data_mut().next_rng(),))
        })?;
    }
    if allow(16) {
        wrap_wit(&mut r, "async-sleep-ms", |mut s, (ms,): (i64,)| {
            s.data_mut().async_sleep_ms(ms)
        })?;
        wrap_wit(&mut r, "async-yield", |mut s, (): ()| {
            s.data_mut().async_yield();
            Ok(())
        })?;
    }
    if allow(32) {
        let vfs = |p: &[u8]| std::str::from_utf8(p).ok().and_then(sanitize_vfs_path);
        wrap_wit(&mut r, "fs-exists", move |s, (p,): (Vec<u8>,)| {
            Ok((vfs(&p).is_some_and(|c| s.data().fs_state.exists(&c)),))
        })?;
        wrap_wit(&mut r, "fs-read-bytes", move |mut s, (p,): (Vec<u8>,)| {
            Ok((vfs(&p).map_or_else(Vec::new, |c| s.data_mut().fs_state.read_bytes(&c)),))
        })?;
        wrap_wit(
            &mut r,
            "fs-write-bytes",
            move |mut s, (p, d): (Vec<u8>, Vec<u8>)| {
                Ok((vfs(&p).is_some_and(|c| s.data_mut().fs_state.write_bytes(c, d)),))
            },
        )?;
        wrap_wit(&mut r, "fs-delete", move |mut s, (p,): (Vec<u8>,)| {
            Ok((vfs(&p).is_some_and(|c| s.data_mut().fs_state.delete(&c)),))
        })?;
    }
    register_wit_io_caps(&mut r, allow)?;
    Ok(linker)
}

fn register_wit_io_caps(
    r: &mut LinkerInstance<'_, VirtualHost>,
    allow: impl Fn(u16) -> bool,
) -> Result<(), RuntimeError> {
    if allow(64) {
        wrap_wit(r, "http-get", |mut s, (u,): (Vec<u8>,)| {
            Ok((s.data_mut().http_state.dispatch_sim("GET", &u, &[], true).0,))
        })?;
        wrap_wit(r, "http-post", |mut s, (u, b): (Vec<u8>, Vec<u8>)| {
            Ok((s.data_mut().http_state.dispatch_sim("POST", &u, &b, true).0,))
        })?;
        wrap_wit(r, "http-last-status", |s, (): ()| {
            Ok((s.data().http_state.last_status,))
        })?;
    }
    if allow(128) {
        wrap_wit(r, "db-has", |mut s, (k,): (Vec<u8>,)| {
            Ok((s.data_mut().db_state.has(&k),))
        })?;
        wrap_wit(r, "db-get", |mut s, (k,): (Vec<u8>,)| {
            Ok((s.data_mut().db_state.get(&k),))
        })?;
        wrap_wit(r, "db-put", |mut s, (k, v): (Vec<u8>, Vec<u8>)| {
            Ok((s.data_mut().db_state.put(&k, v),))
        })?;
        wrap_wit(r, "db-delete", |mut s, (k,): (Vec<u8>,)| {
            Ok((s.data_mut().db_state.delete(&k),))
        })?;
    }
    if allow(256) {
        wrap_wit(r, "net-connect", |mut s, (a,): (Vec<u8>,)| {
            let net = &mut s.data_mut().net_state;
            net.connects += 1;
            if net.offline
                || std::str::from_utf8(&a)
                    .ok()
                    .and_then(sanitize_net_addr)
                    .is_none()
            {
                net.blocked += 1;
                return Ok((-1,));
            }
            Ok((1,))
        })?;
        wrap_wit(r, "net-send", |mut s, (_fd, _d): (i64, Vec<u8>)| {
            s.data_mut().net_state.sends += 1;
            Ok((!s.data().net_state.offline,))
        })?;
        wrap_wit(r, "net-recv", |mut s, (_fd,): (i64,)| {
            s.data_mut().net_state.recvs += 1;
            Ok((Vec::<u8>::new(),))
        })?;
        wrap_wit(r, "net-close", |_s, (_fd,): (i64,)| Ok(()))?;
    }
    Ok(())
}
