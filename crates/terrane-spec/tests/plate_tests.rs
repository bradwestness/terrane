//! Integration tests for Terrane **Plates** (`_plate.trnspec.md`), capability attenuation,
//! BLAKE3 Merkle hash pinning, call-graph tree-shaking, and the `std` meta-plate.

use std::fs;
use std::path::{Path, PathBuf};
use terrane_ir::parse_module;
use terrane_spec::{
    VerifyConfig, load_plate, parse_spec, resolve_and_link, verify_directory,
    verify_module_against_spec,
};
use terrane_wasm::{OutputKind, RunConfig, emit_wasm, run_wasm, run_wasm_with_bytes};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn repo_verify_cfg() -> VerifyConfig {
    let root = repo_root();
    VerifyConfig {
        plate_search_roots: vec![(root.join("specs"), root)],
        ..VerifyConfig::default()
    }
}

#[test]
fn std_meta_plate_loads_verifies_and_has_deterministic_merkle_root() {
    let root = repo_root();
    let plate1 = load_plate("std", &root.join("specs"), &root).expect("load std plate");
    let plate2 = load_plate("std", &root.join("specs"), &root).expect("reload std plate");
    assert_eq!(plate1.name, "std");
    assert_eq!(
        plate1.includes,
        vec![
            "std/core",
            "std/alloc",
            "std/io",
            "std/time",
            "std/rand",
            "std/sim"
        ]
    );
    assert_eq!(plate1.members.len(), 15);
    assert_eq!(plate1.merkle_hash, plate2.merkle_hash);
    assert_eq!(plate1.merkle_hash.len(), 64);

    let report = verify_directory(
        &root.join("specs/std"),
        &root.join("std"),
        &repo_verify_cfg(),
    )
    .expect("verify specs/std");
    assert!(report.passed, "std plate verification failed: {report:#?}");
    assert_eq!(report.specs_checked, 15);
    assert!(report.policies_loaded >= 6);
}

#[test]
fn std_demo_links_tree_shakes_proves_modularly_and_executes() {
    let root = repo_root();
    let spec_src = fs::read_to_string(root.join("specs/std_demo.trnspec.md")).expect("spec");
    let mod_src = fs::read_to_string(root.join("examples/std_demo.trn")).expect("module");
    let spec = parse_spec(&spec_src).expect("parse spec");
    let module = parse_module(&mod_src).expect("parse module");
    let cfg = repo_verify_cfg();

    // 1. Verify tree-shaking pulls in ONLY the 5 called std functions (not all 17 in `std`!)
    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link std_demo");
    assert_eq!(linked.resolved_plates.len(), 1);
    assert_eq!(linked.resolved_plates[0].name, "std");
    assert_eq!(linked.imported_functions.len(), 5);
    assert!(
        !linked
            .imported_functions
            .iter()
            .any(|f| f.contains("append_bytes") || f.contains("encode_sleb")),
        "unused std functions must be tree-shaken out: {:?}",
        linked.imported_functions
    );

    // 2. Full verification (modular Z3 proofs + Wasm budget + scenarios)
    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "std_demo verify failed: {report:#?}");
    assert_eq!(report.scenarios_passed, 7);
    assert!(report.wasm_bytes.unwrap_or(9999) <= 2048);

    // 3. Execute linked bytes functions (`frame_message` & `is_terrane_utf8`) directly in Wasmtime
    let wasm = emit_wasm(&linked.module).expect("emit linked wasm");
    let framed = run_wasm_with_bytes(
        &wasm,
        "frame_message",
        b"hello",
        &[],
        OutputKind::Bytes,
        &RunConfig::default(),
    )
    .expect("run frame_message");
    assert_eq!(framed.output_bytes.as_deref(), Some(b"[hello]".as_slice()));

    let valid = run_wasm_with_bytes(
        &wasm,
        "is_terrane_utf8",
        "terrane:héllo".as_bytes(),
        &[],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run is_terrane_utf8 valid");
    assert_eq!(valid.return_i64, 1);

    let bad_utf8 = run_wasm_with_bytes(
        &wasm,
        "is_terrane_utf8",
        b"terrane:\xFF\xFE",
        &[],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run is_terrane_utf8 invalid");
    assert_eq!(bad_utf8.return_i64, 0);
}

#[test]
fn capability_attenuation_allows_pure_core_and_blocks_alloc_from_std_meta_plate() {
    let cfg = repo_verify_cfg();

    // Importing `std` with `allow: none` permits pure `std/core/hash::mix53`!
    let ok_spec = parse_spec(
        "# pure_consumer
## Permissions
- Only: none
## Dependencies
- `std` (allow: none)
## `h(x: int) -> int`
- Returns `0 <= result <= 9007199254740991`
",
    )
    .expect("parse ok spec");
    let ok_mod = parse_module(
        "(module pure_consumer
           (fn h
             (params (val x i64))
             (eff)
             (ens (and (ge result 0) (le result 9007199254740991)))
             (ret i64)
             (body (ret (call std/core/hash::mix53 x)))))",
    )
    .expect("parse ok mod");
    let ok_rep = verify_module_against_spec(&ok_spec, &ok_mod, &cfg);
    assert!(ok_rep.passed, "pure std/core call should pass: {ok_rep:#?}");

    // Same `std` import with `allow: none` MUST reject calling `std/alloc/leb128::encode_uleb`!
    let bad_spec = parse_spec(
        "# sneaky_consumer
## Permissions
- Only: `alloc`
## Dependencies
- `std` (allow: none)
## `f(v: int) -> int`
",
    )
    .expect("parse bad spec");
    let bad_mod = parse_module(
        "(module sneaky_consumer
           (fn f
             (params (val v i64))
             (eff alloc)
             (ret i64)
             (body (ret (len (call std/alloc/leb128::encode_uleb v))))))",
    )
    .expect("parse bad mod");
    let bad_rep = verify_module_against_spec(&bad_spec, &bad_mod, &cfg);
    assert!(!bad_rep.passed);
    assert!(
        bad_rep.failures.iter().any(|f| {
            f.stage == "dependencies" && f.message.contains("capability attenuation violation")
        }),
        "expected capability attenuation error, got: {bad_rep:#?}"
    );
}

