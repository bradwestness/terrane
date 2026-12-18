//! End-to-end semantic checker tests running directly against Terrane's embedded
//! self-hosted `compiler/bootstrap/ir_checker.wasm` (types, linear ownership, aliasing,
//! structs, exhaustive enums, module consts, structured async, capabilities, and holes).

use terrane::wasm::{check_module_self_hosted, parse_module};

#[test]
fn rejects_missing_capability_effect() {
    let m = parse_module(
        "(module bad_eff
           (fn pure_fn
             (params (val x i64))
             (eff)
             (ret i64)
             (body
               (do (host io.write_i64 x))
               (ret x))))",
    )
    .expect("parse");
    let report = check_module_self_hosted(&m).expect("check");
    assert!(!report.ok);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0301"),
        "expected E0301, got: {report:#?}"
    );
}

#[test]
fn rejects_use_after_move_on_buf() {
    let m = parse_module(
        "(module bad_move
           (fn sink (params (mv b buf)) (eff) (ret i64) (body (ret (len b))))
           (fn main
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let b (alloc 4))
               (let a (call sink b))
               (let c (len b))
               (ret (add a c)))))",
    )
    .expect("parse");
    let report = check_module_self_hosted(&m).expect("check");
    assert!(!report.ok);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0201"),
        "expected E0201, got: {report:#?}"
    );
}

#[test]
fn rejects_mutating_shared_ref_buffer() {
    let m = parse_module(
        "(module bad_ref
           (fn writer
             (params (ref b buf))
             (eff)
             (ret unit)
             (body
               (store b 0 99)
               (ret unit))))",
    )
    .expect("parse");
    let report = check_module_self_hosted(&m).expect("check");
    assert!(!report.ok);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0202"),
        "expected E0202, got: {report:#?}"
    );
}

#[test]
fn rejects_exclusive_aliasing_in_same_call() {
    let m = parse_module(
        "(module bad_alias
           (fn swap_pair (params (mut a buf) (ref b buf)) (eff) (ret i64) (body (ret (len a))))
           (fn main
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let b (alloc 4))
               (ret (call swap_pair b b)))))",
    )
    .expect("parse");
    let report = check_module_self_hosted(&m).expect("check");
    assert!(!report.ok);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0204"),
        "expected E0204, got: {report:#?}"
    );
}

#[test]
fn reports_typed_hole_with_name() {
    let m = parse_module(
        "(module hole_demo
           (fn f
             (params (val a i64) (val b i64))
             (eff io)
             (ret i64)
             (body (ret (hole ?answer)))))",
    )
    .expect("parse");
    let report = check_module_self_hosted(&m).expect("check");
    assert!(!report.ok);
    assert_eq!(report.hole_count, 1);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "HOLE" && d.message.contains("answer")),
        "expected HOLE mentioning 'answer', got: {report:#?}"
    );
}

#[test]
fn rejects_struct_ref_mutation_unknown_field_and_missing_alloc() {
    let bad_ref = parse_module(
        "(module bad_struct_ref
           (struct Point (field x i64) (field y i64))
           (fn mutate_ref
             (params (ref p Point))
             (eff)
             (ret unit)
             (body
               (set_field p x 42)
               (ret unit))))",
    )
    .expect("parse");
    let r1 = check_module_self_hosted(&bad_ref).expect("check");
    assert!(!r1.ok);
    assert!(
        r1.diagnostics.iter().any(|d| d.code.code_str() == "E0202"),
        "expected E0202, got: {r1:#?}"
    );

    let bad_field = parse_module(
        "(module bad_struct_field
           (struct Point (field x i64))
           (fn read_z
             (params (ref p Point))
             (eff)
             (ret i64)
             (body (ret (get p z)))))",
    )
    .expect("parse");
    let r2 = check_module_self_hosted(&bad_field).expect("check");
    assert!(!r2.ok);
    assert!(
        r2.diagnostics.iter().any(|d| d.code.code_str() == "E0107"),
        "expected E0107, got: {r2:#?}"
    );

    let pure_val_struct = parse_module(
        "(module pure_struct_ok
           (struct Point (field x i64))
           (fn mk
             (params (val x i64))
             (eff)
             (ret Point)
             (body (ret (new Point x)))))",
    )
    .expect("parse");
    let r3_pure = check_module_self_hosted(&pure_val_struct).expect("check");
    assert!(
        r3_pure.ok,
        "pure scalar value struct must not require alloc: {r3_pure:#?}"
    );

    let no_alloc = parse_module(
        "(module bad_struct_alloc
           (struct Holder (field data bytes))
           (fn mk
             (params (ref d bytes))
             (eff)
             (ret Holder)
             (body (ret (new Holder d)))))",
    )
    .expect("parse");
    let r3 = check_module_self_hosted(&no_alloc).expect("check");
    assert!(!r3.ok);
    assert!(
        r3.diagnostics.iter().any(|d| d.code.code_str() == "E0301"),
        "expected E0301 for heap-backed struct without alloc, got: {r3:#?}"
    );

    let bad_copy = parse_module(
        "(module bad_copy_ref
           (fn copy_ref
             (params (ref dst bytes) (ref src bytes))
             (eff)
             (ret unit)
             (body
               (copy_bytes dst 0 src 0 1)
               (ret unit))))",
    )
    .expect("parse");
    let r4 = check_module_self_hosted(&bad_copy).expect("check");
    assert!(!r4.ok);
    assert!(
        r4.diagnostics.iter().any(|d| d.code.code_str() == "E0202"),
        "expected E0202, got: {r4:#?}"
    );
}

