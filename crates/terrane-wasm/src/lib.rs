//! Direct WebAssembly binary emission, `wasmparser` validation, Cranelift AOT precompilation,
//! and deterministic `wasmtime` execution with instruction fuel profiling, virtualized
//! host capabilities, and self-hosted component runners.

mod async_emit;
mod async_rt;
mod bridge;
mod emit;
mod enum_emit;
mod fn_emit;
mod mem_emit;
mod ops_emit;
mod runtime;
pub mod self_host;
pub mod self_host_check;
pub mod self_host_emit;
pub mod self_host_link;
pub mod self_host_orch;
pub mod self_host_parse;
pub mod self_host_smt;
pub mod self_host_spec;
mod typed_bridge;
mod typed_val;

pub use bridge::{
    BytesRunResult, OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_and_i64s,
    run_wasm_with_i64s,
};
pub use emit::{EmitError, emit_wasm, emit_wasm_with_exports};
pub use runtime::{RunConfig, RunResult, RuntimeError, precompile_aot, run_wasm};
pub use self_host::{LexRunOutput, LexToken, LexTokenKind, lex_with_wasm};
pub use self_host_check::{
    SelfHostCheckOutput, SelfHostDiagCode, SelfHostDiagnostic, check_module_with_wasm,
};
pub use self_host_emit::{SelfHostEmitOutput, emit_module_with_wasm};
pub use self_host_link::{
    SelfHostPolicyResult, SelfHostTreeShakeOutput, apply_policy_ceiling_with_wasm,
    check_module_caps_with_wasm, detect_plate_cycle_with_wasm, tree_shake_graph_with_wasm,
};
pub use self_host_orch::{
    SelfHostPipeline, SelfHostVerifyOutput, verify_with_self_hosted_pipeline,
};
pub use self_host_parse::{ParseRunOutput, ParseSummary, parse_sexprs_with_wasm};
pub use self_host_smt::{SelfHostVcOutput, generate_vcs_with_wasm};
pub use self_host_spec::{
    SelfHostMermaidTransition, SelfHostSpecDep, SelfHostSpecError, SelfHostSpecExport,
    SelfHostSpecOutput, SelfHostSpecParam, parse_markdown_spec_with_wasm,
};
pub use typed_bridge::run_wasm_typed;
pub use typed_val::{TypedRunResult, TypedVal};
