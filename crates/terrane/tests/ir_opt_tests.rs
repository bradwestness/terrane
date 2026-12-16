//! Differential equivalence and optimization-effectiveness tests for Terrane's self-hosted
//! `compiler/ir_opt` pass and `compiler/wasm_emit` codegen optimizations.
//!
//! Every test compiles the same Terrane module both WITHOUT `ir_opt` (`emit_module_with_wasm`)
//! and WITH `ir_opt` (`emit_module_optimized_with_wasm`), asserting bit-for-bit identical runtime
//! results while mechanically proving zero-arena SRA and strictly lower fuel consumption.

use std::fmt::Write as _;
use std::path::Path;
use terrane::wasm::{
    BOOTSTRAP_EMITTER_WASM, BOOTSTRAP_IR_OPT_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM,
    OutputKind, RunConfig, emit_module_optimized_with_wasm, emit_module_with_wasm, run_wasm,
    run_wasm_with_bytes, run_wasm_with_i64s,
};

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
}

fn compile_pair(rel_path: &str) -> (Vec<u8>, Vec<u8>) {
    let src = std::fs::read_to_string(repo_root().join(rel_path))
        .unwrap_or_else(|e| panic!("failed to read {rel_path}: {e}"));
    let unopt = emit_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_EMITTER_WASM,
        &src,
    )
    .unwrap_or_else(|e| panic!("unopt emit failed for {rel_path}: {e}"));
    let opt = emit_module_optimized_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_IR_OPT_WASM,
        BOOTSTRAP_EMITTER_WASM,
        &src,
    )
    .unwrap_or_else(|e| panic!("opt emit failed for {rel_path}: {e}"));
    (unopt.wasm_bytes, opt.wasm_bytes)
}

#[test]
fn sra_eliminates_arena_allocation_in_geometry() {
    let (unopt_wasm, opt_wasm) = compile_pair("plates/examples/.trn/geometry.trn");
    let cfg = RunConfig::default();

    for &(x, y, dx, dy) in &[(10, 20, 5, 7), (0, 0, 0, 0), (1000, 2000, 300, 400)] {
        let u = run_wasm(&unopt_wasm, "shift_manhattan", &[x, y, dx, dy], &cfg).unwrap();
        let o = run_wasm(&opt_wasm, "shift_manhattan", &[x, y, dx, dy], &cfg).unwrap();
        assert_eq!(o.return_value, u.return_value);
        assert_eq!(
            o.return_value.as_deref(),
            Some((x + dx + y + dy).to_string().as_str())
        );
        assert!(
            u.arena_bytes_used > 0,
            "unoptimized shift_manhattan should allocate Point in linear memory"
        );
        assert_eq!(
            o.arena_bytes_used, 0,
            "optimized shift_manhattan must scalarize non-escaping Point to 0 arena bytes"
        );
    }

    // Nested struct (`Rect` containing `Point`) must preserve exact semantics.
    let u_rect = run_wasm(&unopt_wasm, "rect_right_edge", &[10, 20, 30, 40], &cfg).unwrap();
    let o_rect = run_wasm(&opt_wasm, "rect_right_edge", &[10, 20, 30, 40], &cfg).unwrap();
    assert_eq!(o_rect.return_value, u_rect.return_value);
    assert_eq!(o_rect.return_value.as_deref(), Some("40"));
}

#[test]
fn differential_blake3_exact_match_and_lower_fuel() {
    let (unopt_wasm, opt_wasm) = compile_pair("plates/std/alloc/.trn/blake3.trn");
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };

    let msg_1k: Vec<u8> = (0..1024usize)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    let msg_4k: Vec<u8> = (0..4096usize)
        .map(|i| u8::try_from((i * 13) % 251).unwrap())
        .collect();
    let inputs: [&[u8]; 4] = [b"", b"hello terrane", &msg_1k, &msg_4k];

    for input in inputs {
        let u = run_wasm_with_bytes(
            &unopt_wasm,
            "blake3_digest",
            input,
            &[],
            OutputKind::Bytes,
            &cfg,
        )
        .unwrap();
        let o = run_wasm_with_bytes(
            &opt_wasm,
            "blake3_digest",
            input,
            &[],
            OutputKind::Bytes,
            &cfg,
        )
        .unwrap();
        assert_eq!(
            o.output_bytes,
            u.output_bytes,
            "optimized blake3_digest must match unoptimized digest bit-for-bit (len={})",
            input.len()
        );
        if input.len() >= 1024 {
            assert!(
                o.fuel_consumed < u.fuel_consumed,
                "optimized blake3_digest should consume strictly less fuel (opt={} vs unopt={})",
                o.fuel_consumed,
                u.fuel_consumed
            );
        }
    }
}

