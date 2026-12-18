//! Stage 2A self-hosting & fixed-point bootstrap tests:
//! 1. Proves `compiler/wasm_emit.trn` (720/720 Z3 obligations) and verifies `specs/compiler/wasm_emit.trn.v.md`.
//! 2. Uses Stage 1 `wasm_emit.wasm` to compile examples and verifies exact runtime parity with Stage-0 Rust.
//! 3. Fixed-point bootstrap: Stage 1 compiles Stage 2, Stage 2 compiles Stage 3, and asserts `stage2 == stage3` bit-for-bit.

use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    VerifyConfig, apply_policy_ceiling, parse_spec, resolve_linked_trn_source,
    verify_module_against_spec,
};
use terrane::wasm::{
    BOOTSTRAP_PASSES, OutputKind, RunConfig, RuntimeError, WasmArg, check_module_with_wasm,
    check_source_self_hosted, emit_wasm, lex_with_wasm, parse_module,
    parse_sexpr_summary_with_wasm, parse_spec_words_with_wasm, precompile_aot, run_wasm,
    run_wasm_args, run_wasm_with_bytes, with_bootstrap_override,
};

struct EmitOut {
    wasm_bytes: Vec<u8>,
}

fn emit_module_with_wasm(
    lexer: &[u8],
    parser: &[u8],
    emitter: &[u8],
    src: &str,
) -> Result<EmitOut, RuntimeError> {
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
    )?
    .output_i64s
    .ok_or_else(|| RuntimeError::Wasmtime("tokenize returned no tokens".to_owned()))?;
    let ast = run_wasm_args(
        parser,
        "parse_tokens",
        &[WasmArg::I64Buf(&toks)],
        OutputKind::I64Buf,
        &cfg,
    )?
    .output_i64s
    .ok_or_else(|| RuntimeError::Wasmtime("parse_tokens returned no ast".to_owned()))?;
    let wasm_bytes = run_wasm_args(
        emitter,
        "emit_module",
        &[WasmArg::Bytes(src.as_bytes()), WasmArg::I64Buf(&ast)],
        OutputKind::Bytes,
        &cfg,
    )?
    .output_bytes
    .ok_or_else(|| RuntimeError::Wasmtime("emit_module returned no bytes".to_owned()))?;
    wasmparser::Validator::new()
        .validate_all(&wasm_bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("invalid emitted wasm: {e}")))?;
    Ok(EmitOut { wasm_bytes })
}

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(rel)
}

fn load_stage1_pipeline() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let emit_file = |rel: &str| {
        let src = fs::read_to_string(repo_file(rel)).expect("read compiler src");
        emit_wasm(&parse_module(&src).expect("parse compiler src")).expect("emit stage1")
    };
    (
        emit_file("plates/compiler/.trn/sexpr_lexer.trn"),
        emit_file("plates/compiler/.trn/sexpr_parser.trn"),
        emit_file("plates/compiler/.trn/ir_checker.trn"),
        emit_file("plates/compiler/.trn/wasm_emit.trn"),
    )
}

