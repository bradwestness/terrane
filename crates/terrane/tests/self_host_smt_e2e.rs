//! Stage 2B self-hosting E2E tests for `compiler/smt_vcgen.trn` (`smt_vcgen.wasm`):
//! 1. Verifies `compiler/smt_vcgen.trn` against `specs/compiler/smt_vcgen.trn.v.md` and AOT compiles it.
//! 2. Runs `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `smt_vcgen.wasm` -> Z3 on real examples &
//!    self-hosted compiler passes, asserting exact obligation count parity with Stage-0 Rust.
//! 3. Verifies `smt_vcgen.wasm` catches buggy contracts, division by zero, and out-of-bounds loads
//!    with concrete Z3 counterexample witnesses.

use std::fs;
use std::path::{Path, PathBuf};
use terrane::smt::{ObligationStatus, Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, apply_policy_ceiling, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    RunConfig, SelfHostDiagCode, SmtMode, bootstrap_pipeline, check_source_self_hosted, emit_wasm,
    generate_vcs_for_source, generate_vcs_for_source_mode, generate_vcs_with_wasm, parse_module,
    precompile_aot, run_wasm, verify_with_self_hosted_pipeline,
};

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
        let src = terrane::spec::read_module_source(&repo_file(rel)).expect("read compiler src");
        emit_wasm(&parse_module(&src).expect("parse compiler src")).expect("emit stage1")
    };
    (
        emit_file("plates/compiler/.trn/sexpr_lexer.trn"),
        emit_file("plates/compiler/.trn/sexpr_parser.trn"),
        emit_file("plates/compiler/.trn/smt_vcgen"),
    )
}

#[test]
fn self_hosted_smt_vcgen_proves_examples_and_compiler_passes_with_stage0_parity() {
    let vcgen_src = terrane::spec::read_module_source(&repo_file("plates/compiler/.trn/smt_vcgen"))
        .expect("vcgen");
    let spec_src =
        fs::read_to_string(repo_file("plates/compiler/smt_vcgen.trn.v.md")).expect("spec");

    let vcgen_mod = parse_module(&vcgen_src).expect("parse vcgen");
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
        "plates/examples/.trn/hello_world.trn",
        "plates/examples/.trn/geometry.trn",
        "plates/examples/.trn/ring_math.trn",
        "plates/examples/.trn/arena_sum.trn",
        "plates/examples/.trn/caesar_cipher.trn",
        "plates/examples/.trn/order_fsm.trn",
        "plates/std/alloc/.trn/result.trn",
        "plates/compiler/.trn/sexpr_lexer.trn",
        "plates/compiler/.trn/sexpr_parser.trn",
    ] {
        let src = fs::read_to_string(repo_file(rel)).expect("read sample");
        let seed_vcs = generate_vcs_for_source(&src).expect("bootstrap seed vcgen");
        let vcs = generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, &src)
            .expect("self-hosted vcgen");
        assert_eq!(
            vcs.smt_bundle, seed_vcs.smt_bundle,
            "fresh smt_vcgen.wasm diverged from bootstrap seed on {rel}"
        );
        let self_report = prove_smt_bundle(rel, &vcs.smt_bundle, &z3_cfg).expect("self prove");
        assert!(
            self_report.all_proved,
            "self-hosted vcgen failed on {rel}: {self_report:#?}"
        );
        assert!(
            self_report.proved > 0,
            "expected > 0 proved obligations on {rel}"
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

#[test]
fn checked_mode_catches_overflow_and_alloc_bounds_and_proves_safe_bounded_math() {
    let z3_cfg = Z3Config::default();

    // 1. Unbounded add/sub/mul/neg/div/alloc all caught in Checked mode
    let unsafe_ops = "(module unsafe_ops
      (fn bad_add (params (val a i64) (val b i64)) (eff) (ret i64) (body (ret (add a b))))
      (fn bad_sub (params (val a i64) (val b i64)) (eff) (ret i64) (body (ret (sub a b))))
      (fn bad_mul (params (val a i64) (val b i64)) (eff) (ret i64) (body (ret (mul a b))))
      (fn bad_neg (params (val x i64)) (eff) (ret i64) (body (ret (neg x))))
      (fn bad_div (params (val a i64) (val b i64)) (eff) (req (ne b 0)) (ret i64) (body (ret (div a b))))
      (fn bad_alloc (params (val n i64)) (eff alloc) (req (ge n 0)) (ret i64) (body (let b (alloc n)) (ret (len b)))))";
    let vcs = generate_vcs_for_source_mode(unsafe_ops, SmtMode::Checked).expect("vcgen checked");
    let rep = prove_smt_bundle("unsafe_ops", &vcs.smt_bundle, &z3_cfg).expect("z3");
    assert!(!rep.all_proved);
    for (func, expected_kind) in [
        ("bad_add", "add_no_overflow"),
        ("bad_sub", "sub_no_overflow"),
        ("bad_mul", "mul_no_overflow"),
        ("bad_neg", "neg_no_overflow"),
        ("bad_div", "div_no_overflow"),
        ("bad_alloc", "alloc_size_bound"),
    ] {
        let ob = rep
            .obligations
            .iter()
            .find(|o| o.function == func && o.kind == expected_kind)
            .unwrap_or_else(|| panic!("missing {func}/{expected_kind} in {rep:#?}"));
        assert_eq!(
            ob.status,
            ObligationStatus::Counterexample,
            "expected counterexample for {func}/{expected_kind}"
        );
    }
    let add_ce = rep
        .obligations
        .iter()
        .find(|o| o.function == "bad_add" && o.kind == "add_no_overflow")
        .and_then(|o| o.counterexample.as_ref())
        .expect("bad_add witness");
    let a: i128 = add_ce["a"].parse().expect("a int");
    let b: i128 = add_ce["b"].parse().expect("b int");
    assert!(
        a + b > i128::from(i64::MAX) || a + b < i128::from(i64::MIN),
        "bad_add witness must actually overflow i64: a={a}, b={b}"
    );

    // 2. Properly bounded integer ops + f64 arithmetic prove cleanly in Checked mode
    let safe_ops = "(module safe_ops
      (fn safe_add
        (params (val a i64) (val b i64))
        (eff)
        (req (and (ge a 0) (le a 1000) (ge b 0) (le b 1000)))
        (ens (eq result (add a b)))
        (ret i64)
        (body (ret (add a b))))
      (fn safe_neg
        (params (val x i64))
        (eff)
        (req (gt x -9223372036854775808))
        (ret i64)
        (body (ret (neg x))))
      (fn safe_div
        (params (val a i64) (val b i64))
        (eff)
        (req (and (ne b 0) (not (and (eq a -9223372036854775808) (eq b -1)))))
        (ret i64)
        (body (ret (div a b))))
      (fn safe_alloc
        (params (val n i64))
        (eff alloc)
        (req (and (ge n 0) (le n 1024)))
        (ens (eq result n))
        (ret i64)
        (body (let b (alloc n)) (ret (len b))))
      (fn safe_f64
        (params (val x f64) (val y f64))
        (eff)
        (req (and (ge x 0.0) (ge y 0.0)))
        (ens (ge result 1.5))
        (ret f64)
        (body (ret (add (add x y) 1.5)))))";
    let vcs_ok = generate_vcs_for_source_mode(safe_ops, SmtMode::Checked).expect("vcgen safe");
    let rep_ok = prove_smt_bundle("safe_ops", &vcs_ok.smt_bundle, &z3_cfg).expect("z3 safe");
    assert!(
        rep_ok.all_proved,
        "expected safe_ops to prove in checked mode: {rep_ok:#?}"
    );
}

