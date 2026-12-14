//! Stage 2B self-hosting E2E tests for `compiler/smt_vcgen.trn` (`smt_vcgen.wasm`):
//! 1. Verifies `compiler/smt_vcgen.trn` against `specs/compiler/smt_vcgen.trnspec.md` and AOT compiles it.
//! 2. Runs `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `smt_vcgen.wasm` -> Z3 on real examples &
//!    self-hosted compiler passes, asserting exact obligation count parity with Stage-0 Rust.
//! 3. Verifies `smt_vcgen.wasm` catches buggy contracts, division by zero, and out-of-bounds loads
//!    with concrete Z3 counterexample witnesses.

use std::fs;
use std::path::{Path, PathBuf};
use terrane_ir::parse_module;
use terrane_smt::{ObligationStatus, Z3Config, prove_module, prove_smt_bundle};
use terrane_spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane_wasm::{emit_wasm, generate_vcs_with_wasm, precompile_aot};

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(rel)
}

fn load_vcgen_pipeline() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let emit_file = |rel: &str| {
        let src = fs::read_to_string(repo_file(rel)).expect("read compiler src");
        emit_wasm(&parse_module(&src).expect("parse compiler src")).expect("emit stage1")
    };
    (
        emit_file("compiler/sexpr_lexer.trn"),
        emit_file("compiler/sexpr_parser.trn"),
        emit_file("compiler/smt_vcgen.trn"),
    )
}

#[test]
fn self_hosted_smt_vcgen_proves_examples_and_compiler_passes_with_stage0_parity() {
    let vcgen_src = fs::read_to_string(repo_file("compiler/smt_vcgen.trn")).expect("vcgen");
    let spec_src =
        fs::read_to_string(repo_file("specs/compiler/smt_vcgen.trnspec.md")).expect("spec");

    let vcgen_mod = parse_module(&vcgen_src).expect("parse vcgen");
    let spec = parse_spec(&spec_src).expect("parse spec");
    let verify = verify_module_against_spec(&spec, &vcgen_mod, &VerifyConfig::default());
    assert!(
        verify.passed,
        "smt_vcgen.trn failed spec verification: {verify:#?}"
    );
    assert!(verify.obligations_proved >= 700);

    let (lexer_wasm, parser_wasm, vcgen_wasm) = load_vcgen_pipeline();
    assert!(precompile_aot(&vcgen_wasm).expect("aot vcgen").len() > 100);

    let z3_cfg = Z3Config::default();
    for rel in [
        "examples/hello_world.trn",
        "examples/geometry.trn",
        "examples/ring_math.trn",
        "examples/arena_sum.trn",
        "examples/caesar_cipher.trn",
        "examples/order_fsm.trn",
        "std/alloc/result.trn",
        "compiler/sexpr_lexer.trn",
        "compiler/sexpr_parser.trn",
    ] {
        let src = fs::read_to_string(repo_file(rel)).expect("read sample");
        let rust_report =
            prove_module(&parse_module(&src).expect("parse"), &z3_cfg).expect("rust prove");
        let vcs = generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, &src)
            .expect("self-hosted vcgen");
        let self_report = prove_smt_bundle(rel, &vcs.smt_bundle, &z3_cfg).expect("self prove");
        assert!(
            self_report.all_proved,
            "self-hosted vcgen failed on {rel}: {self_report:#?}"
        );
        assert_eq!(
            self_report.total, rust_report.total,
            "obligation count mismatch on {rel}"
        );
        assert_eq!(
            self_report.proved, rust_report.proved,
            "proved count mismatch on {rel}"
        );
    }
}

