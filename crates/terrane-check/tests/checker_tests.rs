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