#[test]
fn bv64_mode_proves_exact_twos_complement_wrapping_bitwise_and_truncating_div() {
    let z3_cfg = Z3Config::default();

    let bv_ok = "(module bv_ok
      (fn wrap_max_plus_one
        (params (val a i64))
        (eff)
        (req (eq a 9223372036854775807))
        (ens (eq result -9223372036854775808))
        (ret i64)
        (body (ret (add a 1))))
      (fn ring_cancel
        (params (val a i64) (val b i64))
        (eff)
        (ens (eq result a))
        (ret i64)
        (body (ret (sub (add a b) b))))
      (fn bitwise_add_identity
        (params (val a i64) (val b i64))
        (eff)
        (ens (eq result (add a b)))
        (ret i64)
        (body (ret (add (bxor a b) (shl (band a b) 1)))))
      (fn trunc_div_neg
        (params)
        (eff)
        (ens (eq result -3))
        (ret i64)
        (body (ret (div -7 2))))
      (fn trunc_rem_neg
        (params)
        (eff)
        (ens (eq result -1))
        (ret i64)
        (body (ret (rem -7 2))))
      (fn masked_shift64
        (params (val x i64))
        (eff)
        (ens (eq result x))
        (ret i64)
        (body (ret (shl x 64))))
      (fn bool_phi_and_loop
        (params (val a i64) (val b i64))
        (eff)
        (req (and (ge a 0) (le a 10) (ge b 0) (le b 10)))
        (ens (eq result (le a b)))
        (ret bool)
        (body
          (let_mut ok (lt a b))
          (if (eq a b) (then (set ok true)))
          (ret ok))))";
    let vcs = generate_vcs_for_source_mode(bv_ok, SmtMode::Bv64).expect("vcgen bv64");
    let rep = prove_smt_bundle("bv_ok", &vcs.smt_bundle, &z3_cfg).expect("z3 bv64");
    assert!(
        rep.all_proved,
        "expected bv_ok to prove in bv64 mode: {rep:#?}"
    );
}

