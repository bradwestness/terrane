//! Native Wasmtime WebAssembly Component Model runtime and zero-TLV typed host bridge
//! (`TypedVal <-> wasmtime::component::Val`) with capability-attenuated WIT host imports.

use crate::wasm::component_emit::{lookup_host_cap_by_wit, to_wit_kebab};
use crate::wasm::component_host::build_component_host_linker;
use crate::wasm::engine::{EngineMode, read_fuel_consumed, shared_runtime};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use crate::wasm::typed_val::{TypedRunResult, TypedVal};
use std::collections::BTreeMap;
use wasmtime::component::{Component, Type as CompType, Val as CompVal};
use wasmtime::{Engine, Store};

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
    let mode = if !run_cfg.release {
        EngineMode::DebugFuel
    } else if run_cfg.epoch_deadline_ms.is_some() {
        EngineMode::ReleaseEpoch
    } else {
        EngineMode::ReleaseFast
    };
    let rt = shared_runtime(mode)?;
    let engine = &rt.engine;

    let component = Component::new(engine, component_bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
    if let Some(mask) = run_cfg.allowed_effects_mask {
        verify_component_imports(engine, &component, mask)?;
    }

    let linker = build_component_host_linker(engine, run_cfg.allowed_effects_mask)?;
    let mut store = Store::new(engine, VirtualHost::new(run_cfg));
    if !run_cfg.release {
        store
            .set_fuel(run_cfg.fuel_limit.max(1_000_000))
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    } else if let Some(deadline_ms) = run_cfg.epoch_deadline_ms {
        let ticks = (deadline_ms / 10).max(1);
        store.set_epoch_deadline(ticks);
    }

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
    let host = store.data();
    Ok(TypedRunResult {
        function: fn_name.to_owned(),
        return_val,
        fuel_consumed,
        io_log: host.io_log.clone(),
        stdout: host.stdout.clone(),
        arena_bytes_used: 0,
        fs_reads: host.fs_state.reads,
        fs_writes: host.fs_state.writes,
        fs_files: host.fs_state.files.clone(),
        http_requests: host.http_state.requests,
        http_blocked: host.http_state.blocked,
        http_log: host.http_state.request_log.clone(),
        db_reads: host.db_state.reads,
        db_writes: host.db_state.writes,
        db_blocked: host.db_state.blocked,
        db_entries: host.db_state.entries.clone(),
        chan_sends: host.chan_state.sends,
        chan_recvs: host.chan_state.recvs,
        chan_backpressure: host.chan_state.backpressure_events,
        net_connects: host.net_state.connects,
        net_sends: host.net_state.sends,
        net_recvs: host.net_state.recvs,
        net_drops: host.net_state.drops,
        net_blocked: host.net_state.blocked,
        final_clock: host.clock,
    })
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
            if items.iter().all(|v| matches!(v, CompVal::U8(_))) {
                let bytes = items
                    .iter()
                    .map(|v| match v {
                        CompVal::U8(b) => *b,
                        _ => 0,
                    })
                    .collect();
                return Ok(TypedVal::Bytes(bytes));
            }
            if items.iter().all(|v| matches!(v, CompVal::S64(_))) {
                let nums = items
                    .iter()
                    .map(|v| match v {
                        CompVal::S64(n) => *n,
                        _ => 0,
                    })
                    .collect();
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
