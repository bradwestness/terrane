//! General typed Host ↔ WebAssembly marshalling bridge supporting arbitrary combinations
//! of scalar (`i64`, `i32`, `bool`, `unit`), linear-memory (`bytes`, `buf`), tagged `enum`
//! (unit and payload-carrying), and fixed-layout `struct` values.

use crate::ir::{EnumDef, Module as IrModule, StructDef, Type};
use crate::wasm::bridge::{
    encode_i64_slice, read_packed_bytes, read_packed_i64s, unpack_handle, write_input_buf,
};
use crate::wasm::runtime::{
    RunConfig, RuntimeError, VirtualHost, instantiate_cached, read_fuel_consumed,
};
use crate::wasm::tlv::rt_err;
use crate::wasm::typed_val::{
    TypedRunResult, TypedVal, classify_value_structs, low_i32, slot_to_val, val_to_i64,
};
use std::collections::BTreeMap;
use wasmtime::{Global, Memory, Store, Val, ValType};

const MAX_DECODE_DEPTH: usize = 16;

struct BridgeCtx<'a> {
    structs: BTreeMap<&'a str, &'a StructDef>,
    enums: BTreeMap<&'a str, &'a EnumDef>,
    memory: Option<Memory>,
    heap_global: Option<Global>,
}
/// Executes `fn_name` inside `wasm_bytes` with typed `args`, marshalling linear-memory buffers,
/// structs, and tagged enums using `module_ir`'s type definitions, and decodes the typed return value.
pub fn run_wasm_typed(
    wasm_bytes: &[u8],
    module_ir: &IrModule,
    fn_name: &str,
    args: &[TypedVal],
    run_cfg: &RunConfig,
) -> Result<TypedRunResult, RuntimeError> {
    let (fault, res) = run_wasm_typed_outcome(wasm_bytes, module_ir, fn_name, args, run_cfg)?;
    if let Some(name) = fault {
        return Err(rt_err(format!("wasm trap: {name}")));
    }
    Ok(res)
}
fn modeled_trap_name(err: &wasmtime::Error, has_reqs: bool) -> Option<&'static str> {
    use wasmtime::{Trap, WasmBacktrace};
    let req_wrap = has_reqs
        && err
            .downcast_ref::<WasmBacktrace>()
            .is_some_and(|b| b.frames().len() == 1);
    match err.downcast_ref::<Trap>()? {
        Trap::UnreachableCodeReached if !req_wrap => Some("unreachable"),
        Trap::IntegerDivisionByZero => Some("div_by_zero"),
        Trap::IntegerOverflow => Some("integer_overflow"),
        Trap::MemoryOutOfBounds | Trap::TableOutOfBounds => Some("out_of_bounds"),
        Trap::StackOverflow => Some("stack_overflow"),
        Trap::IndirectCallToNull => Some("null_call"),
        Trap::BadSignature => Some("bad_signature"),
        _ => None,
    }
}