#[test]
fn bv64_mode_catches_wrapping_overflow_div_min_and_alloc_bounds() {
    let z3_cfg = Z3Config::default();

    // Unchecked wrapping postcondition & INT64_MIN / -1 trap & oversized alloc_bytes caught with signed decimal witnesses
    let bv_bad = "(module bv_bad
      (fn bad_monotonic
        (params (val a i64) (val b i64))
        (eff)
        (req (gt b 0))
        (ens (gt result a))
        (ret i64)
        (body (ret (add a b))))
      (fn bad_div
        (params (val a i64) (val b i64))
        (eff)
        (req (ne b 0))
        (ret i64)
        (body (ret (div a b))))
      (fn bad_alloc_bytes
        (params (val n i64))
        (eff alloc)
        (req (ge n 0))
        (ret i64)
        (body (let b (alloc_bytes n)) (ret (len b)))))";
    let vcs_bad = generate_vcs_for_source_mode(bv_bad, SmtMode::Bv64).expect("vcgen bv64 bad");
    let rep_bad = prove_smt_bundle("bv_bad", &vcs_bad.smt_bundle, &z3_cfg).expect("z3 bv64 bad");
    assert!(!rep_bad.all_proved);

    let mono_ce = rep_bad
        .obligations
        .iter()
        .find(|o| o.function == "bad_monotonic" && o.kind == "postcondition")
        .and_then(|o| o.counterexample.as_ref())
        .expect("bad_monotonic witness");
    let a: i64 = mono_ce["a"].parse().expect("signed decimal a");
    let b: i64 = mono_ce["b"].parse().expect("signed decimal b");
    assert!(b > 0 && a.wrapping_add(b) <= a, "bad witness a={a}, b={b}");

    let div_ce = rep_bad
        .obligations
        .iter()
        .find(|o| o.function == "bad_div" && o.kind == "div_no_overflow")
        .and_then(|o| o.counterexample.as_ref())
        .expect("bad_div witness");
    assert_eq!(
        div_ce.get("a").map(String::as_str),
        Some("-9223372036854775808")
    );
    assert_eq!(div_ce.get("b").map(String::as_str), Some("-1"));

    assert!(rep_bad.obligations.iter().any(|o| {
        o.function == "bad_alloc_bytes"
            && o.kind == "alloc_size_bound"
            && o.status == ObligationStatus::Counterexample
    }));
}

#[test]
fn spec_overflow_directive_and_policy_ceiling_enforcement() {
    let checked_spec = parse_spec(
        "# demo/add\n## Permissions\n- Only: pure\n## Limits\n- Overflow: checked\n## Behavior\n### `add2(a: int, b: int) -> int`\n",
    )
    .expect("parse checked spec");
    assert_eq!(checked_spec.budget.smt_mode, Some(SmtMode::Checked));

    let bad_mod_src = "(module demo/add
      (fn add2 (params (val a i64) (val b i64)) (eff) (ret i64) (body (ret (add a b)))))";
    let bad_mod = parse_module(bad_mod_src).expect("parse mod");
    let rep = verify_module_against_spec(&checked_spec, &bad_mod, &VerifyConfig::default());
    assert!(
        !rep.passed,
        "expected `- Overflow: checked` spec to reject unchecked add2"
    );
    assert!(
        rep.failures
            .iter()
            .any(|f| f.stage == "proof" && f.message.contains("add_no_overflow")),
        "expected add_no_overflow failure, got: {rep:#?}"
    );

    // 8-pass self-hosted pipeline also enforces `- Overflow: checked`
    let pipeline = bootstrap_pipeline();
    let z3_cfg = Z3Config::default();
    let orch = verify_with_self_hosted_pipeline(
        &pipeline,
        &[],
        "# demo/add\n## Permissions\n- Only: pure\n## Limits\n- Overflow: checked\n## Behavior\n### `add2(a: int, b: int) -> int`\n",
        bad_mod_src,
        &z3_cfg,
    )
    .expect("8-pass orch");
    assert!(
        !orch.passed && orch.obligations_proved < orch.obligations_total,
        "expected 8-pass self-hosted pipeline to catch checked overflow: {orch:#?}"
    );

    // Policy ceiling monotonicity: parent `- Overflow: checked` propagates to unset child, rejects weakening to `unbounded` or `bv`
    let policy = parse_spec("# demo\n## Limits\n- Overflow: checked\n").expect("policy");
    let child_unset =
        parse_spec("# demo/a\n## Behavior\n### `f(x: int) -> int`\n").expect("child unset");
    let (eff_unset, viols_unset) =
        apply_policy_ceiling(&policy, "demo/_plate.trn.v.md", &child_unset);
    assert_eq!(viols_unset, []);
    assert_eq!(eff_unset.budget.smt_mode, Some(SmtMode::Checked));

    let child_int = parse_spec(
        "# demo/a\n## Limits\n- Overflow: unbounded\n## Behavior\n### `f(x: int) -> int`\n",
    )
    .expect("child int");
    let (eff_int, viols_int) = apply_policy_ceiling(&policy, "demo/_plate.trn.v.md", &child_int);
    assert_eq!(viols_int.len(), 1);
    assert_eq!(viols_int[0].stage, "policy");
    assert_eq!(eff_int.budget.smt_mode, Some(SmtMode::Checked));

    let child_bv =
        parse_spec("# demo/a\n## Limits\n- Overflow: bv\n## Behavior\n### `f(x: int) -> int`\n")
            .expect("child bv64");
    let (eff_bv, viols_bv) = apply_policy_ceiling(&policy, "demo/_plate.trn.v.md", &child_bv);
    assert_eq!(viols_bv.len(), 1);
    assert_eq!(viols_bv[0].stage, "policy");
    assert_eq!(eff_bv.budget.smt_mode, Some(SmtMode::Checked));
}

