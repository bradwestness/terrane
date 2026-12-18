//! Self-hosted S-expression parser verification test: proves `compiler/sexpr_parser.trn` with Z3 (52/52),
//! verifies against `specs/compiler/sexpr_parser.trn.v.md`, compiles to `.wasm` + Cranelift AOT,
//! chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm`, and verifies exact AST round-trips,
//! error spans, and bootstrap seed parity across the repository corpus—including parsing itself!

use std::fs;
use std::path::PathBuf;
use terrane::ir::{SExprError, format_module};
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, check_module_self_hosted, emit_wasm,
    generate_vcs_for_module, parse_module, parse_sexpr_summary_with_wasm, precompile_aot,
};

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn self_hosted_parser_proves_and_parses_every_trn_including_itself() {
    let lexer_src =
        fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_lexer.trn")).expect("read lexer");
    let parser_src = fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_parser.trn"))
        .expect("read parser");
    let spec_src =
        fs::read_to_string(repo_file("plates/compiler/sexpr_parser.trn.v.md")).expect("read spec");

    let parser_module = parse_module(&parser_src).expect("parse parser");
    assert!(check_module_self_hosted(&parser_module).expect("check").ok);

    let vcs = generate_vcs_for_module(&parser_module).expect("vcgen");
    let proof =
        prove_smt_bundle(&parser_module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "Z3 proof failed: {proof:?}");
    assert_eq!(proof.proved, 60);

    let spec = parse_spec(&spec_src).expect("parse spec");
    let verify = verify_module_against_spec(&spec, &parser_module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let lexer_wasm = emit_wasm(&parse_module(&lexer_src).expect("parse lexer")).expect("emit lex");
    let parser_wasm = emit_wasm(&parser_module).expect("emit parser");
    let aot = precompile_aot(&parser_wasm).expect("precompile parser aot");
    assert!(aot.len() > 64);

    // Full two-stage Wasm pipeline on corpus: matches embedded bootstrap seed + canonical round-trip!
    for rel in [
        "plates/examples/.trn/ring_math.trn",
        "plates/examples/.trn/arena_sum.trn",
        "plates/examples/.trn/effect_logger.trn",
        "plates/examples/.trn/byte_scan.trn",
        "plates/examples/.trn/caesar_cipher.trn",
        "plates/examples/.trn/hello_world.trn",
        "plates/compiler/.trn/sexpr_lexer.trn",
        "plates/compiler/.trn/sexpr_parser.trn",
    ] {
        let src = fs::read_to_string(repo_file(rel)).expect("read sample");
        let (fresh, fresh_words) = parse_sexpr_summary_with_wasm(&lexer_wasm, &parser_wasm, &src)
            .expect("wasm host run")
            .expect("self-hosted parse ok");
        let (seed, seed_words) =
            parse_sexpr_summary_with_wasm(BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, &src)
                .expect("seed host run")
                .expect("seed parse ok");

        assert_eq!(fresh_words, seed_words, "seed AST words mismatch on {rel}");
        assert_eq!(fresh.top_level_forms, seed.top_level_forms);
        let module = parse_module(&src).expect("parse module");
        let formatted = format_module(&module);
        let reparsed = parse_module(&formatted).expect("reparse formatted");
        assert_eq!(format_module(&reparsed), formatted, "roundtrip on {rel}");
    }

    // Verify exact error diagnostics on malformed inputs.
    let error_cases = [
        (")", SExprError::UnexpectedClose { line: 1, col: 1 }),
        (
            "(module a ))",
            SExprError::UnexpectedClose { line: 1, col: 12 },
        ),
        (
            "(module a (fn f",
            SExprError::UnclosedList { line: 1, col: 11 },
        ),
        (
            "(a (b (c) (d",
            SExprError::UnclosedList { line: 1, col: 11 },
        ),
        ("(a\n  (b c)", SExprError::UnclosedList { line: 1, col: 1 }),
    ];
    for (bad, expected) in error_cases {
        let wasm_err = parse_sexpr_summary_with_wasm(&lexer_wasm, &parser_wasm, bad)
            .expect("wasm run")
            .expect_err("self-hosted parser must fail");
        assert_eq!(wasm_err, expected, "error mismatch on '{bad}'");
    }

    // Empty, comments-only, and multiple top-level forms.
    let (empty, _) = parse_sexpr_summary_with_wasm(&lexer_wasm, &parser_wasm, "")
        .expect("run")
        .expect("ok");
    assert_eq!(empty.top_level_forms, 0);
    let (comment_only, _) =
        parse_sexpr_summary_with_wasm(&lexer_wasm, &parser_wasm, "  ; only comment\n")
            .expect("run")
            .expect("ok");
    assert_eq!(comment_only.top_level_forms, 0);
    let (multi, multi_words) =
        parse_sexpr_summary_with_wasm(&lexer_wasm, &parser_wasm, "a () (b c)")
            .expect("run")
            .expect("ok");
    assert_eq!(multi.top_level_forms, 3);
    assert_eq!(multi.node_count, 5);
    assert_eq!(multi_words[0], 0);
}
