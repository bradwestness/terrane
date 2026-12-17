//! Host ↔ WebAssembly linear-memory byte and `i64` buffer bridge for self-hosting components.

pub(crate) use crate::wasm::bridge_mem::{
    read_packed_bytes, read_packed_i64s, unpack_handle, write_input_buf,
};
use crate::wasm::engine::{instantiate_cached, read_fuel_consumed};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::seeds::BOOTSTRAP_CLI_WASM;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wasmtime::Val;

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

    let memory = instance
        .get_memory(&mut store, "memory")
        .ok_or_else(|| RuntimeError::Wasmtime("module does not export linear memory".to_owned()))?;
    let heap_global = instance
        .get_global(&mut store, "__terrane_heap_ptr")
        .ok_or_else(|| {
            RuntimeError::Wasmtime("module does not export '__terrane_heap_ptr'".to_owned())
        })?;

    let func = instance
        .get_func(&mut store, fn_name)
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;
    let ty = func.ty(&store);
    let expected_arity = ty.params().len();
    if expected_arity != args.len() {
        return Err(RuntimeError::ArityMismatch {
            name: fn_name.to_owned(),
            expected: expected_arity,
            actual: args.len(),
        });
    }

    let mut wasm_args = Vec::with_capacity(args.len());
    for (pt, arg) in ty.params().zip(args.iter()) {
        let val = match *arg {
            WasmArg::Scalar(v) => match pt {
                wasmtime::ValType::I32 => Val::I32(i32::try_from(v).map_err(|_| {
                    RuntimeError::Wasmtime(format!("i32 argument {v} out of range"))
                })?),
                _ => Val::I64(v),
            },
            WasmArg::Bytes(b) => {
                let len = u32::try_from(b.len()).map_err(|_| {
                    RuntimeError::Wasmtime("input byte slice exceeds u32 length".to_owned())
                })?;
                Val::I64(write_input_buf(&mut store, memory, heap_global, b, len)?)
            }
            WasmArg::I64Buf(s) => {
                let len = u32::try_from(s.len()).map_err(|_| {
                    RuntimeError::Wasmtime("input i64 slice exceeds u32 length".to_owned())
                })?;
                let raw = encode_i64_slice(s);
                Val::I64(write_input_buf(&mut store, memory, heap_global, &raw, len)?)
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
        OutputKind::Bytes => (Some(read_packed_bytes(&store, memory, return_i64)?), None),
        OutputKind::I64Buf => (None, Some(read_packed_i64s(&store, memory, return_i64)?)),
    };

    let fuel_consumed = read_fuel_consumed(&store, run_cfg)?;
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
        fuel_consumed,
        io_log: store.data().io_log.clone(),
        arena_bytes_used,
        fs_files: store.data().fs_state.files.clone(),
    })
}

/// Invokes a bytes-returning export on embedded [`BOOTSTRAP_CLI_WASM`] with ordered [`WasmArg`]s.
pub fn call_cli_bytes(
    fn_name: &str,
    args: &[WasmArg<'_>],
    fuel_limit: u64,
) -> Result<Vec<u8>, RuntimeError> {
    let cfg = RunConfig {
        fuel_limit,
        ..RunConfig::default()
    };
    run_wasm_args(BOOTSTRAP_CLI_WASM, fn_name, args, OutputKind::Bytes, &cfg)?
        .output_bytes
        .ok_or_else(|| RuntimeError::Wasmtime(format!("cli.wasm::{fn_name} returned no bytes")))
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
    let mut args = Vec::with_capacity(prefix_args.len() + slices.len() + extra_args.len());
    args.extend(prefix_args.iter().copied().map(WasmArg::Scalar));
    args.extend(slices.iter().copied().map(WasmArg::Bytes));
    args.extend(extra_args.iter().copied().map(WasmArg::Scalar));
    run_wasm_args(wasm_bytes, fn_name, &args, output_kind, run_cfg)
}

/// Copies `input_i64s` into linear memory as a `buf` handle and invokes `fn_name(buf, extra_args...)`.
pub fn run_wasm_with_i64s(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_i64s: &[i64],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let mut args = Vec::with_capacity(1 + extra_args.len());
    args.push(WasmArg::I64Buf(input_i64s));
    args.extend(extra_args.iter().copied().map(WasmArg::Scalar));
    run_wasm_args(wasm_bytes, fn_name, &args, output_kind, run_cfg)
}

/// Copies `input_bytes` (`bytes`) and `input_i64s` (`buf`) and invokes `fn_name(bytes, buf)`.
pub fn run_wasm_with_bytes_and_i64s(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_bytes: &[u8],
    input_i64s: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    run_wasm_args(
        wasm_bytes,
        fn_name,
        &[WasmArg::Bytes(input_bytes), WasmArg::I64Buf(input_i64s)],
        output_kind,
        run_cfg,
    )
}

/// Copies `input_bytes` and `input_i64s` and invokes `fn_name(bytes, buf, extra_args...)`.
pub fn run_wasm_with_bytes_i64s_and_args(
    wasm_bytes: &[u8],
    fn_name: &str,
    input_bytes: &[u8],
    input_i64s: &[i64],
    extra_args: &[i64],
    output_kind: OutputKind,
    run_cfg: &RunConfig,
) -> Result<BytesRunResult, RuntimeError> {
    let mut args = Vec::with_capacity(2 + extra_args.len());
    args.push(WasmArg::Bytes(input_bytes));
    args.push(WasmArg::I64Buf(input_i64s));
    args.extend(extra_args.iter().copied().map(WasmArg::Scalar));
    run_wasm_args(wasm_bytes, fn_name, &args, output_kind, run_cfg)
}

pub(crate) fn encode_i64_slice(input_i64s: &[i64]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(input_i64s.len().saturating_mul(8));
    for &v in input_i64s {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm::{emit_wasm, parse_module};

    #[test]
    fn run_wasm_args_supports_arbitrary_interleaved_argument_order() {
        let src = r"(module demo/interleaved
          (fn mix
            (params (val a i64) (ref b1 bytes) (val c i64) (ref nums buf) (ref b2 bytes))
            (eff)
            (req (and (ge (len b1) 1) (ge (len nums) 2) (ge (len b2) 1)))
            (ret i64)
            (body
              (ret (add a (add (load_u8 b1 0) (add c (add (load nums 1) (load_u8 b2 0)))))))))";
        let m = parse_module(src).expect("parse");
        let wasm = emit_wasm(&m).expect("emit");
        let res = run_wasm_args(
            &wasm,
            "mix",
            &[
                WasmArg::Scalar(10),
                WasmArg::Bytes(b"A"),
                WasmArg::Scalar(5),
                WasmArg::I64Buf(&[100, 200]),
                WasmArg::Bytes(b"\x07"),
            ],
            OutputKind::Scalar,
            &RunConfig::default(),
        )
        .expect("run");
        assert_eq!(res.return_i64, 10 + 65 + 5 + 200 + 7);
    }
}
