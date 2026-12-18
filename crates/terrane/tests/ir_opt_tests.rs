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
    OutputKind, RunConfig, TypedVal, WasmArg, check_source_self_hosted, parse_module, run_wasm,
    run_wasm_args, run_wasm_typed, run_wasm_with_bytes,
};

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
}

fn run_pass_bytes(pass_wasm: &[u8], fn_name: &str, src: &str) -> Vec<u8> {
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        ..RunConfig::default()
    };
    let toks = run_wasm_args(
        BOOTSTRAP_LEXER_WASM,
        "tokenize",
        &[WasmArg::Bytes(src.as_bytes())],
        OutputKind::I64Buf,
        &cfg,
    )
    .expect("tokenize")
    .output_i64s
    .expect("tokens");
    let ast = run_wasm_args(
        BOOTSTRAP_PARSER_WASM,
        "parse_tokens",
        &[WasmArg::I64Buf(&toks)],
        OutputKind::I64Buf,
        &cfg,
    )
    .expect("parse_tokens")
    .output_i64s
    .expect("ast");
    run_wasm_args(
        pass_wasm,
        fn_name,
        &[WasmArg::Bytes(src.as_bytes()), WasmArg::I64Buf(&ast)],
        OutputKind::Bytes,
        &cfg,
    )
    .expect(fn_name)
    .output_bytes
    .expect("output bytes")
}

fn emit_unopt(src: &str) -> Vec<u8> {
    let wasm = run_pass_bytes(BOOTSTRAP_EMITTER_WASM, "emit_module", src);
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .expect("valid unopt wasm");
    wasm
}

fn emit_opt(src: &str) -> Vec<u8> {
    let opt_bytes = run_pass_bytes(BOOTSTRAP_IR_OPT_WASM, "optimize_ir", src);
    let opt_src = String::from_utf8(opt_bytes).expect("utf8 optimized IR");
    emit_unopt(&opt_src)
}

fn compile_pair(rel_path: &str) -> (Vec<u8>, Vec<u8>) {
    let src = std::fs::read_to_string(repo_root().join(rel_path))
        .unwrap_or_else(|e| panic!("failed to read {rel_path}: {e}"));
    (emit_unopt(&src), emit_opt(&src))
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
    let u_ast = run_wasm_args(
        &u_parse,
        "parse_tokens",
        &[WasmArg::I64Buf(&toks)],
        OutputKind::I64Buf,
        &cfg,
    )
    .unwrap();
    let o_ast = run_wasm_args(
        &o_parse,
        "parse_tokens",
        &[WasmArg::I64Buf(&toks)],
        OutputKind::I64Buf,
        &cfg,
    )
    .unwrap();
    assert_eq!(o_ast.output_i64s, u_ast.output_i64s);
}

const PURE_GEOM_SRC: &str = "
(module pure_geom
  (struct Point2D
    (field x i64)
    (field y i64))

  (struct Bounds
    (field lo i64)
    (field hi i64)
    (field valid bool))

  (fn translate
    (params (val p Point2D) (val dx i64) (val dy i64))
    (eff)
    (req (ge (get p x) 0))
    (ret Point2D)
    (body
      (let_mut q p)
      (set_field q x (add (get q x) dx))
      (set_field q y (add (get q y) dy))
      (ret q)))

  (fn make_bounds
    (params (val a i64) (val b i64))
    (eff)
    (ret Bounds)
    (body
      (if (le a b)
        (then (ret (new Bounds a b true)))
        (else (ret (new Bounds b a false))))))

  (fn translated_sum
    (params (val p Point2D) (val dx i64) (val dy i64))
    (eff)
    (req (ge (get p x) 0))
    (ret i64)
    (body
      (do (call translate p 0 0))
      (let moved (call translate p dx dy))
      (let b (call make_bounds (get moved x) (get moved y)))
      (let hi_inline (get (call make_bounds (get moved x) (get moved y)) hi))
      (if (get b valid)
        (then (ret (add (get b lo) hi_inline)))
        (else (ret (sub hi_inline (get b lo))))))))";

fn assert_pure_geom_behavior(wasm: &[u8], ir: &terrane::ir::Module) {
    for payload in wasmparser::Parser::new(0).parse_all(wasm) {
        assert!(
            !matches!(
                payload.expect("valid wasm"),
                wasmparser::Payload::MemorySection(_)
            ),
            "pure value-struct module must not emit a Memory section"
        );
    }

    let cfg = RunConfig::default();
    let pt = TypedVal::Struct {
        name: Some("Point2D".to_owned()),
        fields: vec![
            ("x".to_owned(), TypedVal::I64(10)),
            ("y".to_owned(), TypedVal::I64(20)),
        ],
    };

    let tr = run_wasm_typed(
        wasm,
        ir,
        "translate",
        &[pt.clone(), TypedVal::I64(5), TypedVal::I64(-3)],
        &cfg,
    )
    .expect("run translate");
    assert_eq!(tr.arena_bytes_used, 0);
    assert_eq!(
        tr.return_val,
        TypedVal::Struct {
            name: Some("Point2D".to_owned()),
            fields: vec![
                ("x".to_owned(), TypedVal::I64(15)),
                ("y".to_owned(), TypedVal::I64(17)),
            ],
        }
    );

    let b_ok = run_wasm_typed(
        wasm,
        ir,
        "make_bounds",
        &[TypedVal::I64(3), TypedVal::I64(9)],
        &cfg,
    )
    .expect("run make_bounds valid");
    assert_eq!(b_ok.arena_bytes_used, 0);
    assert_eq!(
        b_ok.return_val,
        TypedVal::Struct {
            name: Some("Bounds".to_owned()),
            fields: vec![
                ("lo".to_owned(), TypedVal::I64(3)),
                ("hi".to_owned(), TypedVal::I64(9)),
                ("valid".to_owned(), TypedVal::Bool(true)),
            ],
        }
    );

    let sum = run_wasm_typed(
        wasm,
        ir,
        "translated_sum",
        &[pt, TypedVal::I64(5), TypedVal::I64(-3)],
        &cfg,
    )
    .expect("run translated_sum");
    assert_eq!(sum.arena_bytes_used, 0);
    assert_eq!(sum.return_val, TypedVal::I64(32));

    let bad_pt = TypedVal::Struct {
        name: Some("Point2D".to_owned()),
        fields: vec![
            ("x".to_owned(), TypedVal::I64(-1)),
            ("y".to_owned(), TypedVal::I64(5)),
        ],
    };
    assert!(
        run_wasm_typed(
            wasm,
            ir,
            "translate",
            &[bad_pt, TypedVal::I64(1), TypedVal::I64(1)],
            &cfg,
        )
        .is_err(),
        "runtime (req (ge (get p x) 0)) guard must trap on negative x"
    );
}

#[test]
fn pure_multi_value_structs_run_with_zero_linear_memory_and_req_guards() {
    let chk = check_source_self_hosted(PURE_GEOM_SRC).expect("check pure_geom");
    assert!(
        chk.ok,
        "pure_geom must typecheck with (eff) pure: {:?}",
        chk.diagnostics
    );
    assert!(
        chk.effects.is_empty(),
        "pure_geom must require zero effects: {:?}",
        chk.effects
    );

    let unopt = emit_unopt(PURE_GEOM_SRC);
    let opt = emit_opt(PURE_GEOM_SRC);

    let ir = parse_module(PURE_GEOM_SRC).expect("parse pure_geom IR");
    assert_pure_geom_behavior(&unopt, &ir);
    assert_pure_geom_behavior(&opt, &ir);
}
