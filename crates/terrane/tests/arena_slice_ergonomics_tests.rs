//! End-to-end tests for zero-copy borrowed subslices (`subslice_bytes`/`subslice_buf`),
//! memory-safe scoped arena reclamation (`arena_scope`), explicit table-capacity diagnostics
//! (`ECapacityExceeded`), and cross-plate `ns::Type` rewriting.

use std::path::Path;
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    OutputKind, RunConfig, SelfHostDiagCode, WasmArg, check_source_self_hosted, emit_wasm,
    generate_vcs_for_source, parse_module, run_wasm, run_wasm_args, run_wasm_with_bytes,
};

#[test]
fn subslice_bytes_and_buf_are_zero_alloc_proved_and_reject_oob_and_mutation() {
    let src = "
(module test/subslice_demo
  (fn slice_byte_sum
    (params (ref b bytes) (val off i64) (val n i64))
    (eff)
    (req (and (ge off 0) (ge n 2) (le off (len b)) (le n (sub (len b) off))))
    (ens (and (ge result 0) (le result 510)))
    (ret i64)
    (body
      (let sub (subslice_bytes b off n))
      (ret (add (load_u8 sub 0) (load_u8 sub 1)))))
  (fn slice_buf_sum
    (params (ref xs buf) (val off i64) (val n i64))
    (eff)
    (req (and (ge off 0) (ge n 2) (le off (len xs)) (le n (sub (len xs) off))))
    (ret i64)
    (body
      (let sub (subslice_buf xs off n))
      (ret (add (load sub 0) (load sub 1))))))
";
    let chk = check_source_self_hosted(src).expect("check");
    assert!(chk.ok, "unexpected diagnostics: {:?}", chk.diagnostics);
    assert!(
        !chk.effects.contains(&"alloc".to_owned()),
        "subslice must be pure (no alloc effect)"
    );

    let vcs = generate_vcs_for_source(src).expect("vcgen");
    let proof =
        prove_smt_bundle("subslice_demo", &vcs.smt_bundle, &Z3Config::default()).expect("z3 prove");
    assert!(proof.all_proved, "proof failed: {proof:?}");
    assert!(proof.proved >= 4);

    let wasm = emit_wasm(&parse_module(src).expect("parse")).expect("emit");
    let rb = run_wasm_with_bytes(
        &wasm,
        "slice_byte_sum",
        b"abcdef",
        &[2, 3],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run bytes");
    assert_eq!(rb.return_i64, i64::from(b'c') + i64::from(b'd'));
    assert_eq!(
        rb.arena_bytes_used, 8,
        "only the 6-byte input aligned to 8B should be in arena (0 extra alloc)"
    );

    let ri = run_wasm_args(
        &wasm,
        "slice_buf_sum",
        &[
            WasmArg::I64Buf(&[10, 20, 30, 40, 50]),
            WasmArg::Scalar(2),
            WasmArg::Scalar(3),
        ],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run buf");
    assert_eq!(ri.return_i64, 70); // 30 + 40
    assert_eq!(ri.arena_bytes_used, 40); // only the 5*8 input words

    // Negative Z3 test: out-of-bounds subslice is caught by Z3
    let bad_oob = "
(module test/bad_subslice
  (fn oob
    (params (ref b bytes) (val off i64) (val n i64))
    (eff)
    (ret bytes)
    (body (ret (subslice_bytes b off n)))))
";
    let bad_vcs = generate_vcs_for_source(bad_oob).expect("vcgen bad");
    let bad_proof = prove_smt_bundle("bad_subslice", &bad_vcs.smt_bundle, &Z3Config::default())
        .expect("z3 bad");
    assert!(!bad_proof.all_proved, "unbounded subslice must fail Z3");

    // Negative checker test: mutating a borrowed subslice is forbidden (E0202)
    let bad_mut = "
(module test/bad_subslice_mut
  (fn mutate_sub
    (params (mut b bytes))
    (eff)
    (req (ge (len b) 4))
    (ret unit)
    (body
      (let sub (subslice_bytes b 1 2))
      (store_u8 sub 0 65)
      (ret unit))))
";
    let mut_chk = check_source_self_hosted(bad_mut).expect("check mut");
    assert!(!mut_chk.ok);
    assert!(
        mut_chk
            .diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::ERefBorrowViolation),
        "expected ERefBorrowViolation on mutating subslice, got: {:?}",
        mut_chk.diagnostics
    );
}

#[test]
fn arena_scope_reclaims_memory_across_iterations_and_nested_scopes() {
    // Allocates 1000 * 64 KB = 64 MB inside `(arena_scope ...)`, verifying peak final arena is ~0 B!
    let src = "
(module test/arena_scope_reclaim
  (fn loop_reclaim
    (params (val iters i64))
    (eff alloc)
    (req (and (ge iters 0) (le iters 2000)))
    (ens (and (ge result 0) (le result (mul iters 255))))
    (ret i64)
    (body
      (let_mut acc 0)
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i iters) (ge acc 0) (le acc (mul i 255))))
        (decreases (sub iters i))
        (lt i iters)
        (arena_scope
          (let tmp (alloc_bytes 65536))
          (store_u8 tmp 0 7)
          (arena_scope
            (let inner (alloc_bytes 4096))
            (store_u8 inner 0 3)
            ; Break inside a loop nested INSIDE arena_scope is allowed!
            (let_mut k 0)
            (while
              (inv (and (ge k 0) (le k 2)))
              (decreases (sub 2 k))
              (lt k 2)
              (set k (add k 1))
              (break)))
          (set acc (add acc (load_u8 tmp 0))))
        (set i (add i 1)))
      (ret acc))))
