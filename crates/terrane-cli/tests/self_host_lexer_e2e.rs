//! Stage 1A self-hosting parity test: proves `compiler/sexpr_lexer.trn` with Z3,
//! verifies it against `specs/compiler/sexpr_lexer.trn.md`, compiles it to `.wasm` and Cranelift AOT,
//! and verifies 100% token-for-token parity with Stage-0 Rust on every `.trn` file in the repo
//! (including lexing its own source code!).

use std::fs;
use std::path::PathBuf;
use terrane_ir::parse_module;
use terrane_ir::sexpr::{RawToken, tokenize_stage0};
use terrane_smt::{Z3Config, prove_smt_bundle};
use terrane_spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane_wasm::{
    LexTokenKind, check_module_self_hosted, emit_wasm, generate_vcs_for_module, lex_with_wasm,
    precompile_aot,
};

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn self_hosted_lexer_proves_and_matches_stage0_on_every_trn_including_itself() {
    let lexer_src = fs::read_to_string(repo_file("compiler/sexpr_lexer.trn")).expect("read lexer");
    let spec_src =
        fs::read_to_string(repo_file("specs/compiler/sexpr_lexer.trn.md")).expect("read spec");

    let lexer_module = parse_module(&lexer_src).expect("parse lexer");
    assert!(check_module_self_hosted(&lexer_module).expect("check").ok);

    let vcs = generate_vcs_for_module(&lexer_module).expect("vcgen");
    let proof =
        prove_smt_bundle(&lexer_module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "Z3 proof failed: {proof:?}");
    assert_eq!(proof.proved, 32);

    let spec = parse_spec(&spec_src).expect("parse spec");
    let verify = verify_module_against_spec(&spec, &lexer_module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let lexer_wasm = emit_wasm(&lexer_module).expect("emit lexer wasm");
    let aot = precompile_aot(&lexer_wasm).expect("precompile lexer aot");
    assert!(aot.len() > 64);

    // Run our Terrane-compiled Wasm lexer on EVERY .trn file in the repo, including itself!
    for rel in [
        "examples/ring_math.trn",
        "examples/arena_sum.trn",
        "examples/effect_logger.trn",
        "examples/byte_scan.trn",
        "examples/caesar_cipher.trn",
        "examples/hello_world.trn",
        "compiler/sexpr_lexer.trn",
    ] {
        let src = fs::read_to_string(repo_file(rel)).expect("read sample");
        let rust_tokens = tokenize_stage0(&src);
        let wasm_out = lex_with_wasm(&lexer_wasm, &src).expect("run self-hosted lexer");

        assert_eq!(
            wasm_out.tokens.len(),
            rust_tokens.len(),
            "token count mismatch on {rel}"
        );

        for (idx, (wt, rt)) in wasm_out.tokens.iter().zip(rust_tokens.iter()).enumerate() {
            match rt {
                RawToken::LParen(span) => {
                    assert_eq!(wt.kind, LexTokenKind::LParen, "{rel} token #{idx}");
                    assert_eq!(wt.text, "(", "{rel} token #{idx}");
                    assert_eq!(wt.span, *span, "{rel} token #{idx} span");
                }
                RawToken::RParen(span) => {
                    assert_eq!(wt.kind, LexTokenKind::RParen, "{rel} token #{idx}");
                    assert_eq!(wt.text, ")", "{rel} token #{idx}");
                    assert_eq!(wt.span, *span, "{rel} token #{idx} span");
                }
                RawToken::Atom(text, span) => {
                    assert_eq!(wt.kind, LexTokenKind::Atom, "{rel} token #{idx}");
                    assert_eq!(&wt.text, text, "{rel} token #{idx} text");
                    assert_eq!(wt.span, *span, "{rel} token #{idx} span");
                }
            }
        }
    }
}
