//! Host ↔ WebAssembly linear-memory byte and `i64` buffer bridge for self-hosting components.

use crate::ir::{Function, Module, ParseError, decode_function_meta_tlv, decode_module_meta_tlv};
use crate::wasm::runtime::{
    RunConfig, RuntimeError, VirtualHost, instantiate_cached, read_fuel_consumed,
};
use crate::wasm::self_host_driver::BOOTSTRAP_CLI_WASM;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;
use wasmtime::{AsContextMut, Caller, Store, Val};

/// Ordered argument passed to [`run_wasm_args`] (scalars, `bytes`, and `buf` may interleave freely).
#[derive(Debug, Clone, Copy)]
pub enum WasmArg<'a> {
    /// Plain `i64` (automatically narrowed to `i32` if the target Wasm parameter is `i32`).
    Scalar(i64),
    /// Byte slice copied into linear memory and passed as a packed `bytes` handle `(ptr << 32) | len`.
    Bytes(&'a [u8]),
    /// `i64` slice copied into linear memory and passed as a packed `buf` handle `(ptr << 32) | len`.
    I64Buf(&'a [i64]),
}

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

/// Deterministic execution result from invoking a Wasm export with bridged arguments.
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
    /// Peak bytes bump-allocated in linear memory (including input buffers).
    pub arena_bytes_used: u32,
    /// Virtual `SimFs` files present after execution (empty when unused or backed by `host_root`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fs_files: BTreeMap<String, Vec<u8>>,
    /// Direct host-captured `smt.solve` [`crate::smt::ProofReport`], avoiding TLV re-decoding.
    #[serde(skip)]
    pub(crate) last_smt_report: Option<Result<crate::smt::ProofReport, String>>,
}

