//! Self-hosted WebAssembly compiler bridge (`compiler/bootstrap/*.wasm`), `wasmparser`
//! validation, Cranelift AOT precompilation, and deterministic `wasmtime` execution with
//! instruction fuel profiling and virtualized host capabilities.

mod async_rt;
pub mod bootstrap;
mod bridge;
mod bridge_mem;
pub mod chan_rt;
pub mod component_abi;
mod component_adapter;
mod component_builder;
mod component_caps;
pub mod component_compose;
pub mod component_emit;
mod component_host;
mod component_lift;
mod component_lift_ret;
pub mod component_rt;
mod component_wasm_ops;
pub mod db_rt;
mod engine;
pub mod fs_rt;
mod guest_mem;
mod host_config;
pub mod http_rt;
pub mod net_rt;
pub mod openapi;
mod runtime;
mod sandbox;
pub mod seed_override;
mod seeds;
pub mod self_host;
pub mod self_host_check;
pub mod self_host_contracts;
pub mod self_host_driver;
pub mod self_host_emit;
pub mod self_host_link;
pub mod self_host_orch;
pub mod self_host_parse;
pub mod self_host_prop;
pub mod self_host_smt;
pub mod self_host_spec;
mod self_host_spec_decode;
pub mod self_host_values;
pub mod self_host_verify;
mod smt_rt;
pub mod spec_lint;
pub(crate) mod tlv;
mod typed_bridge;
mod typed_val;
mod wasm_exec_rt;