#[test]
fn loop_decreases_proves_termination_across_int_checked_bv64_and_runs_in_wasm() {
    let z3_cfg = Z3Config::default();
    let ok_src = "(module term_ok
      (fn sum_to
        (params (val n i64))
        (eff)
        (req (and (ge n 0) (le n 1000)))
        (ens (ge result 0))
        (ret i64)
        (body
          (let_mut i 0)
          (let_mut acc 0)
          (while
            (inv (and (ge i 0) (le i n) (ge acc 0) (le acc (mul i 1000))))
            (decreases (sub n i))
            (lt i n)
            (set acc (add acc i))
            (set i (add i 1)))
          (ret acc)))
      (fn stride_two_with_continue
        (params (val n i64))
        (eff)
        (req (and (ge n 0) (le n 1000)))
        (ens (ge result 0))
        (ret i64)
        (body
          (let_mut i 0)
          (let_mut hits 0)
          (while
            (inv (and (ge i 0) (le i (add n 2)) (ge hits 0) (le hits i)))
            (decreases (sub n i))
            (lt i n)
            (if (eq (rem i 2) 0)
              (then
                (set i (add i 1))
                (continue)))
            (set hits (add hits 1))
            (set i (add i 2)))
          (ret hits))))";

    // Parse -> canonical format round-trip preserves `(decreases ...)`
    let parsed = parse_module(ok_src).expect("parse term_ok");
    let formatted = terrane::ir::format_module(&parsed);
    assert!(formatted.contains("(decreases (sub n i))"));

    // Static check passes
    let chk = check_source_self_hosted(ok_src).expect("check term_ok");
    assert!(chk.ok, "term_ok failed static check: {chk:#?}");

    // Proves termination in Int, Checked, and BV64 modes
    for mode in [SmtMode::Int, SmtMode::Checked, SmtMode::Bv64] {
        let vcs = generate_vcs_for_source_mode(ok_src, mode).expect("vcgen term_ok");
        let rep = prove_smt_bundle("term_ok", &vcs.smt_bundle, &z3_cfg).expect("z3 term_ok");
        assert!(
            rep.all_proved,
            "expected term_ok to prove in {mode} mode: {rep:#?}"
        );
        assert!(
            rep.obligations
                .iter()
                .any(|o| o.kind == "loop_decreases_non_negative")
                && rep
                    .obligations
                    .iter()
                    .any(|o| o.kind == "loop_decreases_strict"),
            "expected termination obligations in {mode} mode"
        );
    }

    // Emits valid Wasm with zero runtime overhead for `(decreases ...)` and runs accurately
    let wasm = emit_wasm(&parsed).expect("emit term_ok");
    let res = run_wasm(&wasm, "sum_to", &[10], &RunConfig::default()).expect("run sum_to");
    assert_eq!(res.return_value.as_deref(), Some("45"));
}

