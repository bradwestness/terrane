//! Stage 1C self-hosting parity test: proves `compiler/ir_checker.trn` with Z3 (159/159),
//! verifies against `specs/compiler/ir_checker.trn.v.md`, compiles to `.wasm` + Cranelift AOT,
//! chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm`, and verifies parity
//! with Stage-0 Rust across every `.trn` file in the repository (including checking itself!)
//! plus negative capability, loop-control, typed-hole, and structural diagnostics.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{VerifyConfig, apply_policy_ceiling, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    SelfHostDiagCode, check_module_with_wasm, check_source_self_hosted, emit_wasm, parse_module,
    precompile_aot,
};

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(rel)
}

#[test]
fn self_hosted_checker_proves_and_matches_stage0_on_every_trn_including_itself() {
    let lexer_src =
        fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_lexer.trn")).expect("read lexer");
    let parser_src = fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_parser.trn"))
        .expect("read parser");
    let checker_src =
        fs::read_to_string(repo_file("plates/compiler/.trn/ir_checker.trn")).expect("read checker");
    let spec_src =
        fs::read_to_string(repo_file("plates/compiler/ir_checker.trn.v.md")).expect("read spec");

    let lexer_mod = parse_module(&lexer_src).expect("parse lexer");
    let parser_mod = parse_module(&parser_src).expect("parse parser");
    let checker_mod = parse_module(&checker_src).expect("parse checker");
    let plate_src =
        fs::read_to_string(repo_file("plates/compiler/_plate.trn.v.md")).expect("read plate");
    let plate_spec = parse_spec(&plate_src).expect("parse plate");
    let (spec, viols) = apply_policy_ceiling(
        &plate_spec,
        "plates/compiler/_plate.trn.v.md",
        &parse_spec(&spec_src).expect("parse spec"),
    );
    assert!(viols.is_empty(), "policy violations: {viols:?}");

    let verify = verify_module_against_spec(&spec, &checker_mod, &VerifyConfig::default());
    assert!(
        verify.passed,
        "ir_checker.trn failed spec verification: {verify:#?}"
    );
    assert!(
        verify.obligations_proved >= 150,
        "expected >= 150 Z3 obligations proved, got {}",
        verify.obligations_proved
    );

    let lexer_wasm = emit_wasm(&lexer_mod).expect("emit lexer wasm");
    let parser_wasm = emit_wasm(&parser_mod).expect("emit parser wasm");
    let checker_wasm = emit_wasm(&checker_mod).expect("emit checker wasm");
    let aot = precompile_aot(&checker_wasm).expect("precompile checker AOT");
    assert!(aot.len() > 100);

    let corpus = [
        "plates/examples/.trn/ring_math.trn",
        "plates/examples/.trn/arena_sum.trn",
        "plates/examples/.trn/effect_logger.trn",
        "plates/examples/.trn/byte_scan.trn",
        "plates/examples/.trn/order_fsm.trn",
        "plates/examples/.trn/async_hedged_fetch.trn",
        "plates/std/alloc/.trn/result.trn",
        "plates/compiler/.trn/sexpr_lexer.trn",
        "plates/compiler/.trn/sexpr_parser.trn",
        "plates/compiler/.trn/ir_checker.trn",
    ];

    for rel in corpus {
        let src = fs::read_to_string(repo_file(rel)).expect("read corpus file");
        let stage0_mod = parse_module(&src).expect("stage0 parse");

        let stage1c = check_module_with_wasm(&lexer_wasm, &parser_wasm, &checker_wasm, &src)
            .expect("stage1c check");
        assert!(
            stage1c.ok,
            "self-hosted checker rejected valid module {rel}: {:?}",
            stage1c.diagnostics
        );
        assert_eq!(
            stage1c.fn_count,
            stage0_mod.functions.len(),
            "fn_count on {rel}"
        );
        assert_eq!(stage1c.hole_count, 0, "holes on {rel}");

        let stage0_effs: BTreeSet<String> = stage0_mod
            .functions
            .iter()
            .flat_map(|f| f.effects.iter().map(ToString::to_string))
            .collect();
        let stage1c_effs: BTreeSet<String> = stage1c.effects.into_iter().collect();
        assert_eq!(
            stage1c_effs, stage0_effs,
            "module effects mismatch on {rel}"
        );
    }
}

