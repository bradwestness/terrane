//! Host ↔ WebAssembly linear-memory byte and `i64` buffer bridge for self-hosting components.

use crate::runtime::{RunConfig, RuntimeError, VirtualHost};
use crate::sandbox::{build_host_linker_for_mask, verify_module_imports};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use wasmtime::{Config, Engine, Linker, Module, Store, Val};

/// How to interpret the return value of a bridged Wasm invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    /// Return a plain `i64` scalar value.
    Scalar,
    /// Interpret the returned `i64` as a packed `bytes` handle `(ptr << 32) | len` and read `Vec<u8>`.
    Bytes,
    /// Interpret the returned `i64` as a packed `buf` handle `(ptr << 32) | len` and read `Vec<i64>`.
    I64Buf,
}

/// Deterministic execution result from invoking a Wasm export with an input byte slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BytesRunResult {
    /// Exported function name invoked.
    pub function: String,
    /// Raw `i64` return value (scalar value or packed handle).
    pub return_i64: i64,
    /// Decoded output bytes when [`OutputKind::Bytes`] was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_bytes: Option<Vec<u8>>,
    /// Decoded output `i64` slice when [`OutputKind::I64Buf`] was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_i64s: Option<Vec<i64>>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
    /// Captured `io.write_i64` host log values.
    pub io_log: Vec<i64>,
    /// Peak bytes bump-allocated in linear memory (including the input buffer).
    pub arena_bytes_used: u32,
}

/// Copies `input_bytes` into the Wasm module's linear-memory arena, invokes `fn_name(bytes_handle, extra_args...)`,
/// and decodes the output according to `output_kind`.
pub fn run_wasm_with_bytes(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_bytes: &[u8],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let elem_len = u32::try_from(input_bytes.len())
        .map_err(|_| RuntimeError::Wasmtime("input byte slice exceeds u32 length".to_owned()))?;
    run_wasm_with_raw_bufs(
        wasm_bytes,
        fn_name,
        &[],
        &[(input_bytes, elem_len)],
        extra_args,
        output_kind,
        run_cfg,
    )
}

/// Copies `input_i64s` into the Wasm module's linear-memory arena as a packed `buf` handle,
/// invokes `fn_name(buf_handle, extra_args...)`, and decodes the output according to `output_kind`.
pub fn run_wasm_with_i64s(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_i64s: &[i64],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let elem_len = u32::try_from(input_i64s.len())
        .map_err(|_| RuntimeError::Wasmtime("input i64 slice exceeds u32 length".to_owned()))?;
    let raw = encode_i64_slice(input_i64s);
    run_wasm_with_raw_bufs(
        wasm_bytes,
        fn_name,
        &[],
        &[(&raw, elem_len)],
        extra_args,
        output_kind,
        run_cfg,
    )
}

/// Copies both `input_bytes` (`bytes`) and `input_i64s` (`buf`) into linear memory,
/// invokes `fn_name(bytes_handle, buf_handle)`, and decodes the output.
pub fn run_wasm_with_bytes_and_i64s(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_bytes: &[u8],
    input_i64s: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    run_wasm_with_bytes_i64s_and_args(
        wasm_bytes,
        fn_name,
        input_bytes,
        input_i64s,
        &[],
        output_kind,
        run_cfg,
    )
}

/// Copies both `input_bytes` (`bytes`) and `input_i64s` (`buf`) into linear memory,
/// invokes `fn_name(bytes_handle, buf_handle, extra_args...)`, and decodes the output.
pub fn run_wasm_with_bytes_i64s_and_args(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_bytes: &[u8],
    input_i64s: &[i64],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let bytes_len = u32::try_from(input_bytes.len())
        .map_err(|_| RuntimeError::Wasmtime("input byte slice exceeds u32 length".to_owned()))?;
    let i64_len = u32::try_from(input_i64s.len())
        .map_err(|_| RuntimeError::Wasmtime("input i64 slice exceeds u32 length".to_owned()))?;
    let raw_i64s = encode_i64_slice(input_i64s);
    run_wasm_with_raw_bufs(
        wasm_bytes,
        fn_name,
        &[],
        &[(input_bytes, bytes_len), (&raw_i64s, i64_len)],
        extra_args,
        output_kind,
        run_cfg,
    )
}