pub(crate) fn run_wasm_typed_outcome(
    wasm_bytes: &[u8],
    module_ir: &IrModule,
    fn_name: &str,
    args: &[TypedVal],
    run_cfg: &RunConfig,
) -> Result<(Option<&'static str>, TypedRunResult), RuntimeError> {
    let ir_fn = module_ir
        .functions
        .iter()
        .find(|f| f.name == fn_name)
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;
    if ir_fn.params.len() != args.len() {
        return Err(RuntimeError::ArityMismatch {
            name: fn_name.to_owned(),
            expected: ir_fn.params.len(),
            actual: args.len(),
        });
    }

    let (mut store, instance) = instantiate_cached(wasm_bytes, run_cfg)?;

    let ctx = BridgeCtx {
        structs: module_ir
            .structs
            .iter()
            .map(|s| (s.name.as_str(), s))
            .collect(),
        enums: module_ir
            .enums
            .iter()
            .map(|e| (e.name.as_str(), e))
            .collect(),
        memory: instance.get_memory(&mut store, "memory"),
        heap_global: instance.get_global(&mut store, "__terrane_heap_ptr"),
    };

    let val_structs = classify_value_structs(module_ir);
    let mut wasm_args = Vec::with_capacity(args.len());
    for (param, val) in ir_fn.params.iter().zip(args.iter()) {
        if param.ty == Type::Unit {
            continue;
        }
        if let Type::Named(sname) = &param.ty
            && val_structs.contains(sname.as_str())
            && let Some(st) = ctx.structs.get(sname.as_str())
        {
            for (fdef, slot) in st
                .fields
                .iter()
                .zip(marshal_struct_slots(st, val, &ctx, &mut store)?)
            {
                wasm_args.push(slot_to_val(&fdef.ty, slot));
            }
            continue;
        }
        let slot = marshal_slot_i64(val, &param.ty, &ctx, &mut store)?;
        wasm_args.push(slot_to_val(&param.ty, slot));
    }

    let heap_before = read_heap_ptr(&ctx, &mut store);
    let func = instance
        .get_func(&mut store, fn_name)
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;
    let ty = func.ty(&store);
    let mut results: Vec<Val> = ty
        .results()
        .map(|rt| match rt {
            ValType::I32 => Val::I32(0),
            ValType::F64 => Val::F64(0),
            _ => Val::I64(0),
        })
        .collect();

    let fault = match func.call(&mut store, &wasm_args, &mut results) {
        Ok(()) => None,
        Err(e) => match modeled_trap_name(&e, ir_fn.canonical_src.contains("(req ")) {
            Some(name) => Some(name),
            None => return Err(rt_err(format!("{e:#}"))),
        },
    };
    let return_val = if fault.is_some() {
        TypedVal::Unit
    } else if let Type::Named(sname) = &ir_fn.ret
        && val_structs.contains(sname.as_str())
        && let Some(st) = ctx.structs.get(sname.as_str())
    {
        unmarshal_val_struct(st, &results, &ctx, &store)?
    } else {
        let raw_ret = results.first().map_or(0, val_to_i64);
        unmarshal_slot_i64(raw_ret, &ir_fn.ret, &ctx, &store, 0)?
    };
    let heap_after = read_heap_ptr(&ctx, &mut store);
    let fuel_consumed = read_fuel_consumed(&store, run_cfg)?;
    let arena_bytes_used = heap_after.saturating_sub(heap_before);
    Ok((
        fault,
        build_typed_run_result(
            fn_name,
            return_val,
            fuel_consumed,
            arena_bytes_used,
            store.data(),
        ),
    ))
}