";
    let chk = check_source_self_hosted(src).expect("check");
    assert!(chk.ok, "unexpected diagnostics: {:?}", chk.diagnostics);

    let vcs = generate_vcs_for_source(src).expect("vcgen");
    let proof = prove_smt_bundle("arena_scope_reclaim", &vcs.smt_bundle, &Z3Config::default())
        .expect("z3 prove");
    assert!(proof.all_proved, "proof failed: {proof:?}");

    let wasm = emit_wasm(&parse_module(src).expect("parse")).expect("emit");
    let res = run_wasm(
        &wasm,
        "loop_reclaim",
        &[1000],
        &RunConfig {
            fuel_limit: 10_000_000,
            ..RunConfig::default()
        },
    )
    .expect("run");
    assert_eq!(res.return_value.as_deref(), Some("7000"));
    assert_eq!(
        res.arena_bytes_used, 0,
        "arena_scope must reset __terrane_heap_ptr back to 0 bytes used after loop"
    );
}

#[test]
fn arena_scope_statically_rejects_all_escape_channels() {
    let cases = [
        (
            "ret inside arena_scope",
            "(module t/e1 (fn f (params) (eff alloc) (ret i64) (body (arena_scope (ret 1)) (ret 0))))",
        ),
        (
            "outer break inside arena_scope",
            "(module t/e2 (fn f (params) (eff alloc) (ret i64) (body (let_mut i 0) (while (lt i 1) (arena_scope (break)) (set i 1)) (ret i))))",
        ),
        (
            "set outer resource inside arena_scope",
            "(module t/e3 (fn f (params) (eff alloc) (ret bytes) (body (let_mut out \"a\") (arena_scope (let tmp (alloc_bytes 4)) (set out tmp)) (ret out))))",
        ),
        (
            "set_field outer struct inside arena_scope",
            "(module t/e4 (struct Box (field data bytes)) (fn f (params) (eff alloc) (ret bytes) (body (let b (new Box \"a\")) (arena_scope (let tmp (alloc_bytes 4)) (set_field b data tmp)) (ret (get b data)))))",
        ),
        (
            "mut-borrow outer struct inside arena_scope",
            "(module t/e5 (struct Box (field data bytes)) (fn touch (params (mut b Box)) (eff alloc) (ret unit) (body (set_field b data (alloc_bytes 4)) (ret unit))) (fn f (params) (eff alloc) (ret bytes) (body (let b (new Box \"a\")) (arena_scope (do (call touch b))) (ret (get b data)))))",
        ),
    ];

    for (label, src) in cases {
        let chk = check_source_self_hosted(src).expect("check");
        assert!(!chk.ok, "case '{label}' must fail static check");
        assert!(
            chk.diagnostics
                .iter()
                .any(|d| d.code == SelfHostDiagCode::EArenaEscape),
            "case '{label}' expected EArenaEscape, got: {:?}",
            chk.diagnostics
        );
    }
}

#[test]
fn compiler_reports_explicit_capacity_exceeded_instead_of_silently_truncating() {
    use std::fmt::Write;
    let mut struct_src = String::from("(module test/too_many_structs\n");
    for i in 0..33 {
        let _ = writeln!(struct_src, "  (struct S{i} (field x i64))");
    }
    struct_src.push_str("  (fn f (params) (eff) (ret i64) (body (ret 0))))\n");
    let chk_s = check_source_self_hosted(&struct_src).expect("check structs");
    assert!(!chk_s.ok);
    assert!(
        chk_s
            .diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::ECapacityExceeded && d.message.contains("structs")),
        "expected ECapacityExceeded for structs, got: {:?}",
        chk_s.diagnostics
    );

    let mut enum_src = String::from("(module test/too_many_enums\n");
    for i in 0..33 {
        let _ = writeln!(enum_src, "  (enum E{i} (variant A))");
    }
    enum_src.push_str("  (fn f (params) (eff) (ret i64) (body (ret 0))))\n");
    let chk_e = check_source_self_hosted(&enum_src).expect("check enums");
    assert!(!chk_e.ok);
    assert!(
        chk_e
            .diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::ECapacityExceeded && d.message.contains("enums")),
        "expected ECapacityExceeded for enums, got: {:?}",
        chk_e.diagnostics
    );
}

#[test]
fn cross_plate_linker_rewrites_qualified_struct_type_names() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let plates_dir = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("repo root")
        .join("plates");

    let spec_md = "\
# test/qual_type_demo

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Behavior

### `wrap_hello() -> bytes`

- Returns `len(result) == 5`

| returns |
| --- |
| \"hello\" |
";
    let mod_trn = "
(module test/qual_type_demo
  (fn push_hi
    (params (mut sb std/alloc/str_buf::StrBuf))
    (eff alloc)
    (req (and (ge (get sb count) 0) (le (get sb count) (len (get sb data)))))
    (ens (and (ge (get sb count) 0) (le (get sb count) (len (get sb data))) (eq (get sb count) 5)))
    (ret unit)
    (body
      (if (eq (get sb count) 0)
        (then (let _ok (call std/alloc/str_buf::str_buf_push_bytes sb \"hello\"))))))
  (fn wrap_hello
    (params)
    (eff alloc)
    (ens (eq (len result) 5))
    (ret bytes)
    (body
      (let sb (call std/alloc/str_buf::str_buf_new 16))
      (do (call push_hi sb))
      (ret (call std/alloc/str_buf::str_buf_finish sb)))))
";
    let spec = parse_spec(spec_md).expect("parse spec");
    let module = parse_module(mod_trn).expect("parse mod");
    let cfg = VerifyConfig {
        plate_search_roots: vec![plates_dir],
        ..VerifyConfig::default()
    };
    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "verification failed: {:?}", report.failures);
    assert!(report.obligations_proved > 0);
}