#[test]
fn checks_unit_and_payload_enums_exhaustiveness_and_ownership() {
    let valid = parse_module(
        "(module enum_ok
           (enum Color (variant Red) (variant Green) (variant Blue))
           (enum Res (variant Ok i64) (variant Err i64))
           (fn code
             (params (val c Color))
             (eff)
             (ret i64)
             (body
               (match c
                 (case (Red) (ret 1))
                 (case Green (ret 2))
                 (case _ (ret 3)))))
           (fn unwrap_or
             (params (ref r Res) (val fallback i64))
             (eff)
             (ret i64)
             (body
               (match r
                 (case (Ok v) (ret v))
                 (case (Err _) (ret fallback)))))
           (fn mk_ok
             (params (val x i64))
             (eff alloc)
             (ret Res)
             (body (ret (make Res Ok x)))))",
    )
    .expect("parse valid enum");
    let ok = check_module_self_hosted(&valid).expect("check");
    assert!(ok.ok, "valid enum module failed: {ok:#?}");

    // Non-exhaustive match -> E0111 listing missing variant
    let non_exhaustive = parse_module(
        "(module bad_match
           (enum Color (variant Red) (variant Green) (variant Blue))
           (fn f (params (val c Color)) (eff) (ret i64)
             (body
               (match c
                 (case (Red) (ret 1))
                 (case (Green) (ret 2))))))",
    )
    .expect("parse non-exhaustive");
    let r1 = check_module_self_hosted(&non_exhaustive).expect("check");
    assert!(!r1.ok);
    assert!(
        r1.diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0111" && d.message.contains("Blue")),
        "expected E0111 missing Blue, got: {r1:#?}"
    );

    // Duplicate arm (E0112) + redundant wildcard (E0114) + unreachable after wildcard (E0113)
    let dup_and_wild = parse_module(
        "(module bad_arms
           (enum Bin (variant A) (variant B))
           (fn dup (params (val x Bin)) (eff) (ret i64)
             (body (match x (case A (ret 1)) (case A (ret 2)) (case B (ret 3)))))
           (fn red_wild (params (val x Bin)) (eff) (ret i64)
             (body (match x (case A (ret 1)) (case B (ret 2)) (case _ (ret 0)))))
           (fn after_wild (params (val x Bin)) (eff) (ret i64)
             (body (match x (case _ (ret 0)) (case A (ret 1))))))",
    )
    .expect("parse dup/wild");
    let r2 = check_module_self_hosted(&dup_and_wild).expect("check");
    assert!(!r2.ok);
    assert!(
        r2.diagnostics.iter().any(|d| d.code.code_str() == "E0112"),
        "expected E0112, got: {r2:#?}"
    );
    assert!(
        r2.diagnostics.iter().any(|d| d.code.code_str() == "E0114"),
        "expected E0114, got: {r2:#?}"
    );
    assert!(
        r2.diagnostics.iter().any(|d| d.code.code_str() == "E0113"),
        "expected E0113, got: {r2:#?}"
    );

    // Payload enum without `alloc` -> E0301; mutating buf extracted from `ref` enum -> E0202
    let bad_cap_and_ref = parse_module(
        "(module bad_payload
           (enum MaybeBuf (variant Some buf) (variant None))
           (fn mk (params (mv b buf)) (eff) (ret MaybeBuf)
             (body (ret (make MaybeBuf Some b))))
           (fn mutate_ref (params (ref m MaybeBuf)) (eff) (ret unit)
             (body
               (match m
                 (case (Some b) (store b 0 99) (ret unit))
                 (case (None) (ret unit))))))",
    )
    .expect("parse bad_payload");
    let r3 = check_module_self_hosted(&bad_cap_and_ref).expect("check");
    assert!(!r3.ok);
    assert!(
        r3.diagnostics.iter().any(|d| d.code.code_str() == "E0301"),
        "expected E0301, got: {r3:#?}"
    );
    assert!(
        r3.diagnostics.iter().any(|d| d.code.code_str() == "E0202"),
        "expected E0202, got: {r3:#?}"
    );
}