/// Copies any [`WasmArg::Bytes`] / [`WasmArg::I64Buf`] inputs into linear memory in declaration
/// order, invokes `fn_name` with the full ordered argument list, and decodes the return value.
pub fn run_wasm_args(
    wasm_bytes: &[u8],
    fn_name: &str,
    args: &[WasmArg<'_>],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let (mut store, instance) = instantiate_cached(wasm_bytes, run_cfg)?;

    let memory = instance.get_memory(&mut store, "memory");
    let heap_global = instance.get_global(&mut store, "__terrane_heap_ptr");
    let req_mem = || {
        memory.ok_or_else(|| {
            RuntimeError::Wasmtime("module does not export linear memory".to_owned())
        })
    };
    let req_heap = || {
        heap_global.ok_or_else(|| {
            RuntimeError::Wasmtime("module does not export '__terrane_heap_ptr'".to_owned())
        })
    };

    let (func, ty) = resolve_export_func(&mut store, &instance, fn_name, args.len())?;
    let mut wasm_args = Vec::with_capacity(args.len());
    for (pt, &arg) in ty.params().zip(args.iter()) {
        let val = match arg {
            WasmArg::Scalar(v) if matches!(pt, wasmtime::ValType::I32) => {
                Val::I32(i32::try_from(v).map_err(|_| {
                    RuntimeError::Wasmtime(format!("i32 argument {v} out of range"))
                })?)
            }
            WasmArg::Scalar(v) => Val::I64(v),
            WasmArg::Bytes(b) => {
                let len = u32::try_from(b.len())
                    .map_err(|_| RuntimeError::Wasmtime("input slice exceeds u32".to_owned()))?;
                Val::I64(write_input_buf(
                    &mut store,
                    req_mem()?,
                    req_heap()?,
                    b,
                    len,
                )?)
            }
            WasmArg::I64Buf(s) => {
                let len = u32::try_from(s.len())
                    .map_err(|_| RuntimeError::Wasmtime("input slice exceeds u32".to_owned()))?;
                Val::I64(write_input_buf(
                    &mut store,
                    req_mem()?,
                    req_heap()?,
                    &encode_i64_slice(s),
                    len,
                )?)
            }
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
        OutputKind::Bytes => (
            Some(read_packed_bytes(&store, req_mem()?, return_i64)?),
            None,
        ),
        OutputKind::I64Buf => (
            None,
            Some(read_packed_i64s(&store, req_mem()?, return_i64)?),
        ),
    };

    let fuel_consumed = read_fuel_consumed(&store, run_cfg)?;
    let arena_bytes_used = read_arena_bytes(&mut store, heap_global);

    Ok(BytesRunResult {
        function: fn_name.to_owned(),
        return_i64,
        output_bytes,
        output_i64s,
        fuel_consumed,
        io_log: store.data().io_log.clone(),
        arena_bytes_used,
        fs_files: store.data().fs_state.files.clone(),
        last_smt_report: store.data().smt_state.last_report.clone(),
    })
}

pub(crate) fn call_cli_raw(
    fn_name: &str,
    args: &[WasmArg<'_>],
    cfg: &RunConfig,
) -> Result<Vec<u8>, RuntimeError> {
    run_wasm_args(BOOTSTRAP_CLI_WASM, fn_name, args, OutputKind::Bytes, cfg)?
        .output_bytes
        .ok_or_else(|| RuntimeError::Wasmtime(format!("cli.wasm::{fn_name} returned no bytes")))
}

/// Invokes a bytes-returning export on embedded [`BOOTSTRAP_CLI_WASM`] with ordered [`WasmArg`]s.
pub fn call_cli_bytes(
    fn_name: &str,
    args: &[WasmArg<'_>],
    fuel_limit: u64,
) -> Result<Vec<u8>, RuntimeError> {
    call_cli_raw(fn_name, args, &RunConfig::with_fuel(fuel_limit))
}

/// Invokes a status-framed (`[0|payload]` / `[!=0|utf8_err]`) export on `BOOTSTRAP_CLI_WASM`.
pub fn call_cli_framed(
    fn_name: &str,
    args: &[WasmArg<'_>],
    cfg: &RunConfig,
) -> Result<Vec<u8>, String> {
    let raw = call_cli_raw(fn_name, args, cfg)
        .map_err(|e| format!("self-hosted cli.wasm::{fn_name} failed: {e}"))?;
    match raw.split_first() {
        Some((&0, rest)) => Ok(rest.to_vec()),
        Some((_, rest)) => Err(String::from_utf8_lossy(rest).into_owned()),
        None => Err(format!("cli.wasm::{fn_name} returned empty response")),
    }
}

/// Errors encountered during self-hosted S-expression lexing/parsing and IR decoding.
#[derive(Debug, Error)]
pub enum ParseModuleError {
    /// Self-hosted `sexpr_lexer.wasm` / `sexpr_parser.wasm` runtime failure.
    #[error("self-hosted parser runtime error: {0}")]
    Runtime(#[from] RuntimeError),
    /// Syntax or structural IR parse error.
    #[error("{0}")]
    Parse(#[from] ParseError),
}

fn call_ir_meta(fn_name: &str, source: &str) -> Result<Vec<u8>, ParseModuleError> {
    if source.len() > 4_194_303 {
        return Err(ParseError::Syntax {
            line: 1,
            col: 1,
            message: "IR source exceeds 4 MiB parser limit".to_owned(),
        }
        .into());
    }
    Ok(call_cli_bytes(
        fn_name,
        &[WasmArg::Bytes(source.as_bytes())],
        1_000_000_000,
    )?)
}

/// Parses a complete Terrane `(module ...)` using self-hosted `cli.wasm::parse_module_meta`.
pub fn parse_module(source: &str) -> Result<Module, ParseModuleError> {
    Ok(decode_module_meta_tlv(&call_ir_meta(
        "parse_module_meta",
        source,
    )?)?)
}

/// Parses a single standalone Terrane `(fn ...)` using self-hosted `cli.wasm::parse_function_meta`.
pub fn parse_function(source: &str) -> Result<Function, ParseModuleError> {
    Ok(decode_function_meta_tlv(&call_ir_meta(
        "parse_function_meta",
        source,
    )?)?)
}

fn call_cli_spec_export(fn_name: &str, spec_md: &str) -> Result<String, RuntimeError> {
    let payload =
        call_cli_framed_default(fn_name, &[WasmArg::Bytes(spec_md.as_bytes())], 50_000_000)
            .map_err(RuntimeError::Wasmtime)?;
    String::from_utf8(payload)
        .map_err(|e| RuntimeError::Wasmtime(format!("cli.wasm::{fn_name} invalid UTF-8: {e}")))
}

/// Parses `.trn.v.md` source and emits `OpenAPI` 3.1.0 JSON via `cli.wasm::export_openapi_md`.
pub fn export_openapi_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    call_cli_spec_export("export_openapi_md", spec_md)
}

/// Parses `.trn.v.md` source and emits its `.wit` world via `cli.wasm::export_wit_md`.
pub fn export_wit_self_hosted(spec_md: &str) -> Result<String, RuntimeError> {
    call_cli_spec_export("export_wit_md", spec_md)
}

/// Invokes a status-framed export on `BOOTSTRAP_CLI_WASM` using default config with `fuel_limit`.
pub fn call_cli_framed_default(
    fn_name: &str,
    args: &[WasmArg<'_>],
    fuel_limit: u64,
) -> Result<Vec<u8>, String> {
    call_cli_framed(fn_name, args, &RunConfig::with_fuel(fuel_limit))
}

/// Invokes a scalar-returning export on `BOOTSTRAP_CLI_WASM` with `fuel_limit`.
pub fn call_cli_scalar(
    fn_name: &str,
    args: &[WasmArg<'_>],
    fuel_limit: u64,
) -> Result<i64, RuntimeError> {
    Ok(run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        fn_name,
        args,
        OutputKind::Scalar,
        &RunConfig::with_fuel(fuel_limit),
    )?
    .return_i64)
}

/// Copies `input_bytes` into linear memory, invokes `fn_name(bytes_handle, extra_args...)`,
/// and decodes the output according to `output_kind`.
pub fn run_wasm_with_bytes(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_bytes: &[u8],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let mut args = Vec::with_capacity(1 + extra_args.len());
    args.push(WasmArg::Bytes(input_bytes));
    args.extend(extra_args.iter().copied().map(WasmArg::Scalar));
    run_wasm_args(wasm_bytes, fn_name, &args, output_kind, run_cfg)
}

pub(crate) fn decode_le_i64s(raw: &[u8]) -> Vec<i64> {
    raw.as_chunks::<8>()
        .0
        .iter()
        .copied()
        .map(i64::from_le_bytes)
        .collect()
}

pub(crate) fn encode_i64_slice(input_i64s: &[i64]) -> Vec<u8> {
    input_i64s.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub(crate) fn resolve_export_func(
    store: &mut Store<VirtualHost>,
    instance: &wasmtime::Instance,
    fn_name: &str,
    actual_arity: usize,
) -> Result<(wasmtime::Func, wasmtime::FuncType), RuntimeError> {
    let func = instance
        .get_func(&mut *store, fn_name)
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;
    let ty = func.ty(&*store);
    if ty.params().len() != actual_arity {
        return Err(RuntimeError::ArityMismatch {
            name: fn_name.to_owned(),
            expected: ty.params().len(),
            actual: actual_arity,
        });
    }
    Ok((func, ty))
}

pub(crate) fn read_arena_bytes(
    store: &mut Store<VirtualHost>,
    heap: Option<wasmtime::Global>,
) -> u32 {
    heap.and_then(|g| g.get(&mut *store).i32())
        .and_then(|ptr| u32::try_from(ptr.saturating_sub(16)).ok())
        .unwrap_or(0)
}

pub(crate) fn unpack_handle(handle: i64) -> (usize, usize) {
    let bits = handle.cast_unsigned();
    (
        usize::try_from(bits >> 32).unwrap_or(usize::MAX),
        usize::try_from(bits & 0xFFFF_FFFF).unwrap_or(usize::MAX),
    )
}

fn alloc_and_write<C: AsContextMut<Data = VirtualHost>>(
    mut ctx: C,
    memory: wasmtime::Memory,
    heap_global: wasmtime::Global,
    input: &[u8],
    handle_len: u32,
) -> Result<i64, String> {
    let raw_ptr = heap_global
        .get(&mut ctx)
        .i32()
        .ok_or_else(|| "invalid __terrane_heap_ptr global".to_owned())?;
    let ptr = u32::try_from(raw_ptr).map_err(|_| "negative __terrane_heap_ptr".to_owned())?;
    let byte_len = u32::try_from(input.len()).map_err(|_| "buffer exceeds u32".to_owned())?;
    let aligned = byte_len
        .checked_add(7)
        .map(|v| v & !7)
        .ok_or_else(|| "alignment overflow".to_owned())?;
    let next_ptr = ptr
        .checked_add(aligned)
        .ok_or_else(|| "linear memory arena overflow".to_owned())?;
    let needed = usize::try_from(next_ptr).map_err(|_| "linear memory size overflow".to_owned())?;
    let cur = memory.data_size(&ctx);
    if needed > cur {
        let pages = u64::try_from((needed - cur).div_ceil(65_536))
            .map_err(|_| "page count overflow".to_owned())?;
        memory
            .grow(&mut ctx, pages)
            .map_err(|e| format!("failed to grow Wasm memory: {e}"))?;
    }
    if !input.is_empty() {
        let start = usize::try_from(ptr).map_err(|_| "invalid memory pointer".to_owned())?;
        memory.data_mut(&mut ctx)[start..start + input.len()].copy_from_slice(input);
    }
    let next_i32 =
        i32::try_from(next_ptr).map_err(|_| "arena pointer exceeded 2 GiB".to_owned())?;
    heap_global
        .set(&mut ctx, Val::I32(next_i32))
        .map_err(|e| e.to_string())?;
    Ok(((u64::from(ptr) << 32) | u64::from(handle_len)).cast_signed())
}

fn read_mem_slice<'a>(
    data: &'a [u8],
    ptr: usize,
    len: usize,
    label: &str,
) -> Result<&'a [u8], String> {
    let end = ptr
        .checked_add(len)
        .ok_or_else(|| format!("{label} handle overflow"))?;
    data.get(ptr..end)
        .ok_or_else(|| format!("{label} handle ({ptr}..{end}) out of bounds"))
}

pub(crate) fn write_input_buf(
    store: &mut Store<VirtualHost>,
    memory: wasmtime::Memory,
    heap_global: wasmtime::Global,
    input: &[u8],
    handle_len: u32,
) -> Result<i64, RuntimeError> {
    alloc_and_write(store, memory, heap_global, input, handle_len).map_err(RuntimeError::Wasmtime)
}

pub(crate) fn read_packed_bytes(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    handle: i64,
) -> Result<Vec<u8>, RuntimeError> {
    let (ptr, len) = unpack_handle(handle);
    read_mem_slice(memory.data(store), ptr, len, "returned bytes")
        .map(<[u8]>::to_vec)
        .map_err(RuntimeError::Wasmtime)
}

pub(crate) fn read_i64_slice_at(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    ptr: usize,
    len: usize,
) -> Result<Vec<i64>, RuntimeError> {
    let byte_len = len
        .checked_mul(8)
        .ok_or_else(|| RuntimeError::Wasmtime("buf handle byte-length overflow".to_owned()))?;
    read_mem_slice(memory.data(store), ptr, byte_len, "buf")
        .map(decode_le_i64s)
        .map_err(RuntimeError::Wasmtime)
}

pub(crate) fn read_packed_i64s(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    handle: i64,
) -> Result<Vec<i64>, RuntimeError> {
    let (ptr, len) = unpack_handle(handle);
    read_i64_slice_at(store, memory, ptr, len)
}

pub(crate) fn read_guest_bytes(
    caller: &mut Caller<'_, VirtualHost>,
    handle: i64,
    op_name: &str,
) -> wasmtime::Result<Vec<u8>> {
    let (ptr, len) = unpack_handle(handle);
    let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
        return Err(wasmtime::Error::msg(format!(
            "{op_name}: missing linear memory"
        )));
    };
    read_mem_slice(mem.data(&*caller), ptr, len, op_name)
        .map(<[u8]>::to_vec)
        .map_err(wasmtime::Error::msg)
}

pub(crate) fn alloc_guest_bytes(
    caller: &mut Caller<'_, VirtualHost>,
    data: &[u8],
    op_name: &str,
) -> wasmtime::Result<i64> {
    let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
        return Err(wasmtime::Error::msg(format!(
            "{op_name} requires exported linear memory"
        )));
    };
    let Some(wasmtime::Extern::Global(heap_global)) = caller.get_export("__terrane_heap_ptr")
    else {
        return Err(wasmtime::Error::msg(format!(
            "{op_name} requires exported '__terrane_heap_ptr'"
        )));
    };
    let handle_len = u32::try_from(data.len()).map_err(|_| wasmtime::Error::msg("len overflow"))?;
    alloc_and_write(caller, mem, heap_global, data, handle_len)
        .map_err(|e| wasmtime::Error::msg(format!("{op_name}: {e}")))
}