#[test]
fn self_hosted_wasm_emitter_compiles_and_executes_examples() {
    let emitter_src =
        fs::read_to_string(repo_file("plates/compiler/.trn/wasm_emit.trn")).expect("emitter");
    let spec_src =
        fs::read_to_string(repo_file("plates/compiler/wasm_emit.trn.v.md")).expect("emitter spec");

    let emitter_mod = parse_module(&emitter_src).expect("parse emitter");
    let plate_spec = parse_spec(
        &fs::read_to_string(repo_file("plates/compiler/_plate.trn.v.md")).expect("read plate"),
    )
    .expect("parse plate");
    let (spec, viols) = apply_policy_ceiling(
        &plate_spec,
        "plates/compiler/_plate.trn.v.md",
        &parse_spec(&spec_src).expect("parse spec"),
    );
    assert!(viols.is_empty(), "policy violations: {viols:?}");
    let verify = verify_module_against_spec(&spec, &emitter_mod, &VerifyConfig::default());
    assert!(
        verify.passed,
        "wasm_emit.trn failed spec verification: {verify:#?}"
    );
    assert!(verify.obligations_proved >= 700);

    let (s1_lexer, s1_parser, s1_checker, s1_emitter) = load_stage1_pipeline();
    assert!(precompile_aot(&s1_emitter).expect("aot emitter").len() > 100);

    let self_chk = check_module_with_wasm(&s1_lexer, &s1_parser, &s1_checker, &emitter_src)
        .expect("self-check wasm_emit");
    assert!(
        self_chk.ok,
        "ir_checker rejected wasm_emit.trn: {:?}",
        self_chk.diagnostics
    );
    assert_eq!(self_chk.fn_count, emitter_mod.functions.len());

    let ring_src =
        fs::read_to_string(repo_file("plates/examples/.trn/ring_math.trn")).expect("ring_math");
    let ring_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &ring_src)
        .expect("self-emit ring_math")
        .wasm_bytes;
    let r = run_wasm(&ring_wasm, "clamp_add", &[7, 8, 10], &RunConfig::default()).expect("run");
    assert_eq!(r.return_value.as_deref(), Some("10"));

    let arena_src =
        fs::read_to_string(repo_file("plates/examples/.trn/arena_sum.trn")).expect("arena_sum");
    let arena_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &arena_src)
        .expect("self-emit arena_sum")
        .wasm_bytes;
    let a = run_wasm(&arena_wasm, "fill_and_sum", &[10], &RunConfig::default()).expect("run");
    assert_eq!(a.return_value.as_deref(), Some("55"));

    let caesar_src =
        fs::read_to_string(repo_file("plates/examples/.trn/caesar_cipher.trn")).expect("caesar");
    let caesar_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &caesar_src)
        .expect("self-emit caesar")
        .wasm_bytes;
    let c = run_wasm_with_bytes(
        &caesar_wasm,
        "shift_ascii",
        b"Hello, Terrane!",
        &[13],
        OutputKind::Bytes,
        &RunConfig::default(),
    )
    .expect("run caesar");
    assert_eq!(
        c.output_bytes.as_deref(),
        Some(b"Uryyb, Greenar!".as_slice())
    );

    let eff_src =
        fs::read_to_string(repo_file("plates/examples/.trn/effect_logger.trn")).expect("eff");
    let eff_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &eff_src)
        .expect("self-emit effect_logger")
        .wasm_bytes;
    let cfg42 = RunConfig {
        seed: 42,
        ..RunConfig::default()
    };
    let e_self = run_wasm(&eff_wasm, "emit_sample", &[3], &cfg42).expect("run eff self");
    let e_rust = run_wasm(
        &emit_wasm(&parse_module(&eff_src).expect("parse")).expect("rust emit"),
        "emit_sample",
        &[3],
        &cfg42,
    )
    .expect("run eff rust");
    assert_eq!(e_self.io_log, e_rust.io_log);

    // Self-compile and run hello_world.trn (UTF-8 string literals + io.write_bytes)
    let hello_src =
        fs::read_to_string(repo_file("plates/examples/.trn/hello_world.trn")).expect("hello");
    let hello_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &hello_src)
        .expect("self-emit hello_world")
        .wasm_bytes;
    let h_self = run_wasm(&hello_wasm, "greet", &[3], &RunConfig::default()).expect("run hello");
    let h_rust = run_wasm(
        &emit_wasm(&parse_module(&hello_src).expect("parse hello")).expect("rust emit hello"),
        "greet",
        &[3],
        &RunConfig::default(),
    )
    .expect("run hello rust");
    assert_eq!(h_self.return_value.as_deref(), Some("3"));
    assert_eq!(
        h_self.stdout,
        "Hello, Terrane!\nHello, Terrane!\nHello, Terrane!\n"
    );
    assert_eq!(h_self.stdout, h_rust.stdout);
}

#[test]
fn self_hosted_wasm_emitter_compiles_structs_copy_bytes_and_memory_grow() {
    let (s1_lexer, s1_parser, _s1_checker, s1_emitter) = load_stage1_pipeline();
    let geom_src =
        fs::read_to_string(repo_file("plates/examples/.trn/geometry.trn")).expect("geometry");
    let geom_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &geom_src)
        .expect("self-emit geometry")
        .wasm_bytes;
    let g_shift = run_wasm(
        &geom_wasm,
        "shift_manhattan",
        &[10, 20, 5, 7],
        &RunConfig::default(),
    )
    .expect("run shift_manhattan");
    assert_eq!(g_shift.return_value.as_deref(), Some("42"));
    let g_rect = run_wasm(
        &geom_wasm,
        "rect_right_edge",
        &[10, 5, 25, 12],
        &RunConfig::default(),
    )
    .expect("run rect_right_edge");
    assert_eq!(g_rect.return_value.as_deref(), Some("35"));
    let g_grow = run_wasm(
        &geom_wasm,
        "grow_arena_probe",
        &[2048],
        &RunConfig::default(),
    )
    .expect("run grow_arena_probe");
    assert_eq!(g_grow.return_value.as_deref(), Some("2097152"));
    assert!(g_grow.arena_bytes_used >= 2_097_152);
}