pub(crate) fn run_wasm_with_bytes_i64s_and_bytes(
    wasm_bytes: &[u8],
    fn_name: &str,
    first_bytes: &[u8],
    input_i64s: &[i64],
    second_bytes: &[u8],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let len1 = u32::try_from(first_bytes.len())
        .map_err(|_| RuntimeError::Wasmtime("input byte slice exceeds u32 length".to_owned()))?;
    let i64_len = u32::try_from(input_i64s.len())
        .map_err(|_| RuntimeError::Wasmtime("input i64 slice exceeds u32 length".to_owned()))?;
    let len2 = u32::try_from(second_bytes.len())
        .map_err(|_| RuntimeError::Wasmtime("input byte slice exceeds u32 length".to_owned()))?;
    let raw_i64s = encode_i64_slice(input_i64s);
    run_wasm_with_raw_bufs(
        wasm_bytes,
        fn_name,
        &[],
        &[
            (first_bytes, len1),
            (&raw_i64s, i64_len),
            (second_bytes, len2),
        ],
        &[],
        output_kind,
        run_cfg,
    )
}

pub(crate) fn run_wasm_with_prefix_and_i64_bufs(
    wasm_bytes: &[u8],
    fn_name: &str,
    prefix_args: &[i64],
    i64_bufs: &[&[i64]],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let encoded: Vec<(Vec<u8>, u32)> = i64_bufs
        .iter()
        .map(|s| {
            let len = u32::try_from(s.len()).map_err(|_| {
                RuntimeError::Wasmtime("input i64 slice exceeds u32 length".to_owned())
            })?;
            Ok((encode_i64_slice(s), len))
        })
        .collect::<Result<_, RuntimeError>>()?;
    let refs: Vec<(&[u8], u32)> = encoded.iter().map(|(v, l)| (v.as_slice(), *l)).collect();
    run_wasm_with_raw_bufs(
        wasm_bytes,
        fn_name,
        prefix_args,
        &refs,
        &[],
        output_kind,
        run_cfg,
    )
}

pub(crate) fn encode_i64_slice(input_i64s: &[i64]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(input_i64s.len().saturating_mul(8));
    for &v in input_i64s {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    raw
}

const MAX_CACHED_MODULES: usize = 64;

struct SharedRuntime {
    engine: Engine,
    linker: Linker<VirtualHost>,
    modules: Mutex<HashMap<Vec<u8>, Module>>,
}

static SHARED_RUNTIME: OnceLock<Result<SharedRuntime, String>> = OnceLock::new();

fn shared_runtime() -> Result<&'static SharedRuntime, RuntimeError> {
    match SHARED_RUNTIME.get_or_init(|| {
        let mut cfg = Config::new();
        cfg.consume_fuel(true);
        let engine = Engine::new(&cfg).map_err(|e| e.to_string())?;
        let linker = build_host_linker_for_mask(&engine, None).map_err(|e| e.to_string())?;
        Ok(SharedRuntime {
            engine,
            linker,
            modules: Mutex::new(HashMap::new()),
        })
    }) {
        Ok(rt) => Ok(rt),
        Err(msg) => Err(RuntimeError::Wasmtime(msg.clone())),
    }
}

/// Instantiates `wasm_bytes` in a fresh isolated `Store` using the process-wide compiled-module
/// cache (sharing only immutable `Engine`/`Linker`/`Module`; every run gets a fresh `Store` & `Instance`).
pub(crate) fn instantiate_cached(
    wasm_bytes: &[u8],
    run_cfg: &RunConfig,
) -> Result<(Store<VirtualHost>, wasmtime::Instance), RuntimeError> {
    let rt = shared_runtime()?;
    let module = {
        let guard = rt
            .modules
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(wasm_bytes).cloned()
    };
    let module = if let Some(m) = module {
        m
    } else {
        let compiled = Module::new(&rt.engine, wasm_bytes)
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
        let mut guard = rt
            .modules
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.len() >= MAX_CACHED_MODULES {
            guard.clear();
        }
        guard.insert(wasm_bytes.to_vec(), compiled.clone());
        compiled
    };
    let mut store = Store::new(&rt.engine, VirtualHost::new(run_cfg));
    store
        .set_fuel(run_cfg.fuel_limit)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    let instance = if let Some(mask) = run_cfg.allowed_effects_mask {
        verify_module_imports(&module, mask)?;
        build_host_linker_for_mask(&rt.engine, Some(mask))?
            .instantiate(&mut store, &module)
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?
    } else {
        rt.linker
            .instantiate(&mut store, &module)
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?
    };
    Ok((store, instance))
}