#[test]
fn checks_module_consts_hex_literals_shadowing_and_errors() {
    let valid = parse_module(
        "(module const_ok
           (const MASK i64 0xFFFF_FFFF)
           (const NEG_HEX i64 -0x10)
           (const FLAG bool true)
           (const SMALL i32 0x2A)
           (fn mask_val
             (params (val x i64))
             (eff)
             (req (ge x NEG_HEX))
             (ens (eq result (band x MASK)))
             (ret i64)
             (body (ret (band x MASK))))
           (fn shadow_const
             (params (val MASK i64))
             (eff)
             (ret i64)
             (body (ret (add MASK 0x10))))
           (fn flag_check
             (params)
             (eff)
             (ret bool)
             (body (ret FLAG)))
           (fn small_i32
             (params)
             (eff)
             (ret i32)
             (body (ret SMALL))))",
    )
    .expect("parse valid consts");
    let ok = check_module_self_hosted(&valid).expect("check");
    assert!(ok.ok, "valid const module failed: {ok:#?}");

    // Duplicate const + const/struct collision -> E0120; mutating const -> E0203
    let bad = parse_module(
        "(module const_bad
           (struct Foo (field x i64))
           (const DUP i64 1)
           (const DUP i64 2)
           (const Foo i64 3)
           (fn mutate
             (params)
             (eff)
             (ret i64)
             (body (set DUP 9) (ret DUP))))",
    )
    .expect("parse bad consts");
    let r = check_module_self_hosted(&bad).expect("check");
    assert!(!r.ok);
    assert!(
        r.diagnostics
            .iter()
            .filter(|d| d.code.code_str() == "E0120")
            .count()
            >= 2,
        "expected >= 2 E0120 diagnostics, got: {r:#?}"
    );
    assert!(
        r.diagnostics.iter().any(|d| d.code.code_str() == "E0203"),
        "expected E0203 when mutating const, got: {r:#?}"
    );

    // `bytes` consts can be borrowed repeatedly as `ref`, but cannot be passed as `mut` or `mv` (E0202)
    let bytes_const_ok = parse_module(
        "(module bytes_const_ok
           (const MSG bytes \"hi\\n\")
           (fn read_len (params (ref b bytes)) (eff) (ret i64) (body (ret (len b))))
           (fn double_len (params) (eff) (ret i64)
             (body (ret (add (call read_len MSG) (call read_len MSG))))))",
    )
    .expect("parse bytes_const_ok");
    let rok = check_module_self_hosted(&bytes_const_ok).expect("check");
    assert!(rok.ok, "valid bytes const failed: {rok:#?}");

    let bytes_const_bad = parse_module(
        "(module bytes_const_bad
           (const MSG bytes \"hi\")
           (fn take_mut (params (mut b bytes)) (eff) (ret unit) (body (store_u8 b 0 65) (ret unit)))
           (fn take_mv (params (mv b bytes)) (eff) (ret i64) (body (ret (len b))))
           (fn bad_mut (params) (eff) (ret unit) (body (do (call take_mut MSG)) (ret unit)))
           (fn bad_mv (params) (eff) (ret i64) (body (ret (call take_mv MSG)))))",
    )
    .expect("parse bytes_const_bad");
    let rbad = check_module_self_hosted(&bytes_const_bad).expect("check");
    assert!(!rbad.ok);
    assert_eq!(
        rbad.diagnostics
            .iter()
            .filter(|d| d.code.code_str() == "E0202")
            .count(),
        2,
        "expected 2 E0202 diagnostics for mut/mv of bytes const, got: {rbad:#?}"
    );
}