#[test]
fn loop_decreases_catches_stalling_loop_bad_continue_negative_measure_and_checker_errors() {
    let z3_cfg = Z3Config::default();

    // 1. Stalling loop (forgets to increment i) -> fails loop_decreases_strict
    let stall_src = "(module stall
      (fn inf
        (params (val n i64))
        (eff)
        (req (ge n 0))
        (ret i64)
        (body
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n)))
            (decreases (sub n i))
            (lt i n)
            (set i i))
          (ret i))))";
    let rep1 = prove_smt_bundle(
        "stall",
        &generate_vcs_for_source(stall_src).expect("vc").smt_bundle,
        &z3_cfg,
    )
    .expect("z3");
    assert!(!rep1.all_proved);
    assert!(rep1.obligations.iter().any(|o| {
        o.kind == "loop_decreases_strict" && o.status == ObligationStatus::Counterexample
    }));

    // 2. Continue path skips decrement -> fails loop_decreases_strict
    let bad_cont = "(module bad_cont
      (fn skip_dec
        (params (val n i64))
        (eff)
        (req (ge n 0))
        (ret i64)
        (body
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n)))
            (decreases (sub n i))
            (lt i n)
            (if (eq i 0) (then (continue)))
            (set i (add i 1)))
          (ret i))))";
    let rep2 = prove_smt_bundle(
        "bad_cont",
        &generate_vcs_for_source(bad_cont).expect("vc").smt_bundle,
        &z3_cfg,
    )
    .expect("z3");
    assert!(!rep2.all_proved);
    assert!(rep2.obligations.iter().any(|o| {
        o.kind == "loop_decreases_strict" && o.status == ObligationStatus::Counterexample
    }));

    // 3. Negative measure on entering iteration -> fails loop_decreases_non_negative
    let neg_measure = "(module neg_m
      (fn bad_m
        (params (val n i64))
        (eff)
        (req (ge n 1))
        (ret i64)
        (body
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n)))
            (decreases (sub i n))
            (lt i n)
            (set i (add i 1)))
          (ret i))))";
    let rep3 = prove_smt_bundle(
        "neg_m",
        &generate_vcs_for_source(neg_measure).expect("vc").smt_bundle,
        &z3_cfg,
    )
    .expect("z3");
    assert!(!rep3.all_proved);
    assert!(rep3.obligations.iter().any(|o| {
        o.kind == "loop_decreases_non_negative" && o.status == ObligationStatus::Counterexample
    }));

    // 4. Static checker rejects non-integer `(decreases true)` and effectful `(decreases (host ...))`
    let bad_type = "(module bad_t (fn f (params (val n i64)) (eff) (ret i64) (body (while (decreases true) false (ret 0)) (ret n))))";
    let chk_t = check_source_self_hosted(bad_type).expect("chk");
    assert!(!chk_t.ok, "expected non-int decreases to fail checker");

    let bad_eff = "(module bad_e (fn f (params (val n i64)) (eff rng) (ret i64) (body (while (decreases (host rng.next_i64)) false (ret 0)) (ret n))))";
    let chk_e = check_source_self_hosted(bad_eff).expect("chk");
    assert!(!chk_e.ok, "expected effectful decreases to fail checker");
}

#[test]
fn forall_slice_contracts_prove_loop_fill_and_md_specs() {
    let z3_cfg = Z3Config::default();

    // 1. Verified `buf` fill loop with quantified invariant + postcondition + termination measure.
    let fill_src = "(module fill_mod
      (fn fill_val
        (params (val n i64) (val v i64))
        (eff alloc)
        (req (and (ge n 0) (le n 64)))
        (ens (and (eq (len result) n) (forall k 0 (len result) (eq (load result k) v))))
        (ret buf)
        (body
          (let out (alloc n))
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n) (forall k 0 i (eq (load out k) v))))
            (decreases (sub n i))
            (lt i n)
            (store out i v)
            (set i (add i 1)))
          (ret out)))
      (fn fill_byte
        (params (val n i64) (val b i64))
        (eff alloc)
        (req (and (ge n 0) (le n 64) (ge b 0) (le b 255)))
        (ens (and (eq (len result) n) (forall k 0 (len result) (eq (load_u8 result k) b))))
        (ret bytes)
        (body
          (let out (alloc_bytes n))
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n) (forall k 0 i (eq (load_u8 out k) b))))
            (decreases (sub n i))
            (lt i n)
            (store_u8 out i b)
            (set i (add i 1)))
          (ret out))))";

    assert!(
        check_source_self_hosted(fill_src).expect("check").ok,
        "valid forall module should pass ir_checker"
    );

    for mode in [SmtMode::Int, SmtMode::Bv64] {
        let vc = generate_vcs_for_source_mode(fill_src, mode).expect("vcgen");
        let rep = prove_smt_bundle("fill_mod", &vc.smt_bundle, &z3_cfg).expect("z3");
        assert!(
            rep.all_proved,
            "expected forall buf/bytes fill to prove in {mode:?}: {rep:#?}"
        );
    }

    // 2. End-to-end VerifiedMark `.trn.v.md` spec with `forall(i, 0, len(result), load(result, i) == 42)`.
    let md_spec = parse_spec(
        "# fill42\n\n## Permissions\n- Only: alloc\n\n## Limits\n- Fuel: <= 10,000\n\n## Behavior\n### `make_42(n: int) -> buf`\n- Given `0 <= n <= 16`\n- Returns `len(result) == n and forall(i, 0, len(result), load(result, i) == 42)`\n| n | returns |\n| --- | --- |\n| 0 | [] |\n| 3 | [42, 42, 42] |\n",
    )
    .expect("parse md_spec");
    let md_mod = parse_module(
        "(module fill42
          (fn make_42
            (params (val n i64))
            (eff alloc)
            (req (and (ge n 0) (le n 16)))
            (ens (and (eq (len result) n) (forall i 0 (len result) (eq (load result i) 42))))
            (ret buf)
            (body
              (let out (alloc n))
              (let_mut i 0)
              (while
                (inv (and (ge i 0) (le i n) (forall k 0 i (eq (load out k) 42))))
                (decreases (sub n i))
                (lt i n)
                (store out i 42)
                (set i (add i 1)))
              (ret out))))",
    )
    .expect("parse md_mod");
    let vrep = verify_module_against_spec(&md_spec, &md_mod, &VerifyConfig::default());
    assert!(
        vrep.passed,
        "expected .trn.v.md forall spec to verify end-to-end: {vrep:#?}"
    );
}