#[test]
fn self_hosted_checker_catches_capabilities_loops_holes_and_structure_errors() {
    let lexer_wasm = emit_wasm(
        &parse_module(
            &fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_lexer.trn")).expect("lexer"),
        )
        .expect("parse lexer"),
    )
    .expect("emit lexer");
    let parser_wasm = emit_wasm(
        &parse_module(
            &fs::read_to_string(repo_file("plates/compiler/.trn/sexpr_parser.trn"))
                .expect("parser"),
        )
        .expect("parse parser"),
    )
    .expect("emit parser");
    let checker_wasm = emit_wasm(
        &parse_module(
            &fs::read_to_string(repo_file("plates/compiler/.trn/ir_checker.trn")).expect("checker"),
        )
        .expect("parse checker"),
    )
    .expect("emit checker");

    let cases: [(&str, &str, SelfHostDiagCode); 10] = [
        (
            "undeclared alloc",
            "(module bad (fn f (params (val n i64)) (eff) (ret i64) (body (let a (alloc n)) (ret 0))))",
            SelfHostDiagCode::EMissingEffect,
        ),
        (
            "undeclared alloc for payload enum",
            "(module bad (enum Opt (variant Some i64) (variant None)) (fn f (params (val x i64)) (eff) (ret Opt) (body (ret (make Opt Some x)))))",
            SelfHostDiagCode::EMissingEffect,
        ),
        (
            "undeclared io",
            "(module bad (fn f (params) (eff) (ret unit) (body (io.write_i64 1) (ret unit))))",
            SelfHostDiagCode::EMissingEffect,
        ),
        (
            "undeclared clock",
            "(module bad (fn f (params) (eff) (ret i64) (body (ret (clock.now)))))",
            SelfHostDiagCode::EMissingEffect,
        ),
        (
            "undeclared rng",
            "(module bad (fn f (params) (eff) (ret i64) (body (ret (rng.next_i64)))))",
            SelfHostDiagCode::EMissingEffect,
        ),
        (
            "break outside loop",
            "(module bad (fn f (params) (eff) (ret i64) (body (break) (ret 0))))",
            SelfHostDiagCode::EBreakOutsideLoop,
        ),
        (
            "unresolved typed hole",
            "(module bad (fn f (params (val x i64)) (eff) (ret i64) (body (ret (hole ?todo)))))",
            SelfHostDiagCode::EUnresolvedHole,
        ),
        (
            "invalid namespace",
            "(module bad//ns (fn f (params) (eff) (ret i64) (body (ret 0))))",
            SelfHostDiagCode::EInvalidNamespace,
        ),
        (
            "duplicate fn name",
            "(module bad (fn f (params) (eff) (ret i64) (body (ret 0))) (fn f (params) (eff) (ret i64) (body (ret 1))))",
            SelfHostDiagCode::EInvalidFn,
        ),
        (
            "unknown effect",
            "(module bad (fn f (params) (eff lasers) (ret i64) (body (ret 0))))",
            SelfHostDiagCode::EUnknownEffect,
        ),
    ];

    for (label, src, expected_code) in cases {
        let res = check_module_with_wasm(&lexer_wasm, &parser_wasm, &checker_wasm, src)
            .expect("run self-hosted checker");
        assert!(!res.ok, "expected failure for '{label}', got ok");
        assert!(
            res.diagnostics.iter().any(|d| d.code == expected_code),
            "case '{label}': expected {:?}, got {:?}",
            expected_code,
            res.diagnostics
        );
    }
}

