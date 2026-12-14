//! Integration tests for `terrane-check` type, ownership, region, capability, and hole checking.

use terrane_check::check_module;
use terrane_ir::{Type, parse_module};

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
    let report = check_module(&m);
    assert!(!report.ok);
    assert!(report.diagnostics.iter().any(|d| d.code == "E0301"));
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
    let report = check_module(&m);
    assert!(!report.ok);
    assert!(report.diagnostics.iter().any(|d| d.code == "E0201"));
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
    let report = check_module(&m);
    assert!(!report.ok);
    assert!(report.diagnostics.iter().any(|d| d.code == "E0202"));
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
    let report = check_module(&m);
    assert!(!report.ok);
    assert!(report.diagnostics.iter().any(|d| d.code == "E0204"));
}

#[test]
fn reports_typed_hole_with_scope_context() {
    let m = parse_module(
        "(module hole_demo
           (fn f
             (params (val a i64) (val b i64))
             (eff io)
             (ret i64)
             (body (ret (hole ?answer)))))",
    )
    .expect("parse");
    let report = check_module(&m);
    assert!(!report.ok);
    assert_eq!(report.holes.len(), 1);
    assert_eq!(report.holes[0].name, "answer");
    assert_eq!(report.holes[0].expected_type, Some(Type::I64));
    assert_eq!(report.holes[0].bindings_in_scope.len(), 2);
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
    let r1 = check_module(&bad_ref);
    assert!(!r1.ok);
    assert!(r1.diagnostics.iter().any(|d| d.code == "E0202"));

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
    let r2 = check_module(&bad_field);
    assert!(!r2.ok);
    assert!(r2.diagnostics.iter().any(|d| d.code == "E0107"));

    let no_alloc = parse_module(
        "(module bad_struct_alloc
           (struct Point (field x i64))
           (fn mk
             (params (val x i64))
             (eff)
             (ret Point)
             (body (ret (new Point x)))))",
    )
    .expect("parse");
    let r3 = check_module(&no_alloc);
    assert!(!r3.ok);
    assert!(r3.diagnostics.iter().any(|d| d.code == "E0301"));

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
    let r4 = check_module(&bad_copy);
    assert!(!r4.ok);
    assert!(r4.diagnostics.iter().any(|d| d.code == "E0202"));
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
    let ok = check_module(&valid);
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
    let r1 = check_module(&non_exhaustive);
    assert!(!r1.ok);
    assert!(
        r1.diagnostics
            .iter()
            .any(|d| d.code == "E0111" && d.message.contains("Blue")),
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
    let r2 = check_module(&dup_and_wild);
    assert!(!r2.ok);
    assert!(r2.diagnostics.iter().any(|d| d.code == "E0112"));
    assert!(r2.diagnostics.iter().any(|d| d.code == "E0114"));
    assert!(r2.diagnostics.iter().any(|d| d.code == "E0113"));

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
    let r3 = check_module(&bad_cap_and_ref);
    assert!(!r3.ok);
    assert!(r3.diagnostics.iter().any(|d| d.code == "E0301"));
    assert!(r3.diagnostics.iter().any(|d| d.code == "E0202"));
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
    let ok = check_module(&valid);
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
    let r = check_module(&bad);
    assert!(!r.ok);
    assert!(
        r.diagnostics.iter().filter(|d| d.code == "E0120").count() >= 2,
        "expected >= 2 E0120 diagnostics, got: {r:#?}"
    );
    assert!(
        r.diagnostics.iter().any(|d| d.code == "E0203"),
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
    let rok = check_module(&bytes_const_ok);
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
    let rbad = check_module(&bytes_const_bad);
    assert!(!rbad.ok);
    assert_eq!(
        rbad.diagnostics
            .iter()
            .filter(|d| d.code == "E0202")
            .count(),
        2,
        "expected 2 E0202 diagnostics for mut/mv of bytes const, got: {rbad:#?}"
    );
}