#[test]
fn checks_structured_async_capabilities_types_and_aliasing() {
    let valid = parse_module(
        "(module async_ok
           (fn slow_add
             (params (val x i64) (val ms i64))
             (eff async)
             (ret i64)
             (body
               (do (host async.sleep_ms ms))
               (do (host async.yield))
               (ret (add x 1))))
           (fn fanout_and_race
             (params (val a i64) (val b i64))
             (eff async)
             (ret i64)
             (body
               (scope
                 (join
                   (let r1 (call slow_add a 10))
                   (let r2 (call slow_add b 20)))
                 (let winner (race (call slow_add r1 5) (call slow_add r2 30)))
                 (ret winner)))))",
    )
    .expect("parse async_ok");
    let ok = check_module_self_hosted(&valid).expect("check");
    assert!(ok.ok, "valid async module failed: {ok:#?}");

    // Canonical formatter round-trips scope/join/race/async ops cleanly
    let formatted = terrane::ir::format_module(&valid);
    let reparsed = parse_module(&formatted).expect("reparse formatted async module");
    assert_eq!(terrane::ir::format_module(&reparsed), formatted);

    // Missing `async` capability on scope, join, race, and async.sleep_ms -> E0301
    let missing_cap = parse_module(
        "(module async_no_cap
           (fn bad
             (params (val x i64))
             (eff)
             (ret i64)
             (body
               (scope
                 (do (host async.sleep_ms 5))
                 (join (let a x) (let b x))
                 (ret (race a b))))))",
    )
    .expect("parse async_no_cap");
    let r_cap = check_module_self_hosted(&missing_cap).expect("check");
    assert!(!r_cap.ok);
    assert!(
        r_cap
            .diagnostics
            .iter()
            .filter(|d| d.code.code_str() == "E0301")
            .count()
            >= 4,
        "expected >=4 E0301 diagnostics, got: {r_cap:#?}"
    );

    // Race type mismatch (E0102) and duplicate join bindings (E0002)
    let bad_types = parse_module(
        "(module async_bad_types
           (fn f
             (params (val x i64))
             (eff async)
             (ret i64)
             (body
               (join (let dup x) (let dup x))
               (let _ (race x true))
               (ret dup))))",
    )
    .expect("parse async_bad_types");
    let r_types = check_module_self_hosted(&bad_types).expect("check");
    assert!(!r_types.ok);
    assert!(
        r_types
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0002"),
        "expected E0002, got: {r_types:#?}"
    );
    assert!(
        r_types
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0102"),
        "expected E0102, got: {r_types:#?}"
    );
}

#[test]
fn rejects_concurrent_aliasing_in_join_and_race() {
    // Concurrent mutable borrow / move conflict across join & race -> E0204
    let data_race = parse_module(
        "(module async_race_conflict
           (fn mutate_buf
             (params (mut b buf))
             (eff async)
             (ret i64)
             (body (store b 0 1) (ret (load b 0))))
           (fn read_buf
             (params (ref b buf))
             (eff async)
             (ret i64)
             (body (ret (load b 0))))
           (fn bad_join
             (params (mut b buf))
             (eff async)
             (ret i64)
             (body
               (join
                 (let x (call mutate_buf b))
                 (let y (call read_buf b)))
               (ret (add x y))))
           (fn bad_race
             (params (mut b buf))
             (eff async)
             (ret i64)
             (body
               (ret (race (call mutate_buf b) (call mutate_buf b))))))",
    )
    .expect("parse async_race_conflict");
    let r_alias = check_module_self_hosted(&data_race).expect("check");
    assert!(!r_alias.ok);
    assert!(
        r_alias
            .diagnostics
            .iter()
            .filter(|d| d.code.code_str() == "E0204")
            .count()
            >= 2,
        "expected >=2 E0204 diagnostics for concurrent mut aliasing, got: {r_alias:#?}"
    );

    // Nested field access `(get r origin)` passed as `mut` while sibling reads `r` -> E0204
    let nested_race = parse_module(
        "(module nested_async_conflict
           (struct Point (field x i64))
           (struct Rect (field origin Point))
           (fn bump_pt (params (mut p Point)) (eff async) (ret i64)
             (body (set_field p x (add (get p x) 1)) (ret (get p x))))
           (fn read_rect (params (ref r Rect)) (eff async) (ret i64)
             (body (ret (get (get r origin) x))))
           (fn bad_nested
             (params (mut r Rect))
             (eff async)
             (ret i64)
             (body
               (join
                 (let a (call bump_pt (get r origin)))
                 (let b (call read_rect r)))
               (ret (add a b)))))",
    )
    .expect("parse nested_async_conflict");
    let r_nested = check_module_self_hosted(&nested_race).expect("check");
    assert!(!r_nested.ok);
    assert!(
        r_nested
            .diagnostics
            .iter()
            .any(|d| d.code.code_str() == "E0204"),
        "expected E0204 for nested concurrent mut aliasing, got: {r_nested:#?}"
    );
}

