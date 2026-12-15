//! Stage 1B self-hosting parity test: proves `compiler/sexpr_parser.trn` with Z3 (52/52),
//! verifies against `specs/compiler/sexpr_parser.trn.md`, compiles to `.wasm` + Cranelift AOT,
//! chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm`, and verifies 100% AST-for-AST equality
//! (including exact spans and error diagnostics) with Stage-0 Rust across every `.trn` file
//! in the repository—including parsing `sexpr_parser.trn` itself!

use std::fs;
use std::path::PathBuf;
use terrane_ir::parse_module;
use terrane_ir::sexpr::{SExprError, parse_sexprs};
use terrane_smt::{Z3Config, prove_smt_bundle};
use terrane_spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane_wasm::{
    check_module_self_hosted, emit_wasm, generate_vcs_for_module, parse_sexprs_with_wasm,
    precompile_aot,
};

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn self_hosted_parser_proves_and_matches_stage0_ast_on_every_trn_including_itself() {
    let lexer_src = fs::read_to_string(repo_file("compiler/sexpr_lexer.trn")).expect("read lexer");
    let parser_src =
        fs::read_to_string(repo_file("compiler/sexpr_parser.trn")).expect("read parser");
    let spec_src =
        fs::read_to_string(repo_file("specs/compiler/sexpr_parser.trn.md")).expect("read spec");

    let parser_module = parse_module(&parser_src).expect("parse parser");
    assert!(check_module_self_hosted(&parser_module).expect("check").ok);

    let vcs = generate_vcs_for_module(&parser_module).expect("vcgen");
    let proof =
        prove_smt_bundle(&parser_module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "Z3 proof failed: {proof:?}");
    assert_eq!(proof.proved, 52);

    let spec = parse_spec(&spec_src).expect("parse spec");
    let verify = verify_module_against_spec(&spec, &parser_module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let lexer_wasm = emit_wasm(&parse_module(&lexer_src).expect("parse lexer")).expect("emit lex");
    let parser_wasm = emit_wasm(&parser_module).expect("emit parser");
    let aot = precompile_aot(&parser_wasm).expect("precompile parser aot");
    assert!(aot.len() > 64);

    // Full two-stage Wasm pipeline on EVERY .trn file in the repo, including both compiler passes!
    for rel in [
        "examples/ring_math.trn",
        "examples/arena_sum.trn",
        "examples/effect_logger.trn",
        "examples/byte_scan.trn",
        "examples/caesar_cipher.trn",
        "examples/hello_world.trn",
        "compiler/sexpr_lexer.trn",
        "compiler/sexpr_parser.trn",
    ] {
        let src = fs::read_to_string(repo_file(rel)).expect("read sample");
        let rust_ast = parse_sexprs(&src).expect("stage0 parse");
        let wasm_ast = parse_sexprs_with_wasm(&lexer_wasm, &parser_wasm, &src)
            .expect("wasm host run")
            .expect("self-hosted parse ok");

        assert_eq!(
            wasm_ast.exprs, rust_ast,
            "AST mismatch between Stage-0 Rust and Stage-1B Wasm on {rel}"
        );
    }

    // Verify exact error parity on malformed inputs and edge cases.
    for bad in [")", "(module a ))", "(module a (fn f", "(a (b (c) (d"] {
        let rust_err = parse_sexprs(bad).expect_err("stage0 must fail");
        let wasm_err = parse_sexprs_with_wasm(&lexer_wasm, &parser_wasm, bad)
            .expect("wasm run")
            .expect_err("self-hosted parser must fail");
        assert_eq!(wasm_err, rust_err, "error parity mismatch on '{bad}'");
    }

    // Empty, comments-only, and multiple top-level forms.
    for edge in ["", "  ; only comment\n", "a () (b c)"] {
        let rust_ast = parse_sexprs(edge).expect("stage0 edge");
        let wasm_ast = parse_sexprs_with_wasm(&lexer_wasm, &parser_wasm, edge)
            .expect("wasm run")
            .expect("self-hosted edge");
        assert_eq!(wasm_ast.exprs, rust_ast, "edge mismatch on '{edge}'");
    }

    // Explicitly check line/col on an unclosed nested form.
    let nested_err = parse_sexprs_with_wasm(&lexer_wasm, &parser_wasm, "(a\n  (b c)")
        .expect("wasm run")
        .expect_err("must fail");
    assert_eq!(nested_err, SExprError::UnclosedList { line: 1, col: 1 });
}