#[test]
fn forall_slice_contracts_catch_off_by_one_bad_store_and_checker_errors() {
    let z3_cfg = Z3Config::default();

    // 1. Off-by-one loop (`lt i (sub n 1)`) fails postcondition with Z3 counterexample.
    let off_by_one = "(module obo
      (fn bad_fill
        (params (val n i64))
        (eff alloc)
        (req (and (ge n 1) (le n 64)))
        (ens (forall k 0 (len result) (eq (load result k) 0)))
        (ret buf)
        (body
          (let out (alloc n))
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i (sub n 1)) (forall k 0 i (eq (load out k) 0))))
            (decreases (sub (sub n 1) i))
            (lt i (sub n 1))
            (store out i 0)
            (set i (add i 1)))
          (ret out))))";
    let obo_rep = prove_smt_bundle(
        "obo",
        &generate_vcs_for_source(off_by_one).expect("vc").smt_bundle,
        &z3_cfg,
    )
    .expect("z3");
    assert!(
        !obo_rep.all_proved,
        "off-by-one loop must be caught by quantified postcondition"
    );

    // 4. Wrong value stored (`1` instead of `0`) fails invariant preservation.
    let bad_val = "(module bad_v
      (fn wrong_store
        (params (val n i64))
        (eff alloc)
        (req (and (ge n 1) (le n 64)))
        (ens (forall k 0 (len result) (eq (load result k) 0)))
        (ret buf)
        (body
          (let out (alloc n))
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n) (forall k 0 i (eq (load out k) 0))))
            (decreases (sub n i))
            (lt i n)
            (store out i 1)
            (set i (add i 1)))
          (ret out))))";
    let bv_rep = prove_smt_bundle(
        "bad_v",
        &generate_vcs_for_source(bad_val).expect("vc").smt_bundle,
        &z3_cfg,
    )
    .expect("z3");
    assert!(
        !bv_rep.all_proved,
        "storing wrong value must be caught by quantified loop invariant"
    );

    // 5. Static checker rejects `(forall ...)` inside executable body (`E0103`) and ill-typed bounds/body.
    let body_forall = "(module bf (fn f (params (val n i64)) (eff) (ret bool) (body (ret (forall k 0 n (ge k 0))))))";
    let chk_body = check_source_self_hosted(body_forall).expect("chk");
    assert!(
        !chk_body.ok,
        "forall outside contracts must fail ir_checker"
    );
    assert!(
        chk_body
            .diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::EInvalidOp),
        "expected EInvalidOp for runtime forall, got: {chk_body:#?}"
    );

    let bad_body_ty = "(module bbt (fn f (params (val n i64)) (eff) (req (forall k 0 n k)) (ret i64) (body (ret n))))";
    assert!(
        !check_source_self_hosted(bad_body_ty).expect("chk").ok,
        "non-bool forall body must fail ir_checker"
    );

    let bad_bound_ty = "(module bbt2 (fn f (params (val n i64)) (eff) (req (forall k true n (ge k 0))) (ret i64) (body (ret n))))";
    assert!(
        !check_source_self_hosted(bad_bound_ty).expect("chk").ok,
        "non-int forall bound must fail ir_checker"
    );
}