#[test]
fn checks_missing_return_pure_contracts_and_match_arm_move_isolation() {
    // Non-unit function missing return -> E0109
    let missing_ret = parse_module(
        "(module bad_ret
           (fn f (params (val x i64)) (eff) (ret i64)
             (body (if (gt x 0) (then (ret 1))))))",
    )
    .expect("parse bad_ret");
    let r1 = check_module_self_hosted(&missing_ret).expect("check");
    assert!(!r1.ok);
    assert!(
        r1.diagnostics.iter().any(|d| d.code.code_str() == "E0109"),
        "expected E0109 missing return, got: {r1:#?}"
    );

    // Effectful operation in pure `req` contract -> E0302
    let impure_req = parse_module(
        "(module bad_contract
           (fn f (params) (eff clock)
             (req (ge (host clock.now) 0))
             (ret i64)
             (body (ret 1))))",
    )
    .expect("parse bad_contract");
    let r2 = check_module_self_hosted(&impure_req).expect("check");
    assert!(!r2.ok);
    assert!(
        r2.diagnostics.iter().any(|d| d.code.code_str() == "E0302"),
        "expected E0302 effect in contract, got: {r2:#?}"
    );

    // Mutually exclusive moves across match arms are allowed; using after non-returning match is E0201
    let match_moves_ok = parse_module(
        "(module match_moves_ok
           (enum Dir (variant Left) (variant Right))
           (fn sink (params (mv b buf)) (eff) (ret i64) (body (ret (len b))))
           (fn f (params (val d Dir)) (eff alloc) (ret i64)
             (body
               (let b (alloc 4))
               (match d
                 (case Left (ret (call sink b)))
                 (case Right (ret (call sink b)))))))",
    )
    .expect("parse match_moves_ok");
    let r3 = check_module_self_hosted(&match_moves_ok).expect("check");
    assert!(r3.ok, "mutually exclusive match moves failed: {r3:#?}");

    let match_moves_bad = parse_module(
        "(module match_moves_bad
           (enum Dir (variant Left) (variant Right))
           (fn sink (params (mv b buf)) (eff) (ret i64) (body (ret (len b))))
           (fn f (params (val d Dir)) (eff alloc) (ret i64)
             (body
               (let b (alloc 4))
               (match d
                 (case Left (do (call sink b)))
                 (case Right (do 0)))
               (ret (len b)))))",
    )
    .expect("parse match_moves_bad");
    let r4 = check_module_self_hosted(&match_moves_bad).expect("check");
    assert!(!r4.ok);
    assert!(
        r4.diagnostics.iter().any(|d| d.code.code_str() == "E0201"),
        "expected E0201 use-after-move across match arm, got: {r4:#?}"
    );
}