#[test]
fn blake3_merkle_hash_pin_accepts_exact_prefix_and_rejects_mismatch() {
    let root = repo_root();
    let cfg = repo_verify_cfg();
    let std_plate = load_plate("std", &root.join("specs"), &root).expect("load std");
    let good_prefix = &std_plate.merkle_hash[..12];

    let mod_ir = parse_module(
        "(module pinned
           (fn h (params (val x i64)) (eff) (ret i64)
             (body (ret (call std/core/hash::mix53 x)))))",
    )
    .expect("parse");

    let good_spec = parse_spec(&format!(
        "# pinned\n## Permissions\n- Only: none\n## Dependencies\n- `std` (`blake3:{good_prefix}`, allow: none)\n## `h(x: int) -> int`\n"
    ))
    .expect("good spec");
    assert!(verify_module_against_spec(&good_spec, &mod_ir, &cfg).passed);

    let bad_spec = parse_spec(
        "# pinned\n## Permissions\n- Only: none\n## Dependencies\n- `std` (`blake3:deadbeef0000`, allow: none)\n## `h(x: int) -> int`\n",
    )
    .expect("bad spec");
    let bad_rep = verify_module_against_spec(&bad_spec, &mod_ir, &cfg);
    assert!(!bad_rep.passed);
    assert!(
        bad_rep
            .failures
            .iter()
            .any(|f| f.stage == "dependencies" && f.message.contains("Merkle hash mismatch")),
        "expected Merkle hash mismatch, got: {bad_rep:#?}"
    );
}

