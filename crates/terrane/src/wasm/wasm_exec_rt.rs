//! Capability-confined nested Wasmtime execution host runtime (`wasm.exec`) for `Effect::Wasm`.
//!
//! Shares the process-wide compiled-module cache ([`crate::wasm::bridge::instantiate_cached`]),
//! enforces strictly monotonic capability attenuation (`child_mask = requested & parent_mask`),
//! caps nested recursion depth (`MAX_NESTING_DEPTH`), and optionally validates emitted `.wasm`
//! outputs via `wasmparser`.

use crate::wasm::bridge::{read_packed_bytes, read_packed_i64s, write_input_buf};
use crate::wasm::engine::instantiate_cached;
use crate::wasm::guest_mem::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use wasmtime::{Caller, Linker, Val};

const WASM_EXEC_PROTO_VERSION: u8 = 1;
const MAX_NESTING_DEPTH: u8 = 4;
const MAX_ARGS: usize = 16;
pub(crate) const DEFAULT_CHILD_FUEL: u64 = 1_000_000_000;
const CAP_META_MASK: u16 = 512 | 1024;
const ALL_CAP_BITS: u16 = 2047;

const ARG_I64: u8 = 0;
const ARG_BYTES: u8 = 1;
const ARG_I64_BUF: u8 = 2;

const OUT_SCALAR: u8 = 0;
const OUT_BYTES: u8 = 1;
const OUT_I64_BUF: u8 = 2;

const FLAG_VALIDATE_WASM_OUTPUT: u8 = 1;

/// Host capability state for `(host wasm.exec ...)` attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct WasmExecHostState {
    pub(crate) nesting_depth: u8,
    pub(crate) max_child_fuel: u64,
    pub(crate) parent_allowed_mask: Option<u16>,
    pub(crate) offline: bool,
    pub(crate) typed_module: Option<std::sync::Arc<crate::ir::Module>>,
    pub(crate) calls: u64,
}

impl WasmExecHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        Self {
            nesting_depth: cfg.wasm_exec_depth,
            max_child_fuel: cfg.wasm_exec_max_fuel,
            parent_allowed_mask: cfg.allowed_effects_mask,
            offline: cfg.wasm_exec_offline,
            typed_module: cfg.wasm_exec_typed_module.clone(),
            calls: 0,
        }
    }
}

enum DecodedArg {
    Scalar(i64),
    Bytes(Vec<u8>),
    I64Buf { raw: Vec<u8>, word_count: u32 },
}

struct ExecRequest {
    fn_name: String,
    out_kind: u8,
    flags: u8,
    fuel_limit: u64,
    requested_mask: i64,
    args: Vec<DecodedArg>,
}

pub(crate) fn encode_exec_error(msg: &str) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(5 + msg.len());
    w.push_u8(1);
    w.push_u32_str(msg);
    w.into_vec()
}

fn decode_exec_request(req_bytes: &[u8]) -> Result<ExecRequest, String> {
    let mut r = TlvReader::new(req_bytes, "wasm.exec");
    let version = r.read_u8().map_err(|e| e.to_string())?;
    if version != WASM_EXEC_PROTO_VERSION {
        return Err(format!("unsupported wasm.exec protocol version {version}"));
    }
    let fn_name = r.read_str().map_err(|e| e.to_string())?;
    let out_kind = r.read_u8().map_err(|e| e.to_string())?;
    if out_kind > OUT_I64_BUF {
        return Err(format!("invalid wasm.exec output kind {out_kind}"));
    }
    let flags = r.read_u8().map_err(|e| e.to_string())?;
    let fuel_raw = r.read_i64().map_err(|e| e.to_string())?;
    let fuel_limit = u64::try_from(fuel_raw).unwrap_or(0);
    let requested_mask = r.read_i64().map_err(|e| e.to_string())?;
    let arg_count = r.read_u32().map_err(|e| e.to_string())?;
    if arg_count > MAX_ARGS {
        return Err(format!(
            "wasm.exec arg count {arg_count} exceeds limit {MAX_ARGS}"
        ));
    }
    let mut args = Vec::with_capacity(arg_count);
    for _ in 0..arg_count {
        let kind = r.read_u8().map_err(|e| e.to_string())?;
        match kind {
            ARG_I64 => args.push(DecodedArg::Scalar(r.read_i64().map_err(|e| e.to_string())?)),
            ARG_BYTES => args.push(DecodedArg::Bytes(
                r.read_bytes().map_err(|e| e.to_string())?,
            )),
            ARG_I64_BUF => {
                let word_count = r.read_u32().map_err(|e| e.to_string())?;
                let byte_len = word_count
                    .checked_mul(8)
                    .ok_or_else(|| "wasm.exec i64 buf byte length overflow".to_owned())?;
                let slice = r.take(byte_len).map_err(|e| e.to_string())?;
                let wc_u32 = u32::try_from(word_count)
                    .map_err(|_| "wasm.exec i64 buf word count exceeds u32".to_owned())?;
                args.push(DecodedArg::I64Buf {
                    raw: slice.to_vec(),
                    word_count: wc_u32,
                });
            }
            other => return Err(format!("unknown wasm.exec arg kind {other}")),
        }
    }
    Ok(ExecRequest {
        fn_name,
        out_kind,
        flags,
        fuel_limit,
        requested_mask,
        args,
    })
}