#[test]
fn diagnostics_include_source_snippets_and_verify_short_circuits_broken_ir() {
    use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
    use terrane::wasm::check_source_self_hosted;

    let broken_src = "(module broken_demo
  (fn f
    (params (val x i64))
    (eff)
    (ret i64)
    (body
      (ret missing_symbol))))";

    // 1. SelfHostDiagnostic includes an exact source-line + caret snippet.
    let chk = check_source_self_hosted(broken_src).expect("check broken_src");
    assert!(!chk.ok);
    let diag = &chk.diagnostics[0];
    let snippet = diag.snippet.as_deref().expect("diagnostic snippet");
    assert!(
        snippet.contains("(ret missing_symbol))))") && snippet.contains('^'),
        "unexpected snippet:\n{snippet}"
    );

    // 2. verify_module_against_spec short-circuits before Z3 when static check fails.
    let spec = parse_spec(
        "# broken_demo\n\n## Behavior\n\n### `f(x: int) -> int`\n- Returns `result >= 0`\n",
    )
    .expect("parse spec");
    let broken_mod = parse_module(broken_src).expect("parse broken_mod");
    let rep = verify_module_against_spec(&spec, &broken_mod, &VerifyConfig::default());
    assert!(!rep.passed);
    assert_eq!(
        rep.obligations_total, 0,
        "broken IR must short-circuit before running Z3"
    );
    assert!(
        rep.failures.iter().all(|f| f.stage != "proof"),
        "expected no secondary proof failures on broken IR: {:#?}",
        rep.failures
    );
    assert!(
        rep.failures
            .iter()
            .any(|f| f.stage == "check" && f.message.contains("missing_symbol")),
        "expected source snippet in check failure: {:#?}",
        rep.failures
    );

    // 3. Proof failure on valid IR also embeds the offending source snippet.
    let bad_proof_mod = parse_module(
        "(module broken_demo
           (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    )
    .expect("parse bad_proof_mod");
    let proof_rep = verify_module_against_spec(&spec, &bad_proof_mod, &VerifyConfig::default());
    assert!(!proof_rep.passed);
    assert!(
        proof_rep
            .failures
            .iter()
            .any(|f| f.stage == "proof" && f.message.contains("  | ") && f.message.contains('^')),
        "expected source snippet in proof failure: {:#?}",
        proof_rep.failures
    );
}

#[test]
fn string_literal_hex_and_nul_escapes_prove_emit_and_reject_invalid() {
    use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
    use terrane::wasm::{
        OutputKind, RunConfig, check_source_self_hosted, emit_wasm, parse_module, run_wasm_args,
    };

    let src = r#"(module str_esc_demo
      (const HDR bytes "\x00\x01\x7f\xFF\0")
      (fn get_hdr (params) (eff) (ens (eq (len result) 5)) (ret bytes) (body (ret HDR)))
      (fn get_lit (params) (eff) (ens (eq (len result) 7)) (ret bytes) (body (ret "\x02\n\r\t\\\"\0"))))"#;

    let chk = check_source_self_hosted(src).expect("check valid escapes");
    assert!(chk.ok, "valid escapes failed check: {:#?}", chk.diagnostics);

    let spec = parse_spec(
        "# str_esc_demo\n\n## Behavior\n\n### `get_hdr() -> bytes`\n- Returns `len(result) == 5`\n\n### `get_lit() -> bytes`\n- Returns `len(result) == 7`\n",
    )
    .expect("parse spec");
    let module = parse_module(src).expect("parse module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(
        rep.passed,
        "Z3 proof/verify failed on \\xHH/\\0 escapes: {:#?}",
        rep.failures
    );

    let wasm = emit_wasm(&module).expect("emit wasm");
    let hdr = run_wasm_args(
        &wasm,
        "get_hdr",
        &[],
        OutputKind::Bytes,
        &RunConfig::default(),
    )
    .expect("run get_hdr")
    .output_bytes
    .expect("hdr bytes");
    assert_eq!(hdr, vec![0x00, 0x01, 0x7f, 0xff, 0x00]);

    let lit = run_wasm_args(
        &wasm,
        "get_lit",
        &[],
        OutputKind::Bytes,
        &RunConfig::default(),
    )
    .expect("run get_lit")
    .output_bytes
    .expect("lit bytes");
    assert_eq!(lit, vec![0x02, b'\n', b'\r', b'\t', b'\\', b'"', 0x00]);

    for bad_src in [
        r#"(module bad_esc (fn f (params) (eff) (ret bytes) (body (ret "\q"))))"#,
        r#"(module bad_esc (fn f (params) (eff) (ret bytes) (body (ret "\x1"))))"#,
        r#"(module bad_esc (fn f (params) (eff) (ret bytes) (body (ret "\xZZ"))))"#,
        r#"(module bad_esc (const B bytes "\x0g") (fn f (params) (eff) (ret bytes) (body (ret B))))"#,
    ] {
        let bad = check_source_self_hosted(bad_src).expect("check bad escape");
        assert!(
            !bad.ok
                && bad.diagnostics.iter().any(|d| {
                    d.code.code_str() == "E0103"
                        && d.message.contains("invalid string literal escape sequence")
                }),
            "expected E0103 invalid string literal escape on {bad_src}, got: {:#?}",
            bad.diagnostics
        );
    }
}
