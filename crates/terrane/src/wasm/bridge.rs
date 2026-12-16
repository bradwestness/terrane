//! Host ↔ WebAssembly linear-memory byte and `i64` buffer bridge for self-hosting components.

pub(crate) use crate::wasm::bridge_mem::{
    read_packed_bytes, read_packed_i64s, unpack_handle, write_input_buf,
};
use crate::wasm::runtime::{RunConfig, RuntimeError, VirtualHost};
use crate::wasm::sandbox::{build_host_linker_for_mask, verify_module_imports};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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
    /// Virtual `SimFs` files present after execution (empty when unused or backed by `host_root`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fs_files: BTreeMap<String, Vec<u8>>,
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

/// Copies `slices` into linear memory and calls `fn_name(b0, b1, ..., extra_args...)`.
pub fn run_wasm_with_bytes_slices(
    wasm_bytes: &[u8],
    fn_name: &str,
    slices: &[&[u8]],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    run_wasm_with_raw_args(
        wasm_bytes,
        fn_name,
        &[],
        slices,
        extra_args,
        output_kind,
        run_cfg,
    )
}

/// Copies `slices` into linear memory and calls `fn_name(prefix_args..., b0, ..., extra_args...)`.
pub fn run_wasm_with_raw_args(
    wasm_bytes: &[u8],
    fn_name: &str,
    prefix_args: &[i64],
    slices: &[&[u8]],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let mut bufs = Vec::with_capacity(slices.len());
    for &s in slices {
        let len =
            u32::try_from(s.len()).map_err(|_| RuntimeError::Wasmtime("slice > u32".into()))?;
        bufs.push((s, len));
    }
    run_wasm_with_raw_bufs(
        wasm_bytes,
        fn_name,
        prefix_args,
        &bufs,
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

const MAX_CACHED_MODULES: usize = 256;

struct SharedRuntime {
    engine: Engine,
    linker: Linker<VirtualHost>,
    pinned_keys: std::collections::HashSet<[u8; 32]>,
    pinned_modules: Mutex<HashMap<[u8; 32], Module>>,
    modules: Mutex<HashMap<[u8; 32], Module>>,
}

static SHARED_RUNTIME: OnceLock<Result<SharedRuntime, String>> = OnceLock::new();

fn shared_runtime() -> Result<&'static SharedRuntime, RuntimeError> {
    match SHARED_RUNTIME.get_or_init(|| {
        let mut cfg = Config::new();
        cfg.consume_fuel(true);
        let engine = Engine::new(&cfg).map_err(|e| e.to_string())?;
        let linker = build_host_linker_for_mask(&engine, None).map_err(|e| e.to_string())?;
        let mut pinned_keys: std::collections::HashSet<[u8; 32]> = crate::wasm::BOOTSTRAP_PASSES
            .iter()
            .map(|(_, bytes)| *blake3::hash(bytes).as_bytes())
            .collect();
        pinned_keys.insert(*blake3::hash(crate::wasm::BOOTSTRAP_CLI_WASM).as_bytes());
        Ok(SharedRuntime {
            engine,
            linker,
            pinned_keys,
            pinned_modules: Mutex::new(HashMap::new()),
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
    let key = *blake3::hash(wasm_bytes).as_bytes();
    let is_pinned = rt.pinned_keys.contains(&key);
    let cache_map = if is_pinned {
        &rt.pinned_modules
    } else {
        &rt.modules
    };
    let module = {
        let guard = cache_map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(&key).cloned()
    };
    let module = if let Some(m) = module {
        m
    } else {
        let compiled = Module::new(&rt.engine, wasm_bytes)
            .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
        let mut guard = cache_map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !is_pinned && guard.len() >= MAX_CACHED_MODULES {
            guard.clear();
        }
        guard.insert(key, compiled.clone());
        compiled
    };
    let mut store = Store::new(&rt.engine, VirtualHost::new(run_cfg));
    store
        .set_fuel(run_cfg.fuel_limit)
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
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
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;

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
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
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
        fs_files: store.data().fs_state.files.clone(),
    })
}