pub(crate) fn build_typed_run_result(
    fn_name: &str,
    return_val: TypedVal,
    fuel_consumed: u64,
    arena_bytes_used: u32,
    host: &VirtualHost,
) -> TypedRunResult {
    TypedRunResult {
        function: fn_name.to_owned(),
        return_val,
        fuel_consumed,
        io_log: host.io_log.clone(),
        stdout: host.stdout.clone(),
        arena_bytes_used,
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
    }
}
fn read_heap_ptr(ctx: &BridgeCtx<'_>, store: &mut Store<VirtualHost>) -> u32 {
    ctx.heap_global
        .and_then(|g| g.get(store).i32())
        .and_then(|p| u32::try_from(p).ok())
        .unwrap_or(0)
}
fn write_buf_checked(
    ctx: &BridgeCtx<'_>,
    store: &mut Store<VirtualHost>,
    data: &[u8],
    elem_len: usize,
) -> Result<i64, RuntimeError> {
    let mem = require_only_mem(ctx)?;
    let heap = ctx
        .heap_global
        .ok_or_else(|| rt_err("module does not export '__terrane_heap_ptr'"))?;
    let len = u32::try_from(elem_len).map_err(|_| rt_err("buffer arg exceeds u32 length"))?;
    write_input_buf(store, mem, heap, data, len)
}
fn marshal_slot_i64(
    val: &TypedVal,
    ty: &Type,
    ctx: &BridgeCtx<'_>,
    store: &mut Store<VirtualHost>,
) -> Result<i64, RuntimeError> {
    match (ty, val) {
        (Type::I64, TypedVal::I64(v)) => Ok(*v),
        (Type::I32, TypedVal::I32(v)) => Ok(i64::from(*v)),
        (Type::I32, TypedVal::I64(v)) => i32::try_from(*v)
            .map(i64::from)
            .map_err(|_| rt_err(format!("i32 argument {v} out of range"))),
        (Type::Bool, TypedVal::Bool(b)) => Ok(i64::from(*b)),
        (Type::Bool, TypedVal::I64(v)) if *v == 0 || *v == 1 => Ok(*v),
        (Type::Unit, TypedVal::Unit) => Ok(0),
        (Type::Bytes, TypedVal::Bytes(b)) => write_buf_checked(ctx, store, b, b.len()),
        (Type::Buf, TypedVal::Buf(v)) => {
            write_buf_checked(ctx, store, &encode_i64_slice(v), v.len())
        }
        (Type::Named(tname), _) => marshal_named_val(tname, val, ctx, store),
        _ => Err(rt_err(format!(
            "argument type mismatch: expected '{ty}', got {val}"
        ))),
    }
}
fn marshal_named_val(
    tname: &str,
    val: &TypedVal,
    ctx: &BridgeCtx<'_>,
    store: &mut Store<VirtualHost>,
) -> Result<i64, RuntimeError> {
    if let Some(en) = ctx.enums.get(tname) {
        return marshal_enum_val(en, val, ctx, store);
    }
    if let Some(st) = ctx.structs.get(tname) {
        let slots = marshal_struct_slots(st, val, ctx, store)?;
        return write_buf_checked(ctx, store, &encode_i64_slice(&slots), slots.len());
    }
    Err(rt_err(format!("unknown named type '{tname}'")))
}
fn marshal_enum_val(
    en: &EnumDef,
    val: &TypedVal,
    ctx: &BridgeCtx<'_>,
    store: &mut Store<VirtualHost>,
) -> Result<i64, RuntimeError> {
    if let TypedVal::I64(raw_tag) = val
        && !en.has_payload()
    {
        return usize::try_from(*raw_tag)
            .ok()
            .filter(|&i| i < en.variants.len())
            .map(|_| *raw_tag)
            .ok_or_else(|| rt_err(format!("tag {raw_tag} out of range for enum '{}'", en.name)));
    }
    let TypedVal::Enum { variant, fields } = val else {
        return Err(rt_err(format!(
            "expected enum '{}' variant, got {val}",
            en.name
        )));
    };
    let (tag, vdef) = en
        .variant_index(variant)
        .ok_or_else(|| rt_err(format!("unknown variant '{variant}' on enum '{}'", en.name)))?;
    if fields.len() != vdef.fields.len() {
        return Err(rt_err(format!(
            "variant '{}::{}' expects {} field(s), got {}",
            en.name,
            variant,
            vdef.fields.len(),
            fields.len()
        )));
    }
    let tag_i64 = i64::try_from(tag).unwrap_or(0);
    if !en.has_payload() {
        return Ok(tag_i64);
    }
    let mut slots = vec![0i64; en.slot_count()];
    slots[0] = tag_i64;
    for (i, (fval, fty)) in fields.iter().zip(vdef.fields.iter()).enumerate() {
        slots[1 + i] = marshal_slot_i64(fval, fty, ctx, store)?;
    }
    write_buf_checked(ctx, store, &encode_i64_slice(&slots), slots.len())
}
fn unmarshal_val_struct(
    st: &StructDef,
    results: &[Val],
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
) -> Result<TypedVal, RuntimeError> {
    if results.len() != st.fields.len() {
        return Err(rt_err(format!(
            "multi-value struct '{}' expected {} result(s), got {}",
            st.name,
            st.fields.len(),
            results.len()
        )));
    }
    let fields = st
        .fields
        .iter()
        .zip(results)
        .map(|(f, rv)| {
            Ok((
                f.name.clone(),
                unmarshal_slot_i64(val_to_i64(rv), &f.ty, ctx, store, 1)?,
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TypedVal::Struct {
        name: Some(st.name.clone()),
        fields,
    })
}
fn marshal_struct_slots(
    st: &StructDef,
    val: &TypedVal,
    ctx: &BridgeCtx<'_>,
    store: &mut Store<VirtualHost>,
) -> Result<Vec<i64>, RuntimeError> {
    let TypedVal::Struct { name, fields } = val else {
        return Err(rt_err(format!("expected struct '{}', got {val}", st.name)));
    };
    if let Some(n) = name.as_deref().filter(|&n| n != st.name) {
        return Err(rt_err(format!(
            "struct type mismatch: expected '{}', got '{n}'",
            st.name
        )));
    }
    let by_name: BTreeMap<&str, &TypedVal> = fields.iter().map(|(k, v)| (k.as_str(), v)).collect();
    if by_name.len() != st.fields.len() || fields.len() != st.fields.len() {
        return Err(rt_err(format!(
            "struct '{}' expects {} distinct field(s), got {}",
            st.name,
            st.fields.len(),
            fields.len()
        )));
    }
    st.fields
        .iter()
        .map(|f| {
            let v = by_name.get(f.name.as_str()).ok_or_else(|| {
                rt_err(format!(
                    "missing field '{}' for struct '{}'",
                    f.name, st.name
                ))
            })?;
            marshal_slot_i64(v, &f.ty, ctx, store)
        })
        .collect()
}
fn unmarshal_slot_i64(
    raw: i64,
    ty: &Type,
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
    depth: usize,
) -> Result<TypedVal, RuntimeError> {
    if depth > MAX_DECODE_DEPTH {
        return Err(rt_err("typed return value exceeded maximum nesting depth"));
    }
    match ty {
        Type::Unit => Ok(TypedVal::Unit),
        Type::I64 => Ok(TypedVal::I64(raw)),
        Type::I32 => Ok(TypedVal::I32(low_i32(raw))),
        Type::Bool => Ok(TypedVal::Bool(low_i32(raw) != 0)),
        Type::Bytes => Ok(TypedVal::Bytes(read_packed_bytes(
            store,
            require_only_mem(ctx)?,
            raw,
        )?)),
        Type::Buf => Ok(TypedVal::Buf(read_packed_i64s(
            store,
            require_only_mem(ctx)?,
            raw,
        )?)),
        Type::Named(tname) => unmarshal_named_val(tname, raw, ctx, store, depth),
        Type::F64 => Err(rt_err(
            "f64 return decoding is not yet supported in typed bridge",
        )),
    }
}
fn unmarshal_named_val(
    tname: &str,
    raw: i64,
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
    depth: usize,
) -> Result<TypedVal, RuntimeError> {
    if let Some(en) = ctx.enums.get(tname) {
        let (tag_raw, words) = if en.has_payload() {
            let w = read_words_at_handle(ctx, store, raw, en.slot_count())?;
            (w[0], w)
        } else {
            (raw, Vec::new())
        };
        let tag = usize::try_from(tag_raw).map_err(|_| {
            rt_err(format!(
                "negative discriminant {tag_raw} for enum '{tname}'"
            ))
        })?;
        let vdef = en
            .variants
            .get(tag)
            .ok_or_else(|| rt_err(format!("invalid discriminant {tag} for enum '{tname}'")))?;
        let fields = vdef
            .fields
            .iter()
            .enumerate()
            .map(|(i, fty)| unmarshal_slot_i64(words[1 + i], fty, ctx, store, depth + 1))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(TypedVal::Enum {
            variant: vdef.name.clone(),
            fields,
        });
    }
    if let Some(st) = ctx.structs.get(tname) {
        let words = read_words_at_handle(ctx, store, raw, st.fields.len())?;
        let fields = st
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                Ok((
                    f.name.clone(),
                    unmarshal_slot_i64(words[i], &f.ty, ctx, store, depth + 1)?,
                ))
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(TypedVal::Struct {
            name: Some(st.name.clone()),
            fields,
        });
    }
    Err(rt_err(format!("unknown named type '{tname}'")))
}
fn require_only_mem(ctx: &BridgeCtx<'_>) -> Result<Memory, RuntimeError> {
    ctx.memory
        .ok_or_else(|| rt_err("module does not export linear memory"))
}
fn read_words_at_handle(
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
    handle: i64,
    slot_count: usize,
) -> Result<Vec<i64>, RuntimeError> {
    crate::wasm::bridge::read_i64_slice_at(
        store,
        require_only_mem(ctx)?,
        unpack_handle(handle).0,
        slot_count,
    )
}