pub(crate) fn run_wasm_with_raw_bufs(
    wasm_bytes: &[u8],
    fn_name: &str,
    prefix_args: &[i64],
    bufs: &[(&[u8], u32)],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let (mut store, instance) = instantiate_cached(wasm_bytes, run_cfg)?;

    let memory = instance
        .get_memory(&mut store, "memory")
        .ok_or_else(|| RuntimeError::Wasmtime("module does not export linear memory".to_owned()))?;
    let heap_global = instance
        .get_global(&mut store, "__terrane_heap_ptr")
        .ok_or_else(|| {
            RuntimeError::Wasmtime("module does not export '__terrane_heap_ptr'".to_owned())
        })?;

    let mut handles = Vec::with_capacity(bufs.len());
    for &(raw_bytes, handle_len) in bufs {
        handles.push(write_input_buf(
            &mut store,
            memory,
            heap_global,
            raw_bytes,
            handle_len,
        )?);
    }

    let func = instance
        .get_func(&mut store, fn_name)
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;
    let ty = func.ty(&store);
    let expected_arity = ty.params().len();
    let actual_arity = prefix_args.len() + handles.len() + extra_args.len();
    if expected_arity != actual_arity {
        return Err(RuntimeError::ArityMismatch {
            name: fn_name.to_owned(),
            expected: expected_arity,
            actual: actual_arity,
        });
    }

    let mut wasm_args = Vec::with_capacity(actual_arity);
    for (pt, &v) in ty.params().zip(prefix_args.iter()) {
        let val = match pt {
            wasmtime::ValType::I32 => Val::I32(i32::try_from(v).map_err(|_| {
                RuntimeError::Wasmtime(format!("i32 prefix argument {v} out of range"))
            })?),
            _ => Val::I64(v),
        };
        wasm_args.push(val);
    }
    for h in handles {
        wasm_args.push(Val::I64(h));
    }
    for (pt, &v) in ty
        .params()
        .skip(prefix_args.len() + bufs.len())
        .zip(extra_args.iter())
    {
        let val =
            match pt {
                wasmtime::ValType::I32 => Val::I32(i32::try_from(v).map_err(|_| {
                    RuntimeError::Wasmtime(format!("i32 argument {v} out of range"))
                })?),
                _ => Val::I64(v),
            };
        wasm_args.push(val);
    }

    let mut results = vec![Val::I64(0); ty.results().len()];
    func.call(&mut store, &wasm_args, &mut results)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let return_i64 = match results.first() {
        Some(Val::I64(v)) => *v,
        Some(Val::I32(v)) => i64::from(*v),
        _ => 0,
    };

    let (output_bytes, output_i64s) = match output_kind {
        OutputKind::Scalar => (None, None),
        OutputKind::Bytes => (Some(read_packed_bytes(&store, memory, return_i64)?), None),
        OutputKind::I64Buf => (None, Some(read_packed_i64s(&store, memory, return_i64)?)),
    };

    let fuel_remaining = store
        .get_fuel()
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    let arena_bytes_used = heap_global
        .get(&mut store)
        .i32()
        .and_then(|ptr| u32::try_from(ptr.saturating_sub(16)).ok())
        .unwrap_or(0);

    Ok(BytesRunResult {
        function: fn_name.to_owned(),
        return_i64,
        output_bytes,
        output_i64s,
        fuel_consumed: run_cfg.fuel_limit.saturating_sub(fuel_remaining),
        io_log: store.data().io_log.clone(),
        arena_bytes_used,
    })
}

