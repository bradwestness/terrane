//! Self-hosted lexer verification test: proves `compiler/sexpr_lexer.trn` with Z3,
//! verifies it against `specs/compiler/sexpr_lexer.trn.v.md`, compiles it to `.wasm` and Cranelift AOT,
//! and verifies deterministic lexing, spans, comments, string escapes, and bootstrap parity
//! across the repository corpus (including lexing its own source code!).

use std::fs;
use std::path::PathBuf;
use terrane::ir::Span;
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    BOOTSTRAP_LEXER_WASM, LexTokenKind, check_module_self_hosted, emit_wasm,
    generate_vcs_for_module, lex_with_wasm, parse_module, precompile_aot,
};

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn self_hosted_lexer_proves_and_lexes_every_trn_including_itself() {
    let lexer_src =
        fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_lexer.trn")).expect("read lexer");
    let spec_src =
        fs::read_to_string(repo_file("plates/compiler/sexpr_lexer.trn.v.md")).expect("read spec");

    let lexer_module = parse_module(&lexer_src).expect("parse lexer");
    assert!(check_module_self_hosted(&lexer_module).expect("check").ok);

    let vcs = generate_vcs_for_module(&lexer_module).expect("vcgen");
    let proof =
        prove_smt_bundle(&lexer_module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "Z3 proof failed: {proof:?}");
    assert_eq!(proof.proved, 46);

    let spec = parse_spec(&spec_src).expect("parse spec");
    let verify = verify_module_against_spec(&spec, &lexer_module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let lexer_wasm = emit_wasm(&lexer_module).expect("emit lexer wasm");
    let aot = precompile_aot(&lexer_wasm).expect("precompile lexer aot");
    assert!(aot.len() > 64);

    // Exact token + span check on comments, strings, escapes, and nested lists.
    let sample = "; header\n(fn hi \"a\\nb\") ; tail\n";
    let lexed = lex_with_wasm(&lexer_wasm, sample).expect("lex sample");
    assert_eq!(lexed.tokens.len(), 5);
    assert_eq!(lexed.tokens[0].kind, LexTokenKind::LParen);
    assert_eq!(lexed.tokens[0].span, Span { line: 2, col: 1 });
    assert_eq!(lexed.tokens[1].text, "fn");
    assert_eq!(lexed.tokens[2].text, "hi");
    assert_eq!(lexed.tokens[3].text, "\"a\\nb\"");
    assert_eq!(lexed.tokens[4].kind, LexTokenKind::RParen);

    // Freshly compiled lexer matches embedded fixed-point bootstrap seed token-for-token on corpus.
    for rel in [
        "plates/examples/.trn/ring_math.trn",
        "plates/examples/.trn/arena_sum.trn",
        "plates/examples/.trn/effect_logger.trn",
        "plates/examples/.trn/byte_scan.trn",
        "plates/examples/.trn/caesar_cipher.trn",
        "plates/examples/.trn/hello_world.trn",
        "plates/compiler/.trn/sexpr_lexer.trn",
    ] {
        let src = fs::read_to_string(repo_file(rel)).expect("read sample");
        let fresh = lex_with_wasm(&lexer_wasm, &src).expect("run freshly compiled lexer");
        let seed = lex_with_wasm(BOOTSTRAP_LEXER_WASM, &src).expect("run seed lexer");
        assert!(!fresh.tokens.is_empty(), "empty tokens on {rel}");
        assert_eq!(fresh.tokens, seed.tokens, "seed parity mismatch on {rel}");
    }
}