#[test]
fn short_circuit_and_or_implies_prove_bounds_and_div_safety_and_execute_without_trapping() {
    use terrane::wasm::{
        OutputKind, RunConfig, emit_wasm, parse_module, run_wasm, run_wasm_with_bytes,
    };

    let src = "(module sc_test
      (fn is_a_at
        (params (ref s bytes) (val i i64))
        (eff)
        (ret bool)
        (body
          (ret (and (ge i 0) (lt i (len s)) (eq (load_u8 s i) 65)))))

      (fn oob_or_a
        (params (ref s bytes) (val i i64))
        (eff)
        (ret bool)
        (body
          (ret (or (lt i 0) (ge i (len s)) (eq (load_u8 s i) 65)))))

      (fn in_bounds_implies_nonneg_byte
        (params (ref s bytes) (val i i64))
        (eff)
        (ens result)
        (ret bool)
        (body
          (ret (implies (and (ge i 0) (lt i (len s))) (ge (load_u8 s i) 0)))))

      (fn safe_div_eq
        (params (val x i64) (val d i64) (val target i64))
        (eff)
        (ret bool)
        (body
          (ret (and (ne d 0) (eq (div x d) target))))))";

    let chk = check_source_self_hosted(src).expect("check");
    assert!(chk.ok, "short-circuit module must pass checker: {chk:#?}");

    let vcs = generate_vcs_for_source(src).expect("vcgen");
    let proof = prove_smt_bundle("sc_test", &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(
        proof.all_proved && proof.total > 0,
        "short-circuit bounds/div/implies VCs must prove: {proof:#?}"
    );

    let m = parse_module(src).expect("parse");
    let wasm = emit_wasm(&m).expect("emit");
    let cfg = RunConfig::default();

    // Out-of-bounds indices (-1 and len) must NOT trap at runtime thanks to Wasm short-circuiting.
    let r1 = run_wasm_with_bytes(&wasm, "is_a_at", b"ABC", &[-1], OutputKind::Scalar, &cfg)
        .expect("is_a_at(-1)");
    assert_eq!(r1.return_i64, 0);
    let r2 = run_wasm_with_bytes(&wasm, "is_a_at", b"ABC", &[0], OutputKind::Scalar, &cfg)
        .expect("is_a_at(0)");
    assert_eq!(r2.return_i64, 1);
    let r3 = run_wasm_with_bytes(&wasm, "is_a_at", b"ABC", &[99], OutputKind::Scalar, &cfg)
        .expect("is_a_at(99)");
    assert_eq!(r3.return_i64, 0);

    let o1 = run_wasm_with_bytes(&wasm, "oob_or_a", b"ABC", &[-1], OutputKind::Scalar, &cfg)
        .expect("oob_or_a(-1)");
    assert_eq!(o1.return_i64, 1);
    let o2 = run_wasm_with_bytes(&wasm, "oob_or_a", b"ABC", &[1], OutputKind::Scalar, &cfg)
        .expect("oob_or_a(1)");
    assert_eq!(o2.return_i64, 0);
    let o3 = run_wasm_with_bytes(&wasm, "oob_or_a", b"ABC", &[99], OutputKind::Scalar, &cfg)
        .expect("oob_or_a(99)");
    assert_eq!(o3.return_i64, 1);

    let im1 = run_wasm_with_bytes(
        &wasm,
        "in_bounds_implies_nonneg_byte",
        b"ABC",
        &[99],
        OutputKind::Scalar,
        &cfg,
    )
    .expect("implies(99)");
    assert_eq!(im1.return_i64, 1);

    // Division by zero short-circuits cleanly without trapping.
    let d0 = run_wasm(&wasm, "safe_div_eq", &[10, 0, 5], &cfg).expect("safe_div_eq(10, 0, 5)");
    assert_eq!(d0.return_value.as_deref(), Some("0"));
    let d1 = run_wasm(&wasm, "safe_div_eq", &[10, 2, 5], &cfg).expect("safe_div_eq(10, 2, 5)");
    assert_eq!(d1.return_value.as_deref(), Some("1"));
}