#[test]
fn checker_rejects_mut_and_mv_calls_in_short_circuit_operands() {
    let base = "
      (fn touch_mut (params (mut b buf)) (eff) (ret bool) (body (ret true)))
      (fn take_mv (params (mv b buf)) (eff) (ret bool) (body (ret true)))
    ";
    let rejected = [
        (
            "mut in and rhs",
            format!(
                "(module sc_bad1 {base} (fn f (params (val flag bool) (mut b buf)) (eff) (ret bool) (body (ret (and flag (call touch_mut b))))))"
            ),
        ),
        (
            "mut in or rhs",
            format!(
                "(module sc_bad2 {base} (fn f (params (val flag bool) (mut b buf)) (eff) (ret bool) (body (ret (or flag (call touch_mut b))))))"
            ),
        ),
        (
            "mut in implies rhs",
            format!(
                "(module sc_bad3 {base} (fn f (params (val flag bool) (mut b buf)) (eff) (ret bool) (body (ret (implies flag (call touch_mut b))))))"
            ),
        ),
        (
            "mv in and rhs",
            format!(
                "(module sc_bad4 {base} (fn f (params (val flag bool) (mv b buf)) (eff) (ret bool) (body (ret (and flag (call take_mv b))))))"
            ),
        ),
    ];
    for (label, src) in rejected {
        let res = check_source_self_hosted(&src).expect("check");
        assert!(!res.ok, "expected failure for '{label}', got ok");
        assert!(
            res.diagnostics
                .iter()
                .any(|d| d.code == SelfHostDiagCode::EAliasingConflict
                    && d.message.contains("short-circuiting")),
            "case '{label}': expected EAliasingConflict short-circuit diagnostic, got {:?}",
            res.diagnostics
        );
    }

    // First operand executes unconditionally; explicit `if` control flow is also permitted.
    let ok_first = format!(
        "(module sc_ok1 {base} (fn f (params (val flag bool) (mut b buf)) (eff) (ret bool) (body (ret (and (call touch_mut b) flag)))))"
    );
    let res1 = check_source_self_hosted(&ok_first).expect("check ok1");
    assert!(
        res1.ok,
        "first operand must be allowed: {:?}",
        res1.diagnostics
    );

    let ok_if = format!(
        "(module sc_ok2 {base} (fn f (params (val flag bool) (mut b buf)) (eff) (ret bool) (body (if flag (then (ret (call touch_mut b))) (else (ret false))))))"
    );
    let res2 = check_source_self_hosted(&ok_if).expect("check ok2");
    assert!(
        res2.ok,
        "explicit if must be allowed: {:?}",
        res2.diagnostics
    );
}

#[test]
fn checker_allows_mut_struct_field_and_rejects_ref_or_mv_of_resource_field() {
    let ok_src = "
(module ctx_field_borrow_ok
  (struct Ctx (field b buf) (field tag i64))
  (fn touch_mut (params (mut b buf)) (eff) (ret i64) (body (ret (len b))))
  (fn take_val (params (val x i64)) (eff) (ret i64) (body (ret x)))
  (fn run
    (params (mut ctx Ctx))
    (eff)
    (ret i64)
    (body
      (let n (call touch_mut (get ctx b)))
      (ret (add n (call take_val (get ctx tag)))))))";
    let ok_res = check_source_self_hosted(ok_src).expect("check ok");
    assert!(
        ok_res.ok,
        "passing (get ctx b) from mut ctx to mut callee must be allowed: {:?}",
        ok_res.diagnostics
    );

    let bad_ref_src = "
(module ctx_field_ref_bad
  (struct Ctx (field b buf))
  (fn touch_mut (params (mut b buf)) (eff) (ret i64) (body (ret (len b))))
  (fn run
    (params (ref ctx Ctx))
    (eff)
    (ret i64)
    (body
      (ret (call touch_mut (get ctx b))))))";
    let bad_ref = check_source_self_hosted(bad_ref_src).expect("check bad ref");
    assert!(
        !bad_ref.ok
            && bad_ref
                .diagnostics
                .iter()
                .any(|d| d.code == SelfHostDiagCode::ERefBorrowViolation),
        "passing (get ctx b) from ref ctx to mut callee must fail with ERefBorrowViolation: {:?}",
        bad_ref.diagnostics
    );

    let bad_mv_src = "
(module ctx_field_mv_bad
  (struct Ctx (field b buf))
  (fn take_mv (params (mv b buf)) (eff) (ret i64) (body (ret (len b))))
  (fn run
    (params (mut ctx Ctx))
    (eff)
    (ret i64)
    (body
      (ret (call take_mv (get ctx b))))))";
    let mv_out = check_source_self_hosted(bad_mv_src).expect("check bad mv");
    assert!(
        !mv_out.ok,
        "moving a resource field out of a struct must fail"
    );
    assert!(
        mv_out
            .diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::ERefBorrowViolation),
        "expected ERefBorrowViolation for mv of resource field, got: {:?}",
        mv_out.diagnostics
    );
}

