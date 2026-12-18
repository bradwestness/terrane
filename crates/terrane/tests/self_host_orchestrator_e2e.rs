//! Stage 3C end-to-end tests for the 8-pass self-hosted verify/compile orchestrator
//! (`compiler/orchestrator.trn` -> `orchestrator.wasm`), proving Path A zero-Rust self-hosting:
//! 1. Stage 2 self-compiled `.wasm` binaries (all 8 passes) verify real examples and
//!    verify `compiler/orchestrator.trn` itself under `plates/compiler/_plate.trn.v.md`.
//! 2. All 6 verification gates catch violations (policy widening, capability escape,
//!    missing export, arity mismatch, `result`-param anti-cheat, unproved Z3 bug, Wasm budget).

use std::fs;
use std::path::{Path, PathBuf};
use terrane::smt::Z3Config;
use terrane::wasm::{
    OutputKind, RunConfig, SelfHostPipeline, WasmArg, emit_wasm, parse_module, run_wasm_args,
    verify_with_self_hosted_pipeline,
};

fn emit_stage2_with_wasm(lexer: &[u8], parser: &[u8], emitter: &[u8], src: &str) -> Vec<u8> {
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        ..RunConfig::default()
    };
    let toks = run_wasm_args(
        lexer,
        "tokenize",
        &[WasmArg::Bytes(src.as_bytes())],
        OutputKind::I64Buf,
        &cfg,
    )
    .expect("tokenize")
    .output_i64s
    .expect("tokens");
    let ast = run_wasm_args(
        parser,
        "parse_tokens",
        &[WasmArg::I64Buf(&toks)],
        OutputKind::I64Buf,
        &cfg,
    )
    .expect("parse_tokens")
    .output_i64s
    .expect("ast");
    let wasm = run_wasm_args(
        emitter,
        "emit_module",
        &[WasmArg::Bytes(src.as_bytes()), WasmArg::I64Buf(&ast)],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("emit_module")
    .output_bytes
    .expect("wasm bytes");
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .expect("valid stage2 wasm");
    wasm
}

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("repo")
        .join(rel)
}

fn build_stage2_pipeline() -> SelfHostPipeline {
    let emit_s1 = |rel: &str| {
        let src = fs::read_to_string(repo_file(rel)).expect("read s1 pass");
        emit_wasm(&parse_module(&src).expect("parse s1")).expect("emit s1")
    };
    let s1_lex = emit_s1("plates/compiler/.trn/sexpr_lexer.trn");
    let s1_par = emit_s1("plates/compiler/.trn/sexpr_parser.trn");
    let s1_emit = emit_s1("plates/compiler/.trn/wasm_emit.trn");

    let emit_s2 = |rel: &str| {
        let src = terrane::spec::read_module_source(&repo_file(rel)).expect("read s2 pass");
        emit_stage2_with_wasm(&s1_lex, &s1_par, &s1_emit, &src)
    };

    SelfHostPipeline {
        lexer_wasm: emit_s2("plates/compiler/.trn/sexpr_lexer.trn"),
        parser_wasm: emit_s2("plates/compiler/.trn/sexpr_parser.trn"),
        checker_wasm: emit_s2("plates/compiler/.trn/ir_checker.trn"),
        vcgen_wasm: emit_s2("plates/compiler/.trn/smt_vcgen"),
        emitter_wasm: emit_s2("plates/compiler/.trn/wasm_emit.trn"),
        spec_parser_wasm: emit_s2("plates/compiler/.trn/spec_parser.trn"),
        plate_linker_wasm: emit_s2("plates/compiler/.trn/plate_linker.trn"),
        orchestrator_wasm: emit_s2("plates/compiler/.trn/orchestrator.trn"),
    }
}