#[test]
fn detects_cyclic_plate_includes() {
    let tmp = std::env::temp_dir().join(format!("terrane_plate_cycle_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("specs/a")).expect("mkdir a");
    fs::create_dir_all(tmp.join("specs/b")).expect("mkdir b");
    fs::write(
        tmp.join("specs/a/_plate.trnspec.md"),
        "# a\n## Permissions\n- Only: none\n## Includes\n- `b`\n",
    )
    .expect("write a");
    fs::write(
        tmp.join("specs/b/_plate.trnspec.md"),
        "# b\n## Permissions\n- Only: none\n## Includes\n- `a`\n",
    )
    .expect("write b");

    let err = load_plate("a", &tmp.join("specs"), &tmp).expect_err("must reject cycle");
    assert!(
        err.contains("cyclic plate include"),
        "expected cycle error, got: {err}"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn telemetry_sim_uses_full_std_plate_and_is_bit_deterministic_for_same_seed() {
    let root = repo_root();
    let spec_src = fs::read_to_string(root.join("specs/telemetry_sim.trnspec.md")).expect("spec");
    let mod_src = fs::read_to_string(root.join("examples/telemetry_sim.trn")).expect("module");
    let spec = parse_spec(&spec_src).expect("parse spec");
    let module = parse_module(&mod_src).expect("parse module");
    let cfg = repo_verify_cfg();

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "telemetry_sim verify failed: {report:#?}");
    assert_eq!(report.scenarios_passed, 4);

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link telemetry");
    let wasm = emit_wasm(&linked.module).expect("emit telemetry wasm");

    let cfg42 = RunConfig {
        seed: 42,
        ..RunConfig::default()
    };
    let run_a = run_wasm(&wasm, "run_sim", &[5], &cfg42).expect("run 42 a");
    let run_b = run_wasm(&wasm, "run_sim", &[5], &cfg42).expect("run 42 b");
    assert_eq!(run_a.stdout, run_b.stdout);
    assert_eq!(run_a.return_value.as_deref(), Some("5"));
    assert_eq!(run_a.return_value, run_b.return_value);
    assert!(
        run_a.stdout.contains("--- telemetry_sim ---"),
        "expected telemetry stdout header, got: {}",
        run_a.stdout
    );
    assert!(
        run_a.stdout.contains("samples=5"),
        "expected samples=5, got: {}",
        run_a.stdout
    );
    assert!(
        run_a.stdout.contains("elapsed_ms=10"),
        "expected elapsed_ms=10, got: {}",
        run_a.stdout
    );

    let cfg99 = RunConfig {
        seed: 99,
        ..RunConfig::default()
    };
    let run_c = run_wasm(&wasm, "run_sim", &[5], &cfg99).expect("run 99");
    assert_ne!(
        run_a.stdout, run_c.stdout,
        "different seeds should produce distinct deterministic telemetry logs"
    );
}

#[test]
fn transitive_plate_dep_resolves_std_io_to_std_core_automatically() {
    let cfg = repo_verify_cfg();
    let spec = parse_spec(
        "# io_only\n\
         ## Permissions\n\
         - Only: alloc, io\n\
         ## Dependencies\n\
         - `std/io` (allow: alloc, io)\n\
         ## `greet(n: int) -> int`\n",
    )
    .expect("parse spec");
    let module = parse_module(
        "(module io_only
           (fn greet (params (val n i64)) (eff alloc io) (ret i64)
             (body
               (let _ (call std/io/console::println_i64 n))
               (ret n))))",
    )
    .expect("parse module");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link io_only");
    assert!(
        linked
            .imported_functions
            .iter()
            .any(|f| f == "std/core/fmt::write_i64"),
        "expected transitive dependency std/core/fmt::write_i64, got: {:?}",
        linked.imported_functions
    );

    let wasm = emit_wasm(&linked.module).expect("emit wasm");
    let res = run_wasm(&wasm, "greet", &[-42], &RunConfig::default()).expect("run greet");
    assert_eq!(res.return_value.as_deref(), Some("-42"));
    assert_eq!(res.stdout, "-42\n");

    // Root module must NOT be able to make phantom direct calls to undeclared transitive `std/core`.
    let phantom_mod = parse_module(
        "(module io_only
           (fn greet (params (val n i64)) (eff alloc io) (ret i64)
             (body
               (ret (call std/core/fmt::i64_decimal_len n)))))",
    )
    .expect("parse phantom");
    let err = resolve_and_link(&spec, &phantom_mod, &cfg.plate_search_roots)
        .expect_err("must reject phantom direct call to undeclared transitive plate");
    assert!(
        err.iter().any(|f| f
            .message
            .contains("not provided by any declared dependency plate")),
        "expected undeclared dependency error, got: {err:#?}"
    );
}

#[test]
fn links_and_executes_std_alloc_result_enums_across_plates() {
    let cfg = repo_verify_cfg();
    let spec = parse_spec(
        "# div_client\n\
         ## Permissions\n\
         - Only: alloc\n\
         ## Dependencies\n\
         - `std/alloc` (allow: alloc)\n\
         ## `safe_ratio(a: int, b: int, fallback: int) -> int`\n",
    )
    .expect("parse spec");
    let module = parse_module(
        "(module div_client
           (fn safe_ratio (params (val a i64) (val b i64) (val fallback i64)) (eff alloc) (ret i64)
             (body
               (let r (call std/alloc/result::checked_div a b))
               (ret (call std/alloc/result::result_unwrap_or r fallback)))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "div_client verify failed: {report:#?}");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit");
    let ok = run_wasm(&wasm, "safe_ratio", &[42, 6, -1], &RunConfig::default()).expect("ok");
    assert_eq!(ok.return_value.as_deref(), Some("7"));
    let fb = run_wasm(&wasm, "safe_ratio", &[42, 0, -99], &RunConfig::default()).expect("fb");
    assert_eq!(fb.return_value.as_deref(), Some("-99"));
}

#[test]
fn links_and_executes_std_parse_and_heap_across_plates() {
    let cfg = repo_verify_cfg();
    let spec = parse_spec(
        r#"
# parse_heap_client

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## `schedule_from_text(src: bytes) -> buf`

### Examples
| src | returns |
| --- | --- |
| "30 10 20 10" | [1, 3, 2, 0] |
"#,
    )
    .expect("parse spec");

    let module = parse_module(
        r"(module parse_heap_client
          (fn schedule_from_text
            (params (ref src bytes))
            (eff alloc)
            (ret buf)
            (body
              (let ks (alloc 4))
              (let vs (alloc 4))
              (let_mut pos 0)
              (let_mut idx 0)
              (while
                (inv (and (ge pos 0) (le pos (len src)) (ge idx 0) (le idx 4)))
                (lt idx 4)
                (set pos (call std/core/parse::skip_ws src pos))
                (let k (call std/core/parse::parse_i64_at src pos 0))
                (store ks idx k)
                (store vs idx idx)
                (let end (call std/core/parse::parse_i64_end src pos))
                (if (ge end 0) (then (set pos end)))
                (set idx (add idx 1)))
              (ret (call std/alloc/heap::heap_drain_order ks vs)))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(
        report.passed,
        "cross-plate parse+heap verification failed: {report:#?}"
    );
    assert_eq!(report.scenarios_passed, 1);
}