#[test]
fn self_hosted_wasm_emitter_compiles_enums_and_exhaustive_match() {
    let (s1_lexer, s1_parser, _s1_checker, s1_emitter) = load_stage1_pipeline();

    // 1. Order FSM: unit enums (`OrderState`, `OrderEvent`) + payload enum (`TransitionResult`) + nested `match`
    let fsm_src =
        fs::read_to_string(repo_file("plates/examples/.trn/order_fsm.trn")).expect("order_fsm");
    let fsm_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &fsm_src)
        .expect("self-emit order_fsm")
        .wasm_bytes;
    // Pending(0) + Authorize(0) -> Authorized(1)
    let r1 = run_wasm(
        &fsm_wasm,
        "apply_event_code",
        &[0, 0],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(r1.return_value.as_deref(), Some("1"));
    // Authorized(1) + Capture(1) -> Captured(2)
    let r2 = run_wasm(
        &fsm_wasm,
        "apply_event_code",
        &[1, 1],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(r2.return_value.as_deref(), Some("2"));
    // Captured(2) + Ship(2) -> Shipped(3)
    let r3 = run_wasm(
        &fsm_wasm,
        "apply_event_code",
        &[2, 2],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(r3.return_value.as_deref(), Some("3"));
    // Shipped(3) + Refund(4) -> Rejected(1) -> -1
    let r4 = run_wasm(
        &fsm_wasm,
        "apply_event_code",
        &[3, 4],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(r4.return_value.as_deref(), Some("-1"));
    // Pending(0) + Ship(2) -> Rejected(2) -> -2
    let r5 = run_wasm(
        &fsm_wasm,
        "apply_event_code",
        &[0, 2],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(r5.return_value.as_deref(), Some("-2"));
    // is_terminal(Captured=2) -> false (0), is_terminal(Shipped=3) -> true (1)
    let t0 = run_wasm(&fsm_wasm, "is_terminal", &[2], &RunConfig::default()).expect("run");
    assert_eq!(t0.return_value.as_deref(), Some("0"));
    let t1 = run_wasm(&fsm_wasm, "is_terminal", &[3], &RunConfig::default()).expect("run");
    assert_eq!(t1.return_value.as_deref(), Some("1"));

    // 2. std/alloc/result: `OptionI64`, `ResultI64`, `i64::MIN / -1` overflow guard
    let res_src =
        fs::read_to_string(repo_file("plates/std/alloc/.trn/result.trn")).expect("result");
    let res_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &res_src)
        .expect("self-emit result")
        .wasm_bytes;
    let d1 = run_wasm(
        &res_wasm,
        "checked_div_or_neg_err",
        &[42, 6],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(d1.return_value.as_deref(), Some("7"));
    let d2 = run_wasm(
        &res_wasm,
        "checked_div_or_neg_err",
        &[42, 0],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(d2.return_value.as_deref(), Some("-1"));
    let d3 = run_wasm(
        &res_wasm,
        "checked_div_or_neg_err",
        &[i64::MIN, -1],
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(d3.return_value.as_deref(), Some("-2"));
}

#[test]
fn self_hosted_wasm_emitter_compiles_consts_and_hex_literals() {
    let (s1_lexer, s1_parser, _s1_checker, s1_emitter) = load_stage1_pipeline();

    // Module-level `const` + `0x` hex literals (including negative hex, bool const, param shadowing)
    let const_src = "(module const_hex_demo
      (const MASK_U8 i64 0xFF)
      (const NEG_STEP i64 -0x10)
      (const ENABLED bool true)
      (fn apply_mask
        (params (val x i64))
        (eff)
        (ret i64)
        (body
          (if ENABLED
            (then (ret (add (band x MASK_U8) NEG_STEP)))
            (else (ret 0)))))
      (fn shadow_mask
        (params (val MASK_U8 i64))
        (eff)
        (ret i64)
        (body (ret (add MASK_U8 0x0A)))))";
    let const_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, const_src)
        .expect("self-emit const_hex_demo")
        .wasm_bytes;
    let c1 = run_wasm(&const_wasm, "apply_mask", &[0x1234], &RunConfig::default()).expect("run");
    assert_eq!(c1.return_value.as_deref(), Some("36")); // 0x34 (52) + (-16) = 36
    let c2 = run_wasm(&const_wasm, "shadow_mask", &[100], &RunConfig::default()).expect("run");
    assert_eq!(c2.return_value.as_deref(), Some("110"));
}

#[test]
fn self_hosted_compiler_reaches_bit_exact_stage2_stage3_fixed_point() {
    let passes = [
        ("lexer", "plates/compiler/.trn/sexpr_lexer.trn"),
        ("parser", "plates/compiler/.trn/sexpr_parser.trn"),
        ("checker", "plates/compiler/.trn/ir_checker.trn"),
        ("emitter", "plates/compiler/.trn/wasm_emit.trn"),
        ("vcgen", "plates/compiler/.trn/smt_vcgen.trn"),
        ("spec_parser", "plates/compiler/.trn/spec_parser.trn"),
        ("plate_linker", "plates/compiler/.trn/plate_linker.trn"),
        ("orchestrator", "plates/compiler/.trn/orchestrator.trn"),
        ("doc_emit", "plates/compiler/.trn/doc_emit.trn"),
        ("spec_values", "plates/compiler/.trn/spec_values.trn"),
        ("spec_verify", "plates/compiler/.trn/spec_verify.trn"),
    ];
    let sources: Vec<(&str, String)> = passes
        .iter()
        .map(|&(name, rel)| {
            (
                name,
                resolve_linked_trn_source(&repo_file(rel)).expect(name),
            )
        })
        .collect();
    let (s1_lexer, s1_parser, _s1_checker, s1_emitter) = load_stage1_pipeline();

    // Stage 1 (Wasm) compiles all 10 compiler passes -> Stage 2
    let s2: Vec<Vec<u8>> = sources
        .iter()
        .map(|(name, src)| {
            emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, src)
                .unwrap_or_else(|e| panic!("s2 {name} emit failed: {e}"))
                .wasm_bytes
        })
        .collect();

    // Verify Stage 2 binaries work end-to-end
    assert!(
        lex_with_wasm(&s2[0], &sources[0].1)
            .expect("s2 lex")
            .tokens
            .len()
            > 500
    );
    let (s2_parse, _) = parse_sexpr_summary_with_wasm(&s2[0], &s2[1], &sources[1].1)
        .expect("s2 parse")
        .expect("s2 parse ok");
    assert_eq!(s2_parse.node_count, 747);
    let s2_chk = check_module_with_wasm(&s2[0], &s2[1], &s2[2], &sources[3].1).expect("s2 check");
    assert!(s2_chk.ok);
    assert_eq!(
        s2_chk.fn_count,
        parse_module(&sources[3].1)
            .expect("parse wasm_emit")
            .functions
            .len()
    );
    let own_spec =
        fs::read_to_string(repo_file("plates/compiler/spec_parser.trn.v.md")).expect("own spec");
    let s2_words = parse_spec_words_with_wasm(&s2[5], &own_spec)
        .expect("s2 spec run")
        .expect("s2 spec parse ok");
    assert_eq!(
        &own_spec[usize::try_from(s2_words[2]).unwrap()..usize::try_from(s2_words[3]).unwrap()],
        "compiler/spec_parser"
    );
    assert_eq!(s2_words[9], 6);
    let cap_run = run_wasm(
        &s2[6],
        "check_module_caps",
        &[s2_words[4], 1],
        &RunConfig::default(),
    )
    .expect("s2 cap check");
    assert_eq!(cap_run.return_value.as_deref(), Some("0"));

    // Stage 2 (Wasm, zero Rust compiler!) compiles all 10 compiler passes -> Stage 3
    for ((name, src), s2_bytes) in sources.iter().zip(s2.iter()) {
        let s3_bytes = emit_module_with_wasm(&s2[0], &s2[1], &s2[3], src)
            .unwrap_or_else(|e| panic!("s3 {name} emit failed: {e}"))
            .wasm_bytes;
        assert_eq!(
            s2_bytes, &s3_bytes,
            "FIXED POINT: stage2_{name} == stage3_{name}"
        );
    }
}

#[test]
fn checked_in_bootstrap_seeds_self_compile_to_bit_exact_fixed_point() {
    let passes = [
        ("sexpr_lexer", "plates/compiler/.trn/sexpr_lexer.trn"),
        ("sexpr_parser", "plates/compiler/.trn/sexpr_parser.trn"),
        ("ir_checker", "plates/compiler/.trn/ir_checker.trn"),
        ("smt_vcgen", "plates/compiler/.trn/smt_vcgen.trn"),
        ("wasm_emit", "plates/compiler/.trn/wasm_emit.trn"),
        ("spec_parser", "plates/compiler/.trn/spec_parser.trn"),
        ("plate_linker", "plates/compiler/.trn/plate_linker.trn"),
        ("orchestrator", "plates/compiler/.trn/orchestrator.trn"),
        ("doc_emit", "plates/compiler/.trn/doc_emit.trn"),
        ("spec_values", "plates/compiler/.trn/spec_values.trn"),
        ("spec_verify", "plates/compiler/.trn/spec_verify.trn"),
        ("ir_opt", "plates/compiler/.trn/ir_opt.trn"),
    ];
    let seeds: Vec<Vec<u8>> = passes
        .iter()
        .map(|(name, _)| {
            fs::read(repo_file(&format!(
                "plates/compiler/.trn/bootstrap/{name}.wasm"
            )))
            .unwrap_or_else(|e| panic!("missing bootstrap seed '{name}.wasm': {e}"))
        })
        .collect();

    // Zero Stage-0 Rust: use the checked-in bootstrap seeds to compile all 12 compiler passes
    // and assert bit-exact identity against every checked-in seed.
    for (idx, (name, rel)) in passes.iter().enumerate() {
        let src = resolve_linked_trn_source(&repo_file(rel)).expect(name);
        let chk = check_module_with_wasm(&seeds[0], &seeds[1], &seeds[2], &src)
            .unwrap_or_else(|e| panic!("bootstrap check error on '{name}': {e}"));
        assert!(
            chk.ok,
            "bootstrap checker rejected '{name}': {:?}",
            chk.diagnostics
        );
        let fresh = emit_module_with_wasm(&seeds[0], &seeds[1], &seeds[4], &src)
            .unwrap_or_else(|e| panic!("bootstrap emit failed on '{name}': {e}"))
            .wasm_bytes;
        assert_eq!(
            fresh, seeds[idx],
            "BOOTSTRAP DRIFT on '{name}.wasm': run `terrane bootstrap` to refresh compiler/bootstrap/"
        );
    }
}

#[test]
fn self_hosted_wasm_emitter_compiles_and_executes_structured_async() {
    let (s1_lexer, s1_parser, _s1_checker, s1_emitter) = load_stage1_pipeline();
    let async_src = fs::read_to_string(repo_file("plates/examples/.trn/async_hedged_fetch.trn"))
        .expect("read async");
    let self_wasm = emit_module_with_wasm(&s1_lexer, &s1_parser, &s1_emitter, &async_src)
        .expect("self-emit async_hedged_fetch")
        .wasm_bytes;
    let rust_wasm =
        emit_wasm(&parse_module(&async_src).expect("parse async")).expect("rust emit async");

    let cfg = RunConfig {
        seed: 500,
        ..RunConfig::default()
    };

    // Timeout cancellation: fast fetch wins vs slow fetch times out.
    let s_ok = run_wasm(&self_wasm, "fetch_with_timeout", &[20, 100, 42], &cfg).expect("self ok");
    let r_ok = run_wasm(&rust_wasm, "fetch_with_timeout", &[20, 100, 42], &cfg).expect("rust ok");
    assert_eq!(s_ok.return_value, r_ok.return_value);
    assert_eq!(s_ok.return_value.as_deref(), Some("42"));
    assert_eq!(s_ok.io_log, r_ok.io_log);
    assert_eq!(s_ok.async_cancellations, r_ok.async_cancellations);

    let s_to = run_wasm(&self_wasm, "fetch_with_timeout", &[150, 50, 42], &cfg).expect("self to");
    let r_to = run_wasm(&rust_wasm, "fetch_with_timeout", &[150, 50, 42], &cfg).expect("rust to");
    assert_eq!(s_to.return_value.as_deref(), Some("-1"));
    assert_eq!(s_to.return_value, r_to.return_value);
    assert_eq!(s_to.io_log, r_to.io_log);
    assert_eq!(s_to.async_cancellations, 1);

    // Parallel fan-out: virtual time advances by max(30, 80) + final clock.now tick (10) == 90.
    let s_join =
        run_wasm(&self_wasm, "parallel_fanout", &[30, 80, 10, 32], &cfg).expect("self join");
    let r_join =
        run_wasm(&rust_wasm, "parallel_fanout", &[30, 80, 10, 32], &cfg).expect("rust join");
    assert_eq!(s_join.return_value.as_deref(), Some("42"));
    assert_eq!(s_join.io_log, r_join.io_log);
    assert_eq!(s_join.io_log.last().copied(), Some(90));

    // Nested hedged request across multiple deterministic seeds matches Stage-0 Rust bit-for-bit.
    for seed in 500..510 {
        let scfg = RunConfig {
            seed,
            ..RunConfig::default()
        };
        let s_h =
            run_wasm(&self_wasm, "hedged_request", &[30, 80, 20, 90], &scfg).expect("self hedged");
        let r_h =
            run_wasm(&rust_wasm, "hedged_request", &[30, 80, 20, 90], &scfg).expect("rust hedged");
        assert_eq!(s_h.return_value, r_h.return_value, "seed={seed}");
        assert_eq!(s_h.io_log, r_h.io_log, "seed={seed}");
        assert_eq!(
            s_h.async_cancellations, r_h.async_cancellations,
            "seed={seed}"
        );
    }
}

#[test]
fn runtime_export_req_guards_and_checked_alloc_trap_host_violations() {
    let src = r"
(module guard_demo
  (fn add_bounded
    (params (val a i64) (val b i64))
    (eff)
    (req (ge a 0))
    (req (lt a 10))
    (ret i64)
    (body (ret (add a b))))

  (fn make_buf_len
    (params (val n i64))
    (eff alloc)
    (ret i64)
    (body
      (let b (alloc n))
      (ret (len b))))

  (fn make_bytes_len
    (params (val n i64))
    (eff alloc)
    (ret i64)
    (body
      (let b (alloc_bytes n))
      (ret (len b))))
)
";
    let module = parse_module(src).expect("parse guard_demo");
    let wasm = emit_wasm(&module).expect("emit guard_demo");
    let cfg = RunConfig::default();

    // Valid calls pass runtime `(req ...)` guards and checked `alloc`/`alloc_bytes`.
    assert_eq!(
        run_wasm(&wasm, "add_bounded", &[3, 4], &cfg)
            .expect("valid add_bounded")
            .return_value
            .as_deref(),
        Some("7")
    );
    assert_eq!(
        run_wasm(&wasm, "make_buf_len", &[4], &cfg)
            .expect("valid make_buf_len")
            .return_value
            .as_deref(),
        Some("4")
    );
    assert_eq!(
        run_wasm(&wasm, "make_bytes_len", &[16], &cfg)
            .expect("valid make_bytes_len")
            .return_value
            .as_deref(),
        Some("16")
    );

    // Violating any `(req ...)` directly at the Wasm export boundary must trap.
    assert!(run_wasm(&wasm, "add_bounded", &[-1, 4], &cfg).is_err());
    assert!(run_wasm(&wasm, "add_bounded", &[10, 4], &cfg).is_err());

    // Negative or 32-bit-wrapping allocation counts must trap before `i32.wrap_i64`.
    assert!(run_wasm(&wasm, "make_buf_len", &[-1], &cfg).is_err());
    assert!(run_wasm(&wasm, "make_buf_len", &[0x2000_0000], &cfg).is_err());
    assert!(run_wasm(&wasm, "make_bytes_len", &[-1], &cfg).is_err());
    assert!(run_wasm(&wasm, "make_bytes_len", &[0x1000_0000], &cfg).is_err());

    // Direct raw Wasm call to bootstrap `spec_values.wasm::sample_range` (bypassing Rust host checks)
    // must trap on `lo > hi` and `count > 100_000` via its emitted `(req ...)` export wrapper.
    let spec_values_wasm = terrane::wasm::BOOTSTRAP_SPEC_VALUES_WASM;
    assert!(run_wasm(spec_values_wasm, "sample_range", &[10, 5, 3, 1], &cfg).is_err());
    assert!(run_wasm(spec_values_wasm, "sample_range", &[0, 10, 100_001, 1], &cfg).is_err());
    assert!(
        run_wasm(
            spec_values_wasm,
            "sample_range",
            &[0, 10, 0x2000_0000, 1],
            &cfg
        )
        .is_err()
    );
}

#[test]
fn resolve_linked_trn_source_links_std_compiler_pass_and_override_restores_seeds() {
    // 1. `doc_emit.trn` links `std/core/cursor` automatically via sibling `doc_emit.trn.v.md`.
    let linked_doc = resolve_linked_trn_source(&repo_file("plates/compiler/.trn/doc_emit.trn"))
        .expect("link doc_emit");
    assert!(
        linked_doc.contains("(fn std/core/cursor::read_u32_le"),
        "expected tree-shaken std/core/cursor::read_u32_le in linked doc_emit"
    );
    assert!(
        linked_doc.contains("(fn std/core/cursor::trim_start"),
        "expected tree-shaken std/core/cursor::trim_start in linked doc_emit"
    );
    assert!(
        !linked_doc.contains("(fn std/core/cursor::read_u16_le"),
        "unused std/core/cursor::read_u16_le must be tree-shaken out"
    );

    // Unlinked pass returns its raw source verbatim.
    let raw_lex =
        fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_lexer.trn")).expect("read lexer");
    let resolved_lex =
        resolve_linked_trn_source(&repo_file("plates/compiler/.trn/sexpr_lexer.trn"))
            .expect("resolve lexer");
    assert_eq!(resolved_lex, raw_lex);

    // 2. `with_bootstrap_override` routes self-hosted calls through the override and restores on exit.
    let trivial = "(module ok (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    let mut bad_seeds: Vec<Vec<u8>> = BOOTSTRAP_PASSES.iter().map(|(_, b)| b.to_vec()).collect();
    bad_seeds[2] = vec![0x00, 0x61, 0x73, 0x6d]; // truncated invalid checker seed
    let err_inside = with_bootstrap_override(&bad_seeds, || check_source_self_hosted(trivial));
    assert!(
        err_inside.is_err(),
        "override with invalid checker seed must fail inside scope"
    );
    let ok_after = check_source_self_hosted(trivial).expect("default seeds restored after scope");
    assert!(ok_after.ok);
}

#[test]
fn ir_checker_rejects_unknown_ops_bare_host_ops_and_unknown_host_intrinsics() {
    use terrane::wasm::SelfHostDiagCode;

    let cases = [
        (
            "mod instead of rem",
            "(module bad_mod (fn f (params (val x i64)) (eff) (ret i64) (body (ret (mod x 4)))))",
        ),
        (
            "bare fs.exists without host",
            "(module bad_bare (fn f (params) (eff alloc fs) (ret bool) (body (ret (fs.exists \"/a\")))))",
        ),
        (
            "unknown host intrinsic",
            "(module bad_host (fn f (params) (eff io) (ret i64) (body (ret (host bogus.op 1)))))",
        ),
    ];
    for (label, src) in cases {
        let out = check_source_self_hosted(src).expect("run checker");
        assert!(
            !out.ok,
            "{label}: expected ir_checker to reject with EInvalidOp, but ok=true"
        );
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == SelfHostDiagCode::EInvalidOp),
            "{label}: expected EInvalidOp diagnostic, got {:?}",
            out.diagnostics
        );
    }

    let valid = "(module good_ops
      (fn f (params (val x i64)) (eff alloc fs) (ret i64)
        (body
          (if (host fs.exists \"/a\") (then (ret (rem x 4))))
          (ret 0))))";
    let ok_out = check_source_self_hosted(valid).expect("run checker on valid ops");
    assert!(ok_out.ok, "valid rem + host fs.exists failed: {ok_out:?}");
}

#[test]
fn wasm_emit_fails_closed_on_section_buffer_overflow() {
    use std::fmt::Write;

    // 20 string literals x 30 KB = 600 KB > wasm_emit's 512 KB data_sec cap.
    let chunk = "a".repeat(30_000);
    let mut src = String::from("(module big_data\n");
    for i in 0..20 {
        let _ = writeln!(
            src,
            "  (fn s{i} (params) (eff alloc) (ret bytes) (body (ret \"{chunk}\")))"
        );
    }
    src.push(')');
    let res = emit_module_with_wasm(
        BOOTSTRAP_PASSES[0].1,
        BOOTSTRAP_PASSES[1].1,
        BOOTSTRAP_PASSES[4].1,
        &src,
    );
    assert!(
        res.is_err(),
        "wasm_emit must fail closed when data_sec overflows instead of emitting truncated Wasm"
    );
}