#[test]
fn self_hosted_stage2_pipeline_verifies_examples_and_itself_zero_rust() {
    let pipeline = build_stage2_pipeline();
    let z3 = Z3Config::default();
    let compiler_policy =
        fs::read_to_string(repo_file("plates/compiler/_plate.trn.v.md")).expect("compiler policy");

    let cases: [(&str, &str, bool); 9] = [
        (
            "plates/examples/ring_math.trn.v.md",
            "plates/examples/.trn/ring_math.trn",
            false,
        ),
        (
            "plates/examples/arena_sum.trn.v.md",
            "plates/examples/.trn/arena_sum.trn",
            false,
        ),
        (
            "plates/examples/caesar_cipher.trn.v.md",
            "plates/examples/.trn/caesar_cipher.trn",
            false,
        ),
        (
            "plates/examples/hello_world.trn.v.md",
            "plates/examples/.trn/hello_world.trn",
            false,
        ),
        (
            "plates/examples/geometry.trn.v.md",
            "plates/examples/.trn/geometry.trn",
            false,
        ),
        (
            "plates/examples/order_fsm.trn.v.md",
            "plates/examples/.trn/order_fsm.trn",
            false,
        ),
        (
            "plates/examples/async_hedged_fetch.trn.v.md",
            "plates/examples/.trn/async_hedged_fetch.trn",
            false,
        ),
        (
            "plates/compiler/sexpr_lexer.trn.v.md",
            "plates/compiler/.trn/sexpr_lexer.trn",
            true,
        ),
        (
            "plates/compiler/orchestrator.trn.v.md",
            "plates/compiler/.trn/orchestrator.trn",
            true,
        ),
    ];

    for (spec_rel, mod_rel, with_policy) in cases {
        let spec_src = fs::read_to_string(repo_file(spec_rel)).expect("read spec");
        let mod_src = fs::read_to_string(repo_file(mod_rel)).expect("read module");
        let policies: Vec<&str> = if with_policy {
            vec![compiler_policy.as_str()]
        } else {
            Vec::new()
        };

        let out = verify_with_self_hosted_pipeline(&pipeline, &policies, &spec_src, &mod_src, &z3)
            .unwrap_or_else(|e| panic!("self-hosted pipeline error on {mod_rel}: {e}"));

        assert!(
            out.passed,
            "expected {mod_rel} to pass 8-pass self-hosted verify, got: {out:#?}"
        );
        assert_eq!(out.fail_mask, 0);
        assert_eq!(out.disallowed_caps, 0);
        assert_eq!(out.policy_violations, 0);
        assert_eq!(out.obligations_proved, out.obligations_total);
        assert!(out.obligations_total > 0);
        assert!(out.wasm_bytes.len() >= 8);
        assert!(out.matched_exports >= 1);

        let parsed_json: serde_json::Value =
            serde_json::from_str(&out.verdict_json).expect("valid JSON from orchestrator.wasm");
        assert_eq!(parsed_json["passed"], serde_json::json!(true));
        assert_eq!(parsed_json["fail_mask"], serde_json::json!(0));
    }
}

#[test]
fn self_hosted_orchestrator_catches_all_six_gate_failures() {
    let pipeline = build_stage2_pipeline();
    let z3 = Z3Config::default();

    // 1. Capability denial (uses `io` under `Only: pure`) -> GATE_CAPS (4)
    let cap_spec =
        "# pure_only\n## Permissions\n- Only: pure\n## Behavior\n### `f(x: int) -> int`\n";
    let cap_mod = "(module pure_only (fn f (params (val x i64)) (eff io) (ret i64) (body (do (host io.write_i64 x)) (ret x))))";
    let r_cap =
        verify_with_self_hosted_pipeline(&pipeline, &[], cap_spec, cap_mod, &z3).expect("run cap");
    assert!(!r_cap.passed);
    assert_eq!(r_cap.fail_mask & 4, 4);
    assert_eq!(r_cap.disallowed_caps, 2);

    // 2. Missing export + arity mismatch + `result` anti-cheat -> GATE_EXPORTS (8)
    let exp_spec = "# exp_chk\n## Behavior\n### `present(a: int, b: int) -> int`\n### `missing(x: int) -> int`\n";
    let exp_mod = "(module exp_chk (fn present (params (val result i64)) (eff) (ret i64) (body (ret result))))";
    let r_exp =
        verify_with_self_hosted_pipeline(&pipeline, &[], exp_spec, exp_mod, &z3).expect("run exp");
    assert!(!r_exp.passed);
    assert_eq!(r_exp.fail_mask & 8, 8);
    assert_eq!(r_exp.missing_exports, 1);
    assert_eq!(r_exp.arity_mismatches, 1);
    assert_eq!(r_exp.result_param_cheats, 1);

    // 3. Unproved Z3 contract + Wasm budget overrun -> GATE_PROOF (16) | GATE_WASM_BUDGET (32)
    let bug_spec =
        "# bug_demo\n## Limits\n- Wasm size: <= 10 B\n## Behavior\n### `bad(x: int) -> int`\n";
    let bug_mod = "(module bug_demo (fn bad (params (val x i64)) (eff) (ens (ge result 0)) (ret i64) (body (ret x))))";
    let r_bug =
        verify_with_self_hosted_pipeline(&pipeline, &[], bug_spec, bug_mod, &z3).expect("run bug");
    assert!(!r_bug.passed);
    assert_eq!(r_bug.fail_mask & 16, 16);
    assert_eq!(r_bug.fail_mask & 32, 32);
    assert!(r_bug.obligations_proved < r_bug.obligations_total);

    // 4. Ancestor `_plate.trn.v.md` widening violation -> GATE_SPEC_POLICY (1)
    let root_pol = "# root\n## Permissions\n- Only: pure\n## Limits\n- Wasm size: <= 1 KB\n";
    let wide_spec =
        "# child\n## Permissions\n- Only: alloc\n## Behavior\n### `id(x: int) -> int`\n";
    let ok_mod = "(module child (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    let r_pol = verify_with_self_hosted_pipeline(&pipeline, &[root_pol], wide_spec, ok_mod, &z3)
        .expect("run pol");
    assert!(!r_pol.passed);
    assert_eq!(r_pol.fail_mask & 1, 1);
    assert!(r_pol.policy_violations >= 1);
}