pub use bootstrap::{
    BOOTSTRAP_CHECKER_WASM, BOOTSTRAP_CLI_WASM, BOOTSTRAP_DOC_EMIT_WASM, BOOTSTRAP_EMITTER_WASM,
    BOOTSTRAP_IR_OPT_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_ORCHESTRATOR_WASM,
    BOOTSTRAP_PARSER_WASM, BOOTSTRAP_PASSES, BOOTSTRAP_PLATE_LINKER_WASM,
    BOOTSTRAP_SPEC_PARSER_WASM, BOOTSTRAP_SPEC_VALUES_WASM, BOOTSTRAP_SPEC_VERIFY_WASM,
    BOOTSTRAP_VCGEN_WASM, EmitError, ParseModuleError, apply_policy_ceiling_self_hosted,
    bootstrap_pipeline, check_module_caps_self_hosted, check_module_self_hosted,
    check_source_self_hosted, collect_module_callees_self_hosted, detect_plate_cycle_self_hosted,
    emit_doc_css_self_hosted, emit_wasm, emit_wasm_with_exports, emit_wit_self_hosted,
    export_wit_self_hosted, generate_vcs_for_module, generate_vcs_for_module_mode,
    generate_vcs_for_source, generate_vcs_for_source_mode, lower_inline_expr_self_hosted,
    optimize_ir_self_hosted, parse_function, parse_markdown_spec_raw_self_hosted,
    parse_markdown_spec_self_hosted, parse_module, parse_sexprs, render_doc_index_self_hosted,
    render_doc_module_from_spec_self_hosted, rewrite_dep_module_self_hosted,
    tree_shake_graph_self_hosted,
};
pub use bridge::{
    BytesRunResult, OutputKind, run_wasm_with_bytes, run_wasm_with_bytes_and_i64s,
    run_wasm_with_bytes_i64s_and_args, run_wasm_with_bytes_slices, run_wasm_with_i64s,
    run_wasm_with_raw_args,
};
pub use component_abi::{is_wasm_component, to_wit_kebab};
pub use component_compose::compose_components;
pub use component_emit::emit_component;
pub use component_rt::{precompile_component_aot, run_component_typed};
pub use db_rt::sanitize_db_key;
pub use fs_rt::sanitize_vfs_path;
pub use host_config::{
    RunConfig, RunResult, RuntimeError, SimHttpRequest, SimHttpResponse, SimNetPeer,
};
pub use http_rt::sanitize_http_url;
pub use net_rt::sanitize_net_addr;
pub use openapi::{emit_openapi_json_self_hosted, export_openapi_self_hosted};
pub use runtime::{precompile_aot, precompile_aot_release, run_wasm};
pub use seed_override::with_bootstrap_override;
pub use self_host::{LexRunOutput, LexToken, LexTokenKind, lex_with_wasm};
pub use self_host_check::{
    SelfHostCheckOutput, SelfHostDiagCode, SelfHostDiagnostic, check_module_with_wasm,
    format_source_snippet,
};
pub use self_host_contracts::synthesize_extremal_corners_self_hosted;
pub use self_host_driver::{
    CompileVerifyOutcome, CompileVerifyOutput, CompileVerifyRequest, run_compile_verify_self_hosted,
};
pub use self_host_emit::{
    SelfHostEmitOutput, emit_module_optimized_with_wasm, emit_module_with_wasm,
    optimize_ir_with_wasm,
};
pub use self_host_link::{
    SelfHostPolicyResult, SelfHostTreeShakeOutput, apply_policy_ceiling_with_wasm,
    check_module_caps_with_wasm, collect_module_callees_with_wasm, detect_plate_cycle_with_wasm,
    rewrite_dep_module_with_wasm, tree_shake_graph_with_wasm,
};
pub use self_host_orch::{
    SelfHostPipeline, SelfHostVerifyOutput, verify_with_self_hosted_pipeline,
    verify_with_self_hosted_pipeline_mode,
};
pub use self_host_parse::{ParseRunOutput, ParseSummary, parse_sexprs_with_wasm};
pub use self_host_prop::{
    SelfHostCaseTarget, SelfHostFsmPlan, SelfHostFsmRetMode, SelfHostPropStep,
    compare_prop_vals_self_hosted, decode_typed_val_tlv, encode_typed_val_tlv,
    eval_prop_step_self_hosted, parse_case_bullet_self_hosted, plan_fsm_verification_self_hosted,
    substitute_sexpr_consts_self_hosted, validate_const_name_self_hosted,
    verify_topology_edges_self_hosted,
};
pub use self_host_smt::{
    SelfHostVcOutput, SmtMode, generate_vcs_with_wasm, generate_vcs_with_wasm_mode,
};
pub use self_host_spec::{
    SelfHostEntrypoint, SelfHostMermaidTransition, SelfHostSequenceScenario, SelfHostSequenceStep,
    SelfHostSpecDep, SelfHostSpecError, SelfHostSpecExport, SelfHostSpecOutput, SelfHostSpecParam,
    SelfHostSpecRecord, SelfHostTopologyEdge, parse_markdown_spec_with_wasm,
};
pub use self_host_values::{
    SelfHostContractDirective, SelfHostSimulateBullet, SelfHostSmBullet, SelfHostTableCol,
    eval_oracle_sexpr_self_hosted, parse_contract_bullet_self_hosted, parse_int_val_self_hosted,
    parse_simulate_bullet_self_hosted, parse_simulate_heading_self_hosted,
    parse_sm_bullet_self_hosted, parse_table_header_self_hosted, parse_value_tlv_self_hosted,
    sample_range_self_hosted, split_table_row_self_hosted, split_top_level_self_hosted,
    validate_sm_transitions_self_hosted,
};
pub use self_host_verify::{
    FuzzGen, FuzzVar, SelfHostBulletSplit, SelfHostFuzzGen, SelfHostFuzzVar,
    SelfHostPropertyHeader, generate_fuzz_batch_self_hosted, parse_property_heading_self_hosted,
    split_property_bullet_self_hosted,
};
pub use spec_lint::{
    SelfHostLintSummary, lint_markdown_spec_self_hosted, lint_markdown_spec_with_wasm,
};
pub use typed_bridge::run_wasm_typed;
pub use typed_val::{TypedRunResult, TypedVal};