#[test]
fn differential_json_parser_exact_match_and_lower_fuel() {
    let (unopt_wasm, opt_wasm) = compile_pair("plates/std/json/.trn/parser.trn");
    let cfg = RunConfig {
        fuel_limit: 20_000_000,
        ..RunConfig::default()
    };

    let mut big_json = String::from("{\"items\":[");
    for i in 0..200 {
        if i > 0 {
            big_json.push(',');
        }
        let _ = write!(
            big_json,
            "{{\"id\":{i},\"name\":\"item-{i}\",\"ok\":true,\"score\":{}}}",
            i * 7
        );
    }
    big_json.push_str("]}");

    let cases: &[&[u8]] = &[
        b"{}",
        b"{\"a\":1,\"b\":[true,false,null,\"hi\\n\"]}",
        b"{\"broken\":",
        b"[1,2,3,]",
        big_json.as_bytes(),
    ];

    for payload in cases {
        let u = run_wasm_with_bytes(
            &unopt_wasm,
            "validate",
            payload,
            &[],
            OutputKind::Scalar,
            &cfg,
        )
        .unwrap();
        let o = run_wasm_with_bytes(
            &opt_wasm,
            "validate",
            payload,
            &[],
            OutputKind::Scalar,
            &cfg,
        )
        .unwrap();
        assert_eq!(o.return_i64, u.return_i64);
        if payload.len() > 1000 {
            assert!(
                o.fuel_consumed < u.fuel_consumed,
                "optimized json::validate should consume strictly less fuel (opt={} vs unopt={})",
                o.fuel_consumed,
                u.fuel_consumed
            );
        }
    }
}

#[test]
fn differential_ring_math_and_order_fsm_preserve_semantics_and_req_guards() {
    let (u_ring, o_ring) = compile_pair("plates/examples/.trn/ring_math.trn");
    let cfg = RunConfig::default();

    for &(a, b, max) in &[(3, 4, 10), (7, 8, 10), (0, 0, 1)] {
        let u = run_wasm(&u_ring, "clamp_add", &[a, b, max], &cfg).unwrap();
        let o = run_wasm(&o_ring, "clamp_add", &[a, b, max], &cfg).unwrap();
        assert_eq!(o.return_value, u.return_value);
    }
    // Precondition `(req (gt den 0))` must still trap in optimized Wasm on den == 0.
    assert!(
        run_wasm(&o_ring, "safe_div", &[10, 0], &cfg).is_err(),
        "optimized safe_div must preserve runtime (req (gt den 0)) entry guard"
    );

    let (u_fsm, o_fsm) = compile_pair("plates/examples/.trn/order_fsm.trn");
    for state in 0..=5 {
        let u = run_wasm(&u_fsm, "is_terminal", &[state], &cfg).unwrap();
        let o = run_wasm(&o_fsm, "is_terminal", &[state], &cfg).unwrap();
        assert_eq!(o.return_value, u.return_value);
    }
}

#[test]
fn differential_compiler_self_opt_lexer_and_parser() {
    let (u_lex, o_lex) = compile_pair("plates/compiler/.trn/sexpr_lexer.trn");
    let (u_parse, o_parse) = compile_pair("plates/compiler/.trn/sexpr_parser.trn");
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };

    let sample = std::fs::read_to_string(repo_root().join("plates/examples/.trn/geometry.trn"))
        .expect("read geometry.trn");

    let u_toks = run_wasm_with_bytes(
        &u_lex,
        "tokenize",
        sample.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &cfg,
    )
    .unwrap();
    let o_toks = run_wasm_with_bytes(
        &o_lex,
        "tokenize",
        sample.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &cfg,
    )
    .unwrap();
    assert_eq!(o_toks.output_i64s, u_toks.output_i64s);

    let toks = u_toks.output_i64s.expect("token words");
    let u_ast = run_wasm_with_i64s(
        &u_parse,
        "parse_tokens",
        &toks,
        &[],
        OutputKind::I64Buf,
        &cfg,
    )
    .unwrap();
    let o_ast = run_wasm_with_i64s(
        &o_parse,
        "parse_tokens",
        &toks,
        &[],
        OutputKind::I64Buf,
        &cfg,
    )
    .unwrap();
    assert_eq!(o_ast.output_i64s, u_ast.output_i64s);
}