pub(crate) fn attenuate_child_mask(parent_mask: Option<u16>, requested_mask: i64) -> u16 {
    let parent_bits = parent_mask.unwrap_or(ALL_CAP_BITS);
    if requested_mask < 0 {
        // Default child mask inherits parent non-meta capabilities (attenuates `smt` & `wasm`).
        parent_bits & !CAP_META_MASK
    } else {
        let req_bits = u16::try_from(requested_mask).unwrap_or(0) & ALL_CAP_BITS;
        parent_bits & req_bits
    }
}

fn marshal_child_args(
    store: &mut wasmtime::Store<VirtualHost>,
    param_types: &[wasmtime::ValType],
    args: &[DecodedArg],
    mem_and_heap: Option<(wasmtime::Memory, wasmtime::Global)>,
) -> Result<Vec<Val>, String> {
    let mut wasm_args = Vec::with_capacity(args.len());
    for (pt, arg) in param_types.iter().zip(args.iter()) {
        match arg {
            DecodedArg::Scalar(v) => {
                let val = match pt {
                    wasmtime::ValType::I32 => Val::I32(
                        i32::try_from(*v).map_err(|_| format!("i32 argument {v} out of range"))?,
                    ),
                    _ => Val::I64(*v),
                };
                wasm_args.push(val);
            }
            DecodedArg::Bytes(bytes) => {
                let (memory, heap_global) =
                    mem_and_heap.ok_or_else(|| "missing child memory".to_owned())?;
                let len = u32::try_from(bytes.len())
                    .map_err(|_| "bytes arg exceeds u32 length".to_owned())?;
                let handle = write_input_buf(store, memory, heap_global, bytes, len)
                    .map_err(|e| e.to_string())?;
                wasm_args.push(Val::I64(handle));
            }
            DecodedArg::I64Buf { raw, word_count } => {
                let (memory, heap_global) =
                    mem_and_heap.ok_or_else(|| "missing child memory".to_owned())?;
                let handle = write_input_buf(store, memory, heap_global, raw, *word_count)
                    .map_err(|e| e.to_string())?;
                wasm_args.push(Val::I64(handle));
            }
        }
    }
    Ok(wasm_args)
}

fn read_child_output(
    store: &wasmtime::Store<VirtualHost>,
    req: &ExecRequest,
    return_i64: i64,
    mem_and_heap: Option<(wasmtime::Memory, wasmtime::Global)>,
) -> Result<Vec<u8>, String> {
    match req.out_kind {
        OUT_BYTES => {
            let (memory, _) = mem_and_heap.ok_or_else(|| "missing child memory".to_owned())?;
            let bytes = read_packed_bytes(store, memory, return_i64).map_err(|e| e.to_string())?;
            if (req.flags & FLAG_VALIDATE_WASM_OUTPUT) != 0 && !bytes.is_empty() {
                wasmparser::Validator::new()
                    .validate_all(&bytes)
                    .map_err(|e| format!("invalid emitted wasm: {e}"))?;
            }
            Ok(bytes)
        }
        OUT_I64_BUF => {
            let (memory, _) = mem_and_heap.ok_or_else(|| "missing child memory".to_owned())?;
            let words = read_packed_i64s(store, memory, return_i64).map_err(|e| e.to_string())?;
            let mut raw = Vec::with_capacity(words.len().saturating_mul(8));
            for w in words {
                raw.extend_from_slice(&w.to_le_bytes());
            }
            Ok(raw)
        }
        _ => Ok(Vec::new()),
    }
}