#[test]
fn self_hosted_smt_vcgen_catches_buggy_postcondition_div0_and_oob_with_witnesses() {
    let (lexer_wasm, parser_wasm, vcgen_wasm) = load_vcgen_pipeline();
    let z3_cfg = Z3Config::default();

    // 1. Buggy postcondition -> counterexample with x < 0
    let buggy_abs = "(module buggy
      (fn bad_abs
        (params (val x i64))
        (eff)
        (ens (ge result 0))
        (ret i64)
        (body (ret x))))";
    let vcs =
        generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, buggy_abs).expect("vcgen");
    let rep = prove_smt_bundle("buggy", &vcs.smt_bundle, &z3_cfg).expect("z3");
    assert!(!rep.all_proved);
    assert_eq!(rep.obligations[0].kind, "postcondition");
    assert_eq!(rep.obligations[0].status, ObligationStatus::Counterexample);
    let ce = rep.obligations[0].counterexample.as_ref().expect("witness");
    let x_val: i64 = ce["x"].parse().expect("int witness");
    assert!(x_val < 0, "expected x < 0, got {x_val}");

    // 2. Unchecked division by zero -> div_non_zero counterexample with b == 0
    let div0 = "(module div0
      (fn unsafe_div
        (params (val a i64) (val b i64))
        (eff)
        (ret i64)
        (body (ret (div a b)))))";
    let vcs2 = generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, div0).expect("vcgen");
    let rep2 = prove_smt_bundle("div0", &vcs2.smt_bundle, &z3_cfg).expect("z3");
    assert!(!rep2.all_proved);
    assert_eq!(rep2.obligations[0].kind, "div_non_zero");
    assert_eq!(rep2.obligations[0].status, ObligationStatus::Counterexample);
    let ce2 = rep2.obligations[0]
        .counterexample
        .as_ref()
        .expect("witness");
    assert_eq!(ce2.get("b").map(String::as_str), Some("0"));

    // 3. Out-of-bounds buffer load -> buf_bounds counterexample
    let oob = "(module oob
      (fn bad_read
        (params (ref arr buf) (val idx i64))
        (eff)
        (ret i64)
        (body (ret (load arr idx)))))";
    let vcs3 = generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, oob).expect("vcgen");
    let rep3 = prove_smt_bundle("oob", &vcs3.smt_bundle, &z3_cfg).expect("z3");
    assert!(!rep3.all_proved);
    assert_eq!(rep3.obligations[0].kind, "buf_bounds");
    assert_eq!(rep3.obligations[0].status, ObligationStatus::Counterexample);

    // 4. Out-of-bounds copy_bytes -> copy_bytes_bounds counterexample
    let bad_copy = "(module oob_copy
      (fn bad_copy
        (params (ref a bytes))
        (eff alloc)
        (ret bytes)
        (body
          (let out (alloc_bytes (len a)))
          (copy_bytes out 1 a 0 (len a))
          (ret out))))";
    let vcs4 =
        generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, bad_copy).expect("vcgen");
    let rep4 = prove_smt_bundle("oob_copy", &vcs4.smt_bundle, &z3_cfg).expect("z3");
    assert!(!rep4.all_proved);
    assert!(
        rep4.obligations
            .iter()
            .any(|o| o.kind == "copy_bytes_bounds" && o.status == ObligationStatus::Counterexample)
    );

    // 5. Violated enum variant postcondition -> postcondition counterexample
    let bad_enum = "(module bad_enum
      (enum Opt (variant Some i64) (variant None))
      (fn always_none
        (params (val x i64))
        (eff alloc)
        (ens (is result None))
        (ret Opt)
        (body
          (if (gt x 0)
            (then (ret (make Opt Some x)))
            (else (ret (make Opt None)))))))";
    let vcs5 =
        generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, bad_enum).expect("vcgen");
    let rep5 = prove_smt_bundle("bad_enum", &vcs5.smt_bundle, &z3_cfg).expect("z3");
    assert!(!rep5.all_proved);
    assert!(
        rep5.obligations
            .iter()
            .any(|o| o.kind == "postcondition" && o.status == ObligationStatus::Counterexample)
    );
}

#[test]
fn self_hosted_smt_vcgen_proves_consts_and_hex_literals() {
    let (lexer_wasm, parser_wasm, vcgen_wasm) = load_vcgen_pipeline();
    let z3_cfg = Z3Config::default();

    // Module-level `const` + `0x` hex literals in contracts and bodies
    let const_smt = "(module const_smt
      (const MIN_VAL i64 -0x10)
      (const MAX_VAL i64 0xFF)
      (const GUARD bool true)
      (fn clamp_byte
        (params (val x i64))
        (eff)
        (req (ge x MIN_VAL))
        (ens (and (ge result MIN_VAL) (le result MAX_VAL)))
        (ret i64)
        (body
          (if (and GUARD (gt x MAX_VAL))
            (then (ret MAX_VAL))
            (else (ret x))))))";
    let vcs6 =
        generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, const_smt).expect("vcgen");
    let rep6 = prove_smt_bundle("const_smt", &vcs6.smt_bundle, &z3_cfg).expect("z3");
    assert!(rep6.all_proved, "expected const_smt to prove: {rep6:#?}");
    assert_eq!(rep6.proved, 2);
}