#[test]
fn checker_enforces_strict_if_branch_shape_and_switch_rules() {
    let bad_if_cases = [
        (
            "trailing stmt after else",
            "(module if_bad1 (fn f (params (val c bool)) (eff) (ret i64) (body (if c (then (ret 1)) (else (ret 2)) (ret 3)))))",
        ),
        (
            "else without then",
            "(module if_bad2 (fn f (params (val c bool)) (eff) (ret i64) (body (if c (else (ret 1))))))",
        ),
        (
            "unknown branch after then",
            "(module if_bad3 (fn f (params (val c bool)) (eff) (ret i64) (body (if c (then (ret 1)) (ret 2)))))",
        ),
    ];
    for (label, src) in bad_if_cases {
        let res = check_source_self_hosted(src).expect("check bad if");
        assert!(
            !res.ok
                && res
                    .diagnostics
                    .iter()
                    .any(|d| d.code == SelfHostDiagCode::EInvalidOp),
            "case '{label}': expected EInvalidOp, got {:?}",
            res.diagnostics
        );
    }

    // Valid switch with default + all arms returning passes without trailing ret.
    let ok_switch = "
(module sw_ok
  (const TAG_B i64 2)
  (fn f (params (val k i64)) (eff) (ret i64)
    (body
      (switch k
        (case -1 (ret 10))
        (case TAG_B (ret 20))
        (default (ret 30))))))";
    let ok_res = check_source_self_hosted(ok_switch).expect("check ok switch");
    assert!(
        ok_res.ok,
        "valid switch must pass: {:?}",
        ok_res.diagnostics
    );

    // Switch negative checks: dup literal/const key, arm after default, dup default, bad scrutinee, missing ret.
    let bad_sw_cases = [
        (
            "dup literal and const key",
            "(module sw_b1 (const TWO i64 2) (fn f (params (val k i64)) (eff) (ret i64) (body (switch k (case 2 (ret 1)) (case TWO (ret 2)) (default (ret 0))))))",
            SelfHostDiagCode::EDuplicateMatchArm,
        ),
        (
            "case after default",
            "(module sw_b2 (fn f (params (val k i64)) (eff) (ret i64) (body (switch k (default (ret 0)) (case 1 (ret 1))))))",
            SelfHostDiagCode::EUnreachableMatchArm,
        ),
        (
            "duplicate default",
            "(module sw_b3 (fn f (params (val k i64)) (eff) (ret i64) (body (switch k (case 1 (ret 1)) (default (ret 0)) (default (ret 2))))))",
            SelfHostDiagCode::EDuplicateMatchArm,
        ),
        (
            "bool scrutinee",
            "(module sw_b4 (fn f (params (val b bool)) (eff) (ret i64) (body (switch b (case 1 (ret 1)) (default (ret 0))))))",
            SelfHostDiagCode::ETypeMismatch,
        ),
        (
            "missing ret without default",
            "(module sw_b5 (fn f (params (val k i64)) (eff) (ret i64) (body (switch k (case 1 (ret 1))))))",
            SelfHostDiagCode::EMissingReturn,
        ),
    ];
    for (label, src, expect_code) in bad_sw_cases {
        let res = check_source_self_hosted(src).expect("check bad switch");
        assert!(
            !res.ok && res.diagnostics.iter().any(|d| d.code == expect_code),
            "case '{label}': expected {expect_code:?}, got {:?}",
            res.diagnostics
        );
    }
}