fn run_child_wasm(
    wasm_bytes: &[u8],
    req: &ExecRequest,
    child_cfg: &RunConfig,
) -> Result<Vec<u8>, String> {
    let (mut store, instance) =
        instantiate_cached(wasm_bytes, child_cfg).map_err(|e| e.to_string())?;

    let needs_mem =
        req.out_kind != OUT_SCALAR || req.args.iter().any(|a| !matches!(a, DecodedArg::Scalar(_)));

    let mem_and_heap = if needs_mem {
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| "child module does not export linear memory".to_owned())?;
        let heap_global = instance
            .get_global(&mut store, "__terrane_heap_ptr")
            .ok_or_else(|| "child module does not export '__terrane_heap_ptr'".to_owned())?;
        Some((memory, heap_global))
    } else {
        None
    };

    let func = instance.get_func(&mut store, &req.fn_name).ok_or_else(|| {
        format!(
            "exported function '{}' not found in child Wasm",
            req.fn_name
        )
    })?;
    let ty = func.ty(&store);
    let param_types: Vec<_> = ty.params().collect();
    if param_types.len() != req.args.len() {
        return Err(format!(
            "child function '{}' expects {} arg(s), got {}",
            req.fn_name,
            param_types.len(),
            req.args.len()
        ));
    }

    let wasm_args = marshal_child_args(&mut store, &param_types, &req.args, mem_and_heap)?;
    let mut results = vec![Val::I64(0); ty.results().len()];
    func.call(&mut store, &wasm_args, &mut results)
        .map_err(|e| format!("{e:#}"))?;

    let return_i64 = match results.first() {
        Some(Val::I64(v)) => *v,
        Some(Val::I32(v)) => i64::from(*v),
        _ => 0,
    };
    let output_payload = read_child_output(&store, req, return_i64, mem_and_heap)?;

    let fuel_remaining = store.get_fuel().map_err(|e| format!("{e:#}"))?;
    let fuel_consumed = child_cfg.fuel_limit.saturating_sub(fuel_remaining);
    let arena_bytes_used = instance
        .get_global(&mut store, "__terrane_heap_ptr")
        .and_then(|g| g.get(&mut store).i32())
        .and_then(|ptr| u32::try_from(ptr.saturating_sub(16)).ok())
        .unwrap_or(0);

    let mut w = TlvWriter::with_capacity(25 + output_payload.len());
    w.push_u8(0);
    w.push_i64(i64::from_ne_bytes(fuel_consumed.to_ne_bytes()));
    w.push_u32(usize::try_from(arena_bytes_used).unwrap_or(usize::MAX));
    w.push_i64(return_i64);
    w.push_u32(output_payload.len());
    w.push_raw(&output_payload);
    Ok(w.into_vec())
}

fn handle_wasm_exec(
    caller: &mut Caller<'_, VirtualHost>,
    wasm_handle: i64,
    req_handle: i64,
) -> wasmtime::Result<i64> {
    let wasm_bytes = read_guest_bytes(caller, wasm_handle, "wasm.exec")?;
    let req_bytes = read_guest_bytes(caller, req_handle, "wasm.exec")?;

    let (depth, max_fuel, parent_mask, offline, typed_module) = {
        let state = &mut caller.data_mut().wasm_exec_state;
        state.calls += 1;
        (
            state.nesting_depth,
            state.max_child_fuel,
            state.parent_allowed_mask,
            state.offline,
            state.typed_module.clone(),
        )
    };

    if offline {
        let resp = encode_exec_error("wasm.exec disabled in offline mode");
        return alloc_guest_bytes(caller, &resp, "wasm.exec");
    }
    if depth >= MAX_NESTING_DEPTH {
        let resp = encode_exec_error("wasm.exec nesting depth limit exceeded");
        return alloc_guest_bytes(caller, &resp, "wasm.exec");
    }

    if req_bytes.first().copied() == Some(crate::wasm::wasm_exec_typed::WASM_EXEC_PROTO_TYPED) {
        let resp = crate::wasm::wasm_exec_typed::handle_typed_exec(
            &wasm_bytes,
            &req_bytes,
            typed_module.as_ref(),
            depth,
            max_fuel,
            parent_mask,
        );
        return alloc_guest_bytes(caller, &resp, "wasm.exec");
    }

    let resp = match decode_exec_request(&req_bytes) {
        Ok(req) => {
            let requested_fuel = if req.fuel_limit == 0 {
                DEFAULT_CHILD_FUEL
            } else {
                req.fuel_limit
            };
            let child_cfg = RunConfig {
                fuel_limit: requested_fuel.min(max_fuel),
                allowed_effects_mask: Some(attenuate_child_mask(parent_mask, req.requested_mask)),
                wasm_exec_depth: depth.saturating_add(1),
                wasm_exec_max_fuel: max_fuel,
                ..RunConfig::default()
            };
            match run_child_wasm(&wasm_bytes, &req, &child_cfg) {
                Ok(bytes) => bytes,
                Err(msg) => encode_exec_error(&msg),
            }
        }
        Err(msg) => encode_exec_error(&msg),
    };
    alloc_guest_bytes(caller, &resp, "wasm.exec")
}

/// Registers the capability-confined `wasm.exec` host import on `linker`.
pub(crate) fn register_wasm_exec_host_fns(
    linker: &mut Linker<VirtualHost>,
) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "wasm.exec",
            |mut caller: Caller<'_, VirtualHost>,
             wasm_handle: i64,
             req_handle: i64|
             -> wasmtime::Result<i64> {
                handle_wasm_exec(&mut caller, wasm_handle, req_handle)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}
