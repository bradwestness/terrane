//! Direct WebAssembly binary emission, `wasmparser` validation, Cranelift AOT precompilation,
//! and deterministic `wasmtime` execution with instruction fuel profiling and virtualized
//! host capabilities.

mod emit;
mod fn_emit;
mod runtime;

pub use emit::{EmitError, emit_wasm};
pub use runtime::{RunConfig, RunResult, RuntimeError, precompile_aot, run_wasm};
