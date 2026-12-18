//! General typed Host ↔ WebAssembly marshalling bridge supporting arbitrary combinations
//! of scalar (`i64`, `i32`, `bool`, `unit`), linear-memory (`bytes`, `buf`), tagged `enum`
//! (unit and payload-carrying), and fixed-layout `struct` values.

use crate::ir::{EnumDef, Module as IrModule, StructDef, Type};
use crate::wasm::bridge::{
    encode_i64_slice, read_packed_bytes, read_packed_i64s, unpack_handle, write_input_buf,
};
use crate::wasm::engine::{instantiate_cached, read_fuel_consumed};
use crate::wasm::runtime::{RunConfig, RuntimeError, VirtualHost};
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

    func.call(&mut store, &wasm_args, &mut results)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;

    let return_val = if let Type::Named(sname) = &ir_fn.ret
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
    Ok(build_typed_run_result(
        fn_name,
        return_val,
        fuel_consumed,
        arena_bytes_used,
        store.data(),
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

fn require_mem(ctx: &BridgeCtx<'_>) -> Result<(Memory, Global), RuntimeError> {
    let mem = ctx
        .memory
        .ok_or_else(|| RuntimeError::Wasmtime("module does not export linear memory".to_owned()))?;
    let heap = ctx.heap_global.ok_or_else(|| {
        RuntimeError::Wasmtime("module does not export '__terrane_heap_ptr'".to_owned())
    })?;
    Ok((mem, heap))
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
            .map_err(|_| RuntimeError::Wasmtime(format!("i32 argument {v} out of range"))),
        (Type::Bool, TypedVal::Bool(b)) => Ok(i64::from(*b)),
        (Type::Bool, TypedVal::I64(v)) if *v == 0 || *v == 1 => Ok(*v),
        (Type::Unit, TypedVal::Unit) => Ok(0),
        (Type::Bytes, TypedVal::Bytes(b)) => {
            let (mem, heap) = require_mem(ctx)?;
            let len = u32::try_from(b.len())
                .map_err(|_| RuntimeError::Wasmtime("bytes arg exceeds u32 length".to_owned()))?;
            write_input_buf(store, mem, heap, b, len)
        }
        (Type::Buf, TypedVal::Buf(v)) => {
            let (mem, heap) = require_mem(ctx)?;
            let len = u32::try_from(v.len())
                .map_err(|_| RuntimeError::Wasmtime("buf arg exceeds u32 length".to_owned()))?;
            write_input_buf(store, mem, heap, &encode_i64_slice(v), len)
        }
        (Type::Named(tname), _) => marshal_named_val(tname, val, ctx, store),
        _ => Err(RuntimeError::Wasmtime(format!(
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
        return marshal_struct_val(st, val, ctx, store);
    }
    Err(RuntimeError::Wasmtime(format!(
        "unknown named type '{tname}'"
    )))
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
        let idx = usize::try_from(*raw_tag).ok();
        if idx.is_some_and(|i| i < en.variants.len()) {
            return Ok(*raw_tag);
        }
        return Err(RuntimeError::Wasmtime(format!(
            "tag {raw_tag} out of range for enum '{}'",
            en.name
        )));
    }
    let TypedVal::Enum { variant, fields } = val else {
        return Err(RuntimeError::Wasmtime(format!(
            "expected enum '{}' variant, got {val}",
            en.name
        )));
    };
    let (tag, vdef) = en.variant_index(variant).ok_or_else(|| {
        RuntimeError::Wasmtime(format!("unknown variant '{variant}' on enum '{}'", en.name))
    })?;
    if fields.len() != vdef.fields.len() {
        return Err(RuntimeError::Wasmtime(format!(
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
    let (mem, heap) = require_mem(ctx)?;
    let len = u32::try_from(slots.len()).unwrap_or(1);
    write_input_buf(store, mem, heap, &encode_i64_slice(&slots), len)
}

fn unmarshal_val_struct(
    st: &StructDef,
    results: &[Val],
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
) -> Result<TypedVal, RuntimeError> {
    if results.len() != st.fields.len() {
        return Err(RuntimeError::Wasmtime(format!(
            "multi-value struct '{}' expected {} result(s), got {}",
            st.name,
            st.fields.len(),
            results.len()
        )));
    }
    let mut fields = Vec::with_capacity(st.fields.len());
    for (fdef, rval) in st.fields.iter().zip(results.iter()) {
        let decoded = unmarshal_slot_i64(val_to_i64(rval), &fdef.ty, ctx, store, 1)?;
        fields.push((fdef.name.clone(), decoded));
    }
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
        return Err(RuntimeError::Wasmtime(format!(
            "expected struct '{}', got {val}",
            st.name
        )));
    };
    if let Some(n) = name
        && n != &st.name
    {
        return Err(RuntimeError::Wasmtime(format!(
            "struct type mismatch: expected '{}', got '{n}'",
            st.name
        )));
    }
    let by_name: BTreeMap<&str, &TypedVal> = fields.iter().map(|(k, v)| (k.as_str(), v)).collect();
    if by_name.len() != st.fields.len() || fields.len() != st.fields.len() {
        return Err(RuntimeError::Wasmtime(format!(
            "struct '{}' expects {} distinct field(s), got {}",
            st.name,
            st.fields.len(),
            fields.len()
        )));
    }
    let mut slots = Vec::with_capacity(st.fields.len());
    for fdef in &st.fields {
        let fval = by_name.get(fdef.name.as_str()).ok_or_else(|| {
            RuntimeError::Wasmtime(format!(
                "missing field '{}' for struct '{}'",
                fdef.name, st.name
            ))
        })?;
        slots.push(marshal_slot_i64(fval, &fdef.ty, ctx, store)?);
    }
    Ok(slots)
}

fn marshal_struct_val(
    st: &StructDef,
    val: &TypedVal,
    ctx: &BridgeCtx<'_>,
    store: &mut Store<VirtualHost>,
) -> Result<i64, RuntimeError> {
    let slots = marshal_struct_slots(st, val, ctx, store)?;
    let (mem, heap) = require_mem(ctx)?;
    let len = u32::try_from(slots.len()).unwrap_or(0);
    write_input_buf(store, mem, heap, &encode_i64_slice(&slots), len)
}

fn unmarshal_slot_i64(
    raw: i64,
    ty: &Type,
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
    depth: usize,
) -> Result<TypedVal, RuntimeError> {
    if depth > MAX_DECODE_DEPTH {
        return Err(RuntimeError::Wasmtime(
            "typed return value exceeded maximum nesting depth".to_owned(),
        ));
    }
    match ty {
        Type::Unit => Ok(TypedVal::Unit),
        Type::I64 => Ok(TypedVal::I64(raw)),
        Type::I32 => Ok(TypedVal::I32(low_i32(raw))),
        Type::Bool => Ok(TypedVal::Bool(low_i32(raw) != 0)),
        Type::Bytes => {
            let mem = ctx.memory.ok_or_else(|| {
                RuntimeError::Wasmtime("module does not export linear memory".to_owned())
            })?;
            Ok(TypedVal::Bytes(read_packed_bytes(store, mem, raw)?))
        }
        Type::Buf => {
            let mem = ctx.memory.ok_or_else(|| {
                RuntimeError::Wasmtime("module does not export linear memory".to_owned())
            })?;
            Ok(TypedVal::Buf(read_packed_i64s(store, mem, raw)?))
        }
        Type::Named(tname) => unmarshal_named_val(tname, raw, ctx, store, depth),
        Type::F64 => Err(RuntimeError::Wasmtime(
            "f64 return decoding is not yet supported in typed bridge".to_owned(),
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
        if !en.has_payload() {
            let tag = usize::try_from(raw).map_err(|_| {
                RuntimeError::Wasmtime(format!("negative discriminant {raw} for enum '{tname}'"))
            })?;
            let vdef = en.variants.get(tag).ok_or_else(|| {
                RuntimeError::Wasmtime(format!("invalid discriminant {tag} for enum '{tname}'"))
            })?;
            return Ok(TypedVal::Enum {
                variant: vdef.name.clone(),
                fields: Vec::new(),
            });
        }
        let words = read_words_at_handle(ctx, store, raw, en.slot_count())?;
        let tag = usize::try_from(words[0]).map_err(|_| {
            RuntimeError::Wasmtime(format!(
                "negative discriminant {} for enum '{tname}'",
                words[0]
            ))
        })?;
        let vdef = en.variants.get(tag).ok_or_else(|| {
            RuntimeError::Wasmtime(format!("invalid discriminant {tag} for enum '{tname}'"))
        })?;
        let mut fields = Vec::with_capacity(vdef.fields.len());
        for (i, fty) in vdef.fields.iter().enumerate() {
            fields.push(unmarshal_slot_i64(
                words[1 + i],
                fty,
                ctx,
                store,
                depth + 1,
            )?);
        }
        return Ok(TypedVal::Enum {
            variant: vdef.name.clone(),
            fields,
        });
    }
    if let Some(st) = ctx.structs.get(tname) {
        let words = read_words_at_handle(ctx, store, raw, st.fields.len())?;
        let mut fields = Vec::with_capacity(st.fields.len());
        for (i, fdef) in st.fields.iter().enumerate() {
            let v = unmarshal_slot_i64(words[i], &fdef.ty, ctx, store, depth + 1)?;
            fields.push((fdef.name.clone(), v));
        }
        return Ok(TypedVal::Struct {
            name: Some(st.name.clone()),
            fields,
        });
    }
    Err(RuntimeError::Wasmtime(format!(
        "unknown named type '{tname}'"
    )))
}

fn read_words_at_handle(
    ctx: &BridgeCtx<'_>,
    store: &Store<VirtualHost>,
    handle: i64,
    slot_count: usize,
) -> Result<Vec<i64>, RuntimeError> {
    let mem = ctx
        .memory
        .ok_or_else(|| RuntimeError::Wasmtime("module does not export linear memory".to_owned()))?;
    let (ptr, _) = unpack_handle(handle);
    let byte_len = slot_count
        .checked_mul(8)
        .ok_or_else(|| RuntimeError::Wasmtime("record byte-length overflow".to_owned()))?;
    let end = ptr
        .checked_add(byte_len)
        .ok_or_else(|| RuntimeError::Wasmtime("record address overflow".to_owned()))?;
    let slice = mem.data(store).get(ptr..end).ok_or_else(|| {
        RuntimeError::Wasmtime(format!(
            "returned record handle ({ptr}..{end}) out of linear memory bounds"
        ))
    })?;
    let mut out = Vec::with_capacity(slot_count);
    for &chunk in slice.as_chunks::<8>().0 {
        out.push(i64::from_le_bytes(chunk));
    }
    Ok(out)
}