#[test]
fn module_with_200_consts_checks_proves_and_runs() {
    use std::fmt::Write;
    use terrane::wasm::{RunConfig, emit_wasm, parse_module, run_wasm};

    let mut src = String::from("(module many_consts\n");
    for i in 0..200 {
        let _ = writeln!(src, "  (const C{i} i64 {i})");
    }
    src.push_str(
        "  (fn sum_edges (params) (eff) (ens (eq result 199)) (ret i64) (body (ret (add C0 C199)))))\n",
    );

    let chk = check_source_self_hosted(&src).expect("check");
    assert!(chk.ok, "200 consts must pass ir_checker: {chk:#?}");

    let vcs = generate_vcs_for_source(&src).expect("vcgen");
    let proof = prove_smt_bundle("many_consts", &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(
        proof.all_proved && proof.total > 0,
        "200 consts must prove: {proof:#?}"
    );

    let m = parse_module(&src).expect("parse");
    let wasm = emit_wasm(&m).expect("emit");
    let res = run_wasm(&wasm, "sum_edges", &[], &RunConfig::default()).expect("run");
    assert_eq!(res.return_value.as_deref(), Some("199"));
}

#[test]
fn flat_elif_chains_check_prove_and_execute_with_loop_control() {
    use terrane::wasm::{RunConfig, emit_wasm, parse_module, run_wasm};

    let src = r"
(module elif_demo
  (fn classify
    (params (val x i64))
    (eff)
    (ens (and (ge result 0) (le result 3)))
    (ret i64)
    (body
      (if (lt x 0)
        (then (ret 0))
        (elif (eq x 0)
          (ret 1))
        (elif (lt x 10)
          (ret 2))
        (else
          (ret 3)))))

  (fn phi_branch
    (params (val x i64))
    (eff)
    (ens (ge result 10))
    (ret i64)
    (body
      (let_mut out 0)
      (if (eq x 1)
        (then (set out 10))
        (elif (eq x 2)
          (set out 20))
        (elif (eq x 3)
          (set out 30))
        (else
          (set out 40)))
      (ret out)))

  (fn scan_loop
    (params (val n i64))
    (eff)
    (req (and (ge n 0) (le n 50)))
    (ens (ge result 0))
    (ret i64)
    (body
      (let_mut i 0)
      (let_mut acc 0)
      (while
        (inv (and (ge i 0) (le i n) (ge acc 0)))
        (decreases (sub n i))
        (lt i n)
        (if (eq i 2)
          (then
            (set i (add i 1))
            (continue))
          (elif (eq i 5)
            (break))
          (elif (eq i 1)
            (set acc (add acc 10)))
          (else
            (set acc (add acc i))))
        (set i (add i 1)))
      (ret acc)))
)
";

    let chk = check_source_self_hosted(src).expect("check elif_demo");
    assert!(chk.ok, "ir_checker rejected valid elif_demo: {chk:#?}");

    let vcs = generate_vcs_for_source(src).expect("vcgen elif_demo");
    let rep = prove_smt_bundle("elif_demo", &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(rep.all_proved, "Z3 failed on elif_demo: {rep:#?}");
    assert!(rep.proved >= 6, "expected >= 6 proved obligations");

    let m = parse_module(src).expect("parse elif_demo");
    let wasm = emit_wasm(&m).expect("emit elif_demo");
    let cfg = RunConfig::default();

    for (x, want) in [(-5, "0"), (0, "1"), (7, "2"), (42, "3")] {
        let r = run_wasm(&wasm, "classify", &[x], &cfg).expect("run classify");
        assert_eq!(r.return_value.as_deref(), Some(want), "classify({x})");
    }
    for (x, want) in [(1, "10"), (2, "20"), (3, "30"), (99, "40")] {
        let r = run_wasm(&wasm, "phi_branch", &[x], &cfg).expect("run phi_branch");
        assert_eq!(r.return_value.as_deref(), Some(want), "phi_branch({x})");
    }
    // i=0 -> acc+=0; i=1 -> acc+=10; i=2 -> continue; i=3 -> acc+=3; i=4 -> acc+=4; i=5 -> break => 17
    let r = run_wasm(&wasm, "scan_loop", &[10], &cfg).expect("run scan_loop");
    assert_eq!(r.return_value.as_deref(), Some("17"));

    // Negative: non-bool `elif` condition rejected by `ir_checker`.
    let bad_cond = "(module bad (fn f (params (val x i64)) (eff) (ret i64) (body (if (eq x 0) (then (ret 0)) (elif x (ret 1)) (else (ret 2))))))";
    let bad_chk = check_source_self_hosted(bad_cond).expect("check bad_cond");
    assert!(!bad_chk.ok, "non-bool elif condition must be rejected");

    // Negative: buggy postcondition in an `elif` arm caught by Z3 with concrete witness x == 2.
    let bad_post = "(module badp (fn f (params (val x i64)) (eff) (ens (ge result 0)) (ret i64) (body (if (eq x 1) (then (ret 1)) (elif (eq x 2) (ret -5)) (else (ret 3))))))";
    let bad_vcs = generate_vcs_for_source(bad_post).expect("vcgen bad_post");
    let bad_rep = prove_smt_bundle("badp", &bad_vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(!bad_rep.all_proved, "buggy elif return must fail Z3");
    let ce = bad_rep
        .obligations
        .iter()
        .find_map(|o| o.counterexample.as_ref())
        .expect("counterexample witness");
    assert_eq!(ce.get("x").map(String::as_str), Some("2"));
}