pub(crate) fn write_input_buf(
    store: &mut Store<VirtualHost>,
    memory: wasmtime::Memory,
    heap_global: wasmtime::Global,
    input: &[u8],
    handle_len: u32,
) -> Result<i64, RuntimeError> {
    let raw_ptr = heap_global
        .get(&mut *store)
        .i32()
        .ok_or_else(|| RuntimeError::Wasmtime("invalid __terrane_heap_ptr global".to_owned()))?;
    let ptr = u32::try_from(raw_ptr)
        .map_err(|_| RuntimeError::Wasmtime("negative __terrane_heap_ptr".to_owned()))?;
    let byte_len = u32::try_from(input.len())
        .map_err(|_| RuntimeError::Wasmtime("input buffer exceeds u32 byte length".to_owned()))?;
    let aligned_len = byte_len
        .checked_add(7)
        .map(|v| v & !7)
        .ok_or_else(|| RuntimeError::Wasmtime("input length alignment overflow".to_owned()))?;
    let next_ptr = ptr
        .checked_add(aligned_len)
        .ok_or_else(|| RuntimeError::Wasmtime("linear memory arena overflow".to_owned()))?;

    let needed = usize::try_from(next_ptr)
        .map_err(|_| RuntimeError::Wasmtime("linear memory size overflow".to_owned()))?;
    let cur_size = memory.data_size(&*store);
    if needed > cur_size {
        let extra_bytes = needed - cur_size;
        let extra_pages = u64::try_from(extra_bytes.div_ceil(65_536))
            .map_err(|_| RuntimeError::Wasmtime("memory page count overflow".to_owned()))?;
        memory
            .grow(&mut *store, extra_pages)
            .map_err(|e| RuntimeError::Wasmtime(format!("failed to grow Wasm memory: {e}")))?;
    }

    let start = usize::try_from(ptr)
        .map_err(|_| RuntimeError::Wasmtime("invalid memory pointer".to_owned()))?;
    let end = start + input.len();
    memory.data_mut(&mut *store)[start..end].copy_from_slice(input);

    let next_ptr_i32 = i32::try_from(next_ptr)
        .map_err(|_| RuntimeError::Wasmtime("arena pointer exceeded 2 GiB i32 range".to_owned()))?;
    heap_global
        .set(&mut *store, Val::I32(next_ptr_i32))
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let packed = (u64::from(ptr) << 32) | u64::from(handle_len);
    Ok(i64::from_ne_bytes(packed.to_ne_bytes()))
}

pub(crate) fn unpack_handle(handle: i64) -> (usize, usize) {
    let bits = u64::from_ne_bytes(handle.to_ne_bytes());
    let ptr = usize::try_from(bits >> 32).unwrap_or(usize::MAX);
    let len = usize::try_from(bits & 0xFFFF_FFFF).unwrap_or(usize::MAX);
    (ptr, len)
}

pub(crate) fn read_packed_bytes(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    handle: i64,
) -> Result<Vec<u8>, RuntimeError> {
    let (ptr, len) = unpack_handle(handle);
    let end = ptr
        .checked_add(len)
        .ok_or_else(|| RuntimeError::Wasmtime("returned bytes handle overflowed".to_owned()))?;
    let slice = memory.data(store).get(ptr..end).ok_or_else(|| {
        RuntimeError::Wasmtime(format!(
            "returned bytes handle ({ptr}..{end}) out of linear memory bounds"
        ))
    })?;
    Ok(slice.to_vec())
}

pub(crate) fn read_packed_i64s(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    handle: i64,
) -> Result<Vec<i64>, RuntimeError> {
    let (ptr, len) = unpack_handle(handle);
    let byte_len = len.checked_mul(8).ok_or_else(|| {
        RuntimeError::Wasmtime("returned buf handle byte-length overflow".to_owned())
    })?;
    let end = ptr
        .checked_add(byte_len)
        .ok_or_else(|| RuntimeError::Wasmtime("returned buf handle overflowed".to_owned()))?;
    let slice = memory.data(store).get(ptr..end).ok_or_else(|| {
        RuntimeError::Wasmtime(format!(
            "returned buf handle ({ptr}..{end}) out of linear memory bounds"
        ))
    })?;
    let mut out = Vec::with_capacity(len);
    for &chunk in slice.as_chunks::<8>().0 {
        out.push(i64::from_le_bytes(chunk));
    }
    Ok(out)
}
