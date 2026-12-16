//! Integration tests for Terrane **Plates** (`_plate.trn.md`), capability attenuation,
//! BLAKE3 Merkle hash pinning, call-graph tree-shaking, and the `std` meta-plate.

use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    VerifyConfig, load_plate, parse_spec, resolve_and_link, verify_directory,
    verify_module_against_spec,
};
use terrane::wasm::{
    OutputKind, RunConfig, emit_wasm, parse_module, run_wasm, run_wasm_with_bytes,
};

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
        plate_search_roots: vec![root.join("plates")],
        ..VerifyConfig::default()
    }
}

#[test]
fn std_meta_plate_loads_verifies_and_has_deterministic_merkle_root() {
    let root = repo_root();
    let plate1 = load_plate("std", &root.join("plates")).expect("load std plate");
    let plate2 = load_plate("std", &root.join("plates")).expect("reload std plate");
    assert_eq!(plate1.name, "std");
    assert_eq!(
        plate1.includes,
        vec![
            "std/core",
            "std/alloc",
            "std/json",
            "std/io",
            "std/time",
            "std/rand",
            "std/async",
            "std/fs",
            "std/http",
            "std/db",
            "std/net",
            "std/sim"
        ]
    );
    assert_eq!(plate1.members.len(), 38);
    assert_eq!(plate1.merkle_hash, plate2.merkle_hash);
    assert_eq!(plate1.merkle_hash.len(), 64);

    let report = verify_directory(
        &root.join("plates/std"),
        &root.join("plates/std"),
        &repo_verify_cfg(),
    )
    .expect("verify specs/std");
    assert!(report.passed, "std plate verification failed: {report:#?}");
    assert_eq!(report.specs_checked, 38);
    assert!(report.policies_loaded >= 12);
}

#[test]
fn std_demo_links_tree_shakes_proves_modularly_and_executes() {
    let root = repo_root();
    let spec_src = fs::read_to_string(root.join("plates/examples/std_demo.trn.md")).expect("spec");
    let mod_src =
        fs::read_to_string(root.join("plates/examples/.trn/std_demo.trn")).expect("module");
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

    // Importing `std` with `allow: pure` permits pure `std/core/hash::mix53`!
    let ok_spec = parse_spec(
        "# pure_consumer
## Permissions
- Only: pure
## Dependencies
- `std` (allow: pure)
## Behavior
### `h(x: int) -> int`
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

    // Same `std` import with `allow: pure` MUST reject calling `std/alloc/leb128::encode_uleb`!
    let bad_spec = parse_spec(
        "# sneaky_consumer
## Permissions
- Only: `alloc`
## Dependencies
- `std` (allow: pure)
## Behavior
### `f(v: int) -> int`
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
    let std_plate = load_plate("std", &root.join("plates")).expect("load std");
    let good_prefix = &std_plate.merkle_hash[..12];

    let mod_ir = parse_module(
        "(module pinned
           (fn h (params (val x i64)) (eff) (ret i64)
             (body (ret (call std/core/hash::mix53 x)))))",
    )
    .expect("parse");

    let good_spec = parse_spec(&format!(
        "# pinned\n## Permissions\n- Only: pure\n## Dependencies\n- `std` (`blake3:{good_prefix}`, allow: pure)\n## Behavior\n### `h(x: int) -> int`\n"
    ))
    .expect("good spec");
    assert!(verify_module_against_spec(&good_spec, &mod_ir, &cfg).passed);

    let bad_spec = parse_spec(
        "# pinned\n## Permissions\n- Only: pure\n## Dependencies\n- `std` (`blake3:deadbeef0000`, allow: pure)\n## Behavior\n### `h(x: int) -> int`\n",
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
        tmp.join("specs/a/_plate.trn.md"),
        "# a\n## Permissions\n- Only: pure\n## Includes\n- `b`\n",
    )
    .expect("write a");
    fs::write(
        tmp.join("specs/b/_plate.trn.md"),
        "# b\n## Permissions\n- Only: pure\n## Includes\n- `a`\n",
    )
    .expect("write b");

    let err = load_plate("a", &tmp.join("specs")).expect_err("must reject cycle");
    assert!(
        err.contains("cyclic plate include"),
        "expected cycle error, got: {err}"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn standalone_root_plate_loads_and_verifies_without_plates_wrapper() {
    let tmp = std::env::temp_dir().join(format!("terrane_standalone_plate_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join(".trn")).expect("mkdir .trn");
    fs::write(
        tmp.join("_plate.trn.md"),
        "# solo\n## Permissions\n- Only: pure\n",
    )
    .expect("write manifest");
    fs::write(
        tmp.join("math.trn.md"),
        "# solo/math\n## Permissions\n- Only: pure\n## Behavior\n### `inc(x: int) -> int`\n- Returns `result == x + 1`\n",
    )
    .expect("write spec");
    fs::write(
        tmp.join(".trn/math.trn"),
        "(module solo/math (fn inc (params (val x i64)) (eff) (ens (eq result (add x 1))) (ret i64) (body (ret (add x 1)))))",
    )
    .expect("write trn");

    let plate = load_plate("solo", &tmp).expect("load standalone root plate");
    assert_eq!(plate.name, "solo");
    assert!(plate.members.contains_key("solo/math"));

    let cfg = VerifyConfig {
        plate_search_roots: vec![tmp.clone()],
        ..VerifyConfig::default()
    };
    let report = verify_directory(&tmp, &tmp, &cfg).expect("verify standalone root plate");
    let _ = fs::remove_dir_all(&tmp);
    assert!(
        report.passed,
        "expected standalone plate to pass: {report:#?}"
    );
    assert_eq!(report.specs_checked, 1);
    assert_eq!(report.policies_loaded, 1);
}

#[test]
fn telemetry_sim_uses_full_std_plate_and_is_bit_deterministic_for_same_seed() {
    let root = repo_root();
    let spec_src =
        fs::read_to_string(root.join("plates/examples/telemetry_sim.trn.md")).expect("spec");
    let mod_src =
        fs::read_to_string(root.join("plates/examples/.trn/telemetry_sim.trn")).expect("module");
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
         ## Behavior\n\
         ### `greet(n: int) -> int`\n",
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
         ## Behavior\n\
         ### `safe_ratio(a: int, b: int, fallback: int) -> int`\n",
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

## Behavior

### `schedule_from_text(src: bytes) -> buf`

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

#[test]
fn enforces_spec_driven_visibility_for_private_helpers_and_wasm_exports() {
    let cfg = repo_verify_cfg();

    // 1. Direct call to a private helper in a dependency module (`std/alloc/map::hash_key`)
    //    must fail even when the consumer also calls a public function (`map_insert`) that
    //    legitimately invokes that helper internally.
    let sneaky_spec = parse_spec(
        r"
# sneaky_client

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Behavior

### `poke(k: int) -> int`
",
    )
    .expect("parse sneaky spec");

    let sneaky_module = parse_module(
        r"(module sneaky_client
          (fn poke
            (params (val k i64))
            (eff alloc)
            (ret i64)
            (body
              (let m (call std/alloc/map::map_new 8))
              (let _ok (call std/alloc/map::map_insert m k 1))
              (ret (call std/alloc/map::hash_key k)))))",
    )
    .expect("parse sneaky module");

    let sneaky_err = resolve_and_link(&sneaky_spec, &sneaky_module, &cfg.plate_search_roots)
        .expect_err("expected private helper call to fail visibility check");
    assert!(
        sneaky_err
            .iter()
            .any(|f| f.message.contains("visibility violation") && f.message.contains("hash_key")),
        "expected visibility violation for hash_key, got: {sneaky_err:#?}"
    );

    // 2. Legitimate consumer calling public `std/alloc/map` APIs + its own private helper:
    //    links cleanly, verifies, and emits ONLY `.trn.md`-listed functions into Wasm exports.
    let good_spec = parse_spec(
        r"
# clean_client

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Behavior

### `roundtrip(k: int, v: int) -> int`

| k | v | returns |
| --- | --- | --- |
| 7 | 42 | 43 |
",
    )
    .expect("parse good spec");

    let good_module = parse_module(
        r"(module clean_client
          (fn add_one_private
            (params (val x i64))
            (eff)
            (ret i64)
            (body (ret (add x 1))))
          (fn roundtrip
            (params (val k i64) (val v i64))
            (eff alloc)
            (ret i64)
            (body
              (let m (call std/alloc/map::map_new 8))
              (let _ok (call std/alloc/map::map_insert m k v))
              (let got (call std/alloc/map::map_get_or m k 0))
              (ret (call add_one_private got)))))",
    )
    .expect("parse good module");

    let rep = verify_module_against_spec(&good_spec, &good_module, &cfg);
    assert!(rep.passed, "expected clean_client to verify: {rep:#?}");

    let linked =
        resolve_and_link(&good_spec, &good_module, &cfg.plate_search_roots).expect("link clean");
    let allow: std::collections::BTreeSet<String> =
        good_spec.exports.iter().map(|e| e.name.clone()).collect();
    let wasm = terrane::wasm::emit_wasm_with_exports(&linked.module, Some(&allow))
        .expect("emit filtered wasm");

    // Public function executes cleanly while private helper and linked std functions are not exported.
    let res = run_wasm(&wasm, "roundtrip", &[7, 42], &RunConfig::default()).expect("run public");
    assert_eq!(res.return_value.as_deref(), Some("43"));
    assert!(
        run_wasm(&wasm, "add_one_private", &[5], &RunConfig::default()).is_err(),
        "private helper must not be exported in Wasm"
    );
    assert!(
        run_wasm(&wasm, "std/alloc/map::map_new", &[8], &RunConfig::default()).is_err(),
        "linked dependency functions must not be exported in Wasm"
    );

    // ULEB32 length-prefixed allowlist framing must resist newline delimiter injection.
    let mut injected = std::collections::BTreeSet::new();
    injected.insert("roundtrip\nadd_one_private".to_owned());
    let injected_wasm = terrane::wasm::emit_wasm_with_exports(&linked.module, Some(&injected))
        .expect("emit with newline allowlist");
    assert!(run_wasm(&injected_wasm, "roundtrip", &[7, 42], &RunConfig::default()).is_err());
    assert!(
        run_wasm(
            &injected_wasm,
            "add_one_private",
            &[5],
            &RunConfig::default()
        )
        .is_err()
    );
}

#[test]
fn links_and_executes_std_fs_with_virtual_simfs_and_capability_attenuation() {
    let cfg = repo_verify_cfg();
    let spec = parse_spec(
        "# config_sync\n\
         ## Permissions\n\
         - Only: alloc, fs\n\
         ## Dependencies\n\
         - `std` (allow: alloc, fs)\n\
         ## Behavior\n\
         ### `sync_config(path: bytes, entry: bytes) -> bytes`\n\
         - Returns `len(result) >= 0`\n",
    )
    .expect("parse spec");
    let module = parse_module(
        "(module config_sync
           (fn sync_config
             (params (ref path bytes) (ref entry bytes))
             (eff alloc fs)
             (ens (ge (len result) 0))
             (ret bytes)
             (body
               (let _ok (call std/fs/file::append_line path entry))
               (let _cp (call std/fs/file::copy_file path \"backup.log\"))
               (ret (call std/fs/file::read_or_default \"backup.log\" \"empty\")))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "config_sync verify failed: {report:#?}");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit wasm");

    // Pre-populated virtual SimFs: appends a line, copies to backup.log, and returns updated contents.
    let mut run_cfg = RunConfig::default();
    run_cfg
        .fs_files
        .insert("app.log".to_owned(), b"init\n".to_vec());
    let run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked.module,
        "sync_config",
        &[
            terrane::wasm::TypedVal::Bytes(b"app.log".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"ready".to_vec()),
        ],
        &run_cfg,
    )
    .expect("run sync_config");
    assert_eq!(
        run.return_val,
        terrane::wasm::TypedVal::Bytes(b"init\nready\n".to_vec())
    );
    assert_eq!(
        run.fs_files.get("backup.log").map(Vec::as_slice),
        Some(&b"init\nready\n"[..])
    );
    assert!(run.fs_reads >= 2);
    assert!(run.fs_writes >= 2);

    // Read-only virtual SimFs deterministically blocks writes & returns fallback.
    let ro_cfg = RunConfig {
        fs_read_only: true,
        ..RunConfig::default()
    };
    let ro_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked.module,
        "sync_config",
        &[
            terrane::wasm::TypedVal::Bytes(b"app.log".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"blocked".to_vec()),
        ],
        &ro_cfg,
    )
    .expect("run read-only");
    assert_eq!(
        ro_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"empty".to_vec())
    );
    assert_eq!(ro_run.fs_writes, 0);

    // Static capability attenuation: `- std (allow: alloc)` MUST reject calling `std/fs/file`.
    let denied_spec = parse_spec(
        "# no_fs_client\n\
         ## Permissions\n\
         - Only: alloc\n\
         ## Dependencies\n\
         - `std` (allow: alloc)\n\
         ## Behavior\n\
         ### `sync_config(path: bytes, entry: bytes) -> bytes`\n",
    )
    .expect("parse denied spec");
    let denied_rep = verify_module_against_spec(&denied_spec, &module, &cfg);
    assert!(
        !denied_rep.passed,
        "attenuated allow: alloc must block std/fs"
    );
    assert!(
        denied_rep
            .failures
            .iter()
            .any(|f| f.message.contains("capability attenuation")),
        "expected capability attenuation failure, got: {denied_rep:#?}"
    );
}

fn assert_attenuation_blocks(
    spec_text: &str,
    module: &terrane::ir::Module,
    cfg: &VerifyConfig,
    label: &str,
) {
    let denied_spec = parse_spec(spec_text).expect("parse denied spec");
    let denied_rep = verify_module_against_spec(&denied_spec, module, cfg);
    assert!(
        !denied_rep.passed,
        "attenuated allow: alloc must block {label}"
    );
    assert!(
        denied_rep
            .failures
            .iter()
            .any(|f| f.message.contains("capability attenuation")),
        "expected capability attenuation failure for {label}, got: {denied_rep:#?}"
    );
}

fn build_quote_fetcher_fixture(
    cfg: &VerifyConfig,
) -> (terrane::ir::Module, terrane::ir::Module, Vec<u8>, RunConfig) {
    let spec_text = "# quote_fetcher\n\
         ## Permissions\n\
         - Only: alloc, async, http\n\
         ## Dependencies\n\
         - `std` (allow: alloc, async, http)\n\
         ## Behavior\n\
         ### `fetch_fastest(primary: bytes, backup: bytes) -> bytes`\n\
         - Returns `len(result) >= 0`\n\
         ### `fetch_safe(url: bytes) -> bytes`\n\
         - Returns `len(result) >= 0`\n\
         ### `submit_order(url: bytes, body: bytes) -> int`\n";
    let spec = parse_spec(spec_text).expect("parse spec");
    let wit = terrane::spec::export_wit(&spec);
    assert!(wit.contains("import http-get: func(url: list<u8>) -> list<u8>;"));
    assert!(wit.contains("import http-post: func(url: list<u8>, body: list<u8>) -> list<u8>;"));
    assert!(wit.contains("import http-last-status: func() -> s64;"));

    let module = parse_module(
        "(module quote_fetcher
           (fn fetch_fastest
             (params (ref primary bytes) (ref backup bytes))
             (eff async http)
             (ens (ge (len result) 0))
             (ret bytes)
             (body
               (ret (call std/http/client::race_get primary backup))))
           (fn fetch_safe
             (params (ref url bytes))
             (eff alloc http)
             (ens (ge (len result) 0))
             (ret bytes)
             (body
               (ret (call std/http/client::get_or_default url \"fallback\"))))
           (fn submit_order
             (params (ref url bytes) (ref body bytes))
             (eff http)
             (ret i64)
             (body
               (let _resp (call std/http/client::post url body))
               (ret (call std/http/client::last_status)))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, cfg);
    assert!(report.passed, "quote_fetcher verify failed: {report:#?}");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit wasm");

    let mut run_cfg = RunConfig::default();
    run_cfg
        .http_allowed_hosts
        .insert("api.primary.test".to_owned());
    run_cfg
        .http_allowed_hosts
        .insert("api.backup.test".to_owned());
    run_cfg.http_routes.insert(
        "GET https://api.primary.test/quote".to_owned(),
        terrane::wasm::SimHttpResponse::ok(b"primary-100".to_vec()).with_latency(120),
    );
    run_cfg.http_routes.insert(
        "GET https://api.backup.test/quote".to_owned(),
        terrane::wasm::SimHttpResponse::ok(b"backup-99".to_vec()).with_latency(15),
    );
    run_cfg.http_routes.insert(
        "POST https://api.primary.test/orders".to_owned(),
        terrane::wasm::SimHttpResponse::with_status(201, b"created".to_vec()),
    );
    (module, linked.module, wasm, run_cfg)
}

#[test]
fn links_and_executes_std_http_with_virtual_simhttp_racing_confinement_and_attenuation() {
    let cfg = repo_verify_cfg();
    let (module, linked_mod, wasm, run_cfg) = build_quote_fetcher_fixture(&cfg);

    // 1. Virtual latency racing: backup (15ms) deterministically beats primary (120ms).
    let race_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked_mod,
        "fetch_fastest",
        &[
            terrane::wasm::TypedVal::Bytes(b"https://api.primary.test/quote".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"https://api.backup.test/quote".to_vec()),
        ],
        &run_cfg,
    )
    .expect("run race");
    assert_eq!(
        race_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"backup-99".to_vec())
    );
    assert_eq!(race_run.http_requests, 2);
    assert_eq!(race_run.http_blocked, 0);

    // 2. Host allowlist confinement blocks unlisted hosts with 403 -> fallback.
    let blocked_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked_mod,
        "fetch_safe",
        &[terrane::wasm::TypedVal::Bytes(
            b"https://evil.invalid/steal".to_vec(),
        )],
        &run_cfg,
    )
    .expect("run blocked host");
    assert_eq!(
        blocked_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"fallback".to_vec())
    );
    assert_eq!(blocked_run.http_blocked, 1);

    // 3. POST succeeds with 201 normally, returns 405 when http_read_only = true, and 503 offline.
    let order_args = [
        terrane::wasm::TypedVal::Bytes(b"https://api.primary.test/orders".to_vec()),
        terrane::wasm::TypedVal::Bytes(b"{\"qty\":1}".to_vec()),
    ];
    let post_ok =
        terrane::wasm::run_wasm_typed(&wasm, &linked_mod, "submit_order", &order_args, &run_cfg)
            .expect("post ok");
    assert_eq!(post_ok.return_val, terrane::wasm::TypedVal::I64(201));

    let ro_cfg = RunConfig {
        http_read_only: true,
        ..run_cfg.clone()
    };
    let post_ro =
        terrane::wasm::run_wasm_typed(&wasm, &linked_mod, "submit_order", &order_args, &ro_cfg)
            .expect("post ro");
    assert_eq!(post_ro.return_val, terrane::wasm::TypedVal::I64(405));
    assert_eq!(post_ro.http_blocked, 1);

    let offline_cfg = RunConfig {
        http_offline: true,
        ..run_cfg
    };
    let offline_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked_mod,
        "fetch_safe",
        &[terrane::wasm::TypedVal::Bytes(
            b"https://api.primary.test/quote".to_vec(),
        )],
        &offline_cfg,
    )
    .expect("offline run");
    assert_eq!(
        offline_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"fallback".to_vec())
    );
    assert_eq!(offline_run.http_blocked, 1);

    // 4. Static capability attenuation: `- std (allow: alloc)` MUST reject calling `std/http/client`.
    assert_attenuation_blocks(
        "# no_http_client\n## Permissions\n- Only: alloc\n## Dependencies\n- `std` (allow: alloc)\n## Behavior\n### `fetch_safe(url: bytes) -> bytes`\n",
        &module,
        &cfg,
        "std/http",
    );
}

#[test]
fn links_and_executes_std_db_with_virtual_simdb_prefix_confinement_cas_and_attenuation() {
    let cfg = repo_verify_cfg();
    let spec_text = "# tenant_ledger\n\
         ## Permissions\n\
         - Only: alloc, db\n\
         ## Dependencies\n\
         - `std` (allow: alloc, db)\n\
         ## Behavior\n\
         ### `upsert_and_swap(key: bytes, init_v: bytes, next_v: bytes) -> bytes`\n\
         - Returns `len(result) >= 0`\n";
    let spec = parse_spec(spec_text).expect("parse spec");
    let wit = terrane::spec::export_wit(&spec);
    assert!(wit.contains("import db-has: func(key: list<u8>) -> bool;"));
    assert!(wit.contains("import db-get: func(key: list<u8>) -> list<u8>;"));
    assert!(wit.contains("import db-put: func(key: list<u8>, value: list<u8>) -> bool;"));
    assert!(wit.contains("import db-delete: func(key: list<u8>) -> bool;"));

    let module = parse_module(
        "(module tenant_ledger
           (fn upsert_and_swap
             (params (ref key bytes) (ref init_v bytes) (ref next_v bytes))
             (eff alloc db)
             (ens (ge (len result) 0))
             (ret bytes)
             (body
               (let _ins (call std/db/store::put_if_absent key init_v))
               (let _swapped (call std/db/store::compare_and_swap key init_v next_v))
               (ret (call std/db/store::get_or_default key \"denied\")))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "tenant_ledger verify failed: {report:#?}");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit wasm");

    let mut run_cfg = RunConfig::default();
    run_cfg.db_allowed_prefixes.insert("tenant_a:".to_owned());
    let ok_args = [
        terrane::wasm::TypedVal::Bytes(b"tenant_a:balance".to_vec()),
        terrane::wasm::TypedVal::Bytes(b"100".to_vec()),
        terrane::wasm::TypedVal::Bytes(b"250".to_vec()),
    ];
    let ok_run =
        terrane::wasm::run_wasm_typed(&wasm, &linked.module, "upsert_and_swap", &ok_args, &run_cfg)
            .expect("run allowed prefix");
    assert_eq!(
        ok_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"250".to_vec())
    );
    assert_eq!(
        ok_run.db_entries.get("tenant_a:balance").map(Vec::as_slice),
        Some(&b"250"[..])
    );
    assert_eq!(ok_run.db_writes, 2);
    assert_eq!(ok_run.db_blocked, 0);

    // Cross-tenant key and offline DST fault are deterministically blocked.
    let cross_args = [
        terrane::wasm::TypedVal::Bytes(b"tenant_b:balance".to_vec()),
        terrane::wasm::TypedVal::Bytes(b"100".to_vec()),
        terrane::wasm::TypedVal::Bytes(b"999".to_vec()),
    ];
    let cross_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked.module,
        "upsert_and_swap",
        &cross_args,
        &run_cfg,
    )
    .expect("run blocked prefix");
    assert_eq!(
        cross_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"denied".to_vec())
    );
    assert_eq!(cross_run.db_writes, 0);
    assert!(cross_run.db_blocked >= 3);

    let offline_cfg = RunConfig {
        db_offline: true,
        ..run_cfg
    };
    let offline_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked.module,
        "upsert_and_swap",
        &ok_args,
        &offline_cfg,
    )
    .expect("run offline db");
    assert_eq!(
        offline_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"denied".to_vec())
    );
    assert_eq!(offline_run.db_writes, 0);
    assert!(offline_run.db_blocked >= 3);

    assert_attenuation_blocks(
        "# no_db_client\n## Permissions\n- Only: alloc\n## Dependencies\n- `std` (allow: alloc)\n## Behavior\n### `upsert_and_swap(key: bytes, init_v: bytes, next_v: bytes) -> bytes`\n",
        &module,
        &cfg,
        "std/db",
    );
}

#[test]
fn links_and_executes_std_async_stream_with_backpressure_pipe_and_wit() {
    let cfg = repo_verify_cfg();
    let spec_text = "# stream_pipeline\n\
         ## Permissions\n\
         - Only: alloc, async\n\
         ## Dependencies\n\
         - `std` (allow: alloc, async)\n\
         ## Behavior\n\
         ### `pump_bounded(first: bytes, second: bytes, third: bytes) -> bytes`\n\
         - Returns `len(result) >= 0`\n";
    let spec = parse_spec(spec_text).expect("parse spec");
    let wit = terrane::spec::export_wit(&spec);
    assert!(wit.contains("WASI 0.3 structured async & stream<list<u8>> ABI enabled"));
    assert!(wit.contains("import chan-new: func(cap: s64) -> s64;"));
    assert!(wit.contains("import chan-send: func(ch: s64, chunk: list<u8>) -> bool;"));
    assert!(wit.contains("import chan-recv: func(ch: s64) -> list<u8>;"));

    let module = parse_module(
        "(module stream_pipeline
           (fn pump_bounded
             (params (ref first bytes) (ref second bytes) (ref third bytes))
             (eff alloc async)
             (ens (ge (len result) 0))
             (ret bytes)
             (body
               (let src (call std/async/stream::open 2))
               (let dst (call std/async/stream::open 2))
               (let _s1 (call std/async/stream::send src first))
               (let _s2 (call std/async/stream::send src second))
               ; 3rd send into cap=2 channel hits backpressure and returns false!
               (let _bp (call std/async/stream::send_with_backpressure src third 2 5))
               (do (call std/async/stream::close src))
               (let moved (call std/async/stream::pipe_n src dst 4))
               (if (or (ne moved 2) (not (call std/async/stream::is_drained src)))
                 (then (ret \"bad-pipe\")))
               (let _head (call std/async/stream::recv dst))
               (ret (call std/async/stream::recv dst)))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "stream_pipeline verify failed: {report:#?}");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit wasm");
    let run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked.module,
        "pump_bounded",
        &[
            terrane::wasm::TypedVal::Bytes(b"chunk-1".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"chunk-2".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"chunk-3-dropped".to_vec()),
        ],
        &RunConfig::default(),
    )
    .expect("run pump_bounded");
    assert_eq!(
        run.return_val,
        terrane::wasm::TypedVal::Bytes(b"chunk-2".to_vec())
    );
    assert_eq!(run.chan_sends, 4);
    assert_eq!(run.chan_recvs, 4);
    assert_eq!(run.chan_backpressure, 2);

    assert_attenuation_blocks(
        "# no_async_stream\n## Permissions\n- Only: alloc\n## Dependencies\n- `std` (allow: alloc)\n## Behavior\n### `pump_bounded(first: bytes, second: bytes, third: bytes) -> bytes`\n",
        &module,
        &cfg,
        "std/async",
    );
}

fn build_rpc_client_fixture(
    cfg: &VerifyConfig,
) -> (terrane::ir::Module, terrane::ir::Module, Vec<u8>, RunConfig) {
    let spec_text = "# rpc_client\n\
         ## Permissions\n\
         - Only: alloc, async, net\n\
         ## Dependencies\n\
         - `std` (allow: alloc, async, net)\n\
         ## Behavior\n\
         ### `ping_retry(addr: bytes, payload: bytes) -> bytes`\n\
         - Returns `len(result) >= 0`\n\
         ### `fastest_peer(a: bytes, b: bytes) -> int`\n";
    let spec = parse_spec(spec_text).expect("parse spec");
    let wit = terrane::spec::export_wit(&spec);
    assert!(wit.contains("import net-connect: func(addr: list<u8>) -> s64;"));
    assert!(wit.contains("import net-send: func(sock: s64, data: list<u8>) -> bool;"));
    assert!(wit.contains("import net-recv: func(sock: s64) -> list<u8>;"));

    let module = parse_module(
        "(module rpc_client
           (fn ping_retry
             (params (ref addr bytes) (ref payload bytes))
             (eff alloc async net)
             (ens (ge (len result) 0))
             (ret bytes)
             (body
               (let sock (call std/net/socket::connect addr))
               (if (lt sock 0)
                 (then (ret \"blocked\")))
               (if (not (call std/net/socket::send_with_retry sock payload 3 10))
                 (then
                   (do (call std/net/socket::close sock))
                   (ret \"dropped\")))
               (let reply (call std/net/socket::recv sock))
               (do (call std/net/socket::close sock))
               (ret reply)))
           (fn fastest_peer
             (params (ref a bytes) (ref b bytes))
             (eff async net)
             (ret i64)
             (body
               (ret (call std/net/socket::race_connect a b)))))",
    )
    .expect("parse module");

    let report = verify_module_against_spec(&spec, &module, cfg);
    assert!(report.passed, "rpc_client verify failed: {report:#?}");

    let linked = resolve_and_link(&spec, &module, &cfg.plate_search_roots).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit wasm");

    let mut run_cfg = RunConfig::default();
    run_cfg
        .net_allowed_addrs
        .insert("rpc.internal:9000".to_owned());
    run_cfg
        .net_allowed_addrs
        .insert("fast.internal:9000".to_owned());
    run_cfg.net_peers.insert(
        "rpc.internal:9000".to_owned(),
        terrane::wasm::SimNetPeer::with_replies(vec![b"PONG-OK".to_vec()]).with_latency(80),
    );
    run_cfg.net_peers.insert(
        "fast.internal:9000".to_owned(),
        terrane::wasm::SimNetPeer::echo().with_latency(10),
    );
    (module, linked.module, wasm, run_cfg)
}

#[test]
fn links_and_executes_std_net_with_simnet_drops_racing_confinement_and_attenuation() {
    let cfg = repo_verify_cfg();
    let (module, linked_mod, wasm, run_cfg) = build_rpc_client_fixture(&cfg);

    let ping_args = [
        terrane::wasm::TypedVal::Bytes(b"rpc.internal:9000".to_vec()),
        terrane::wasm::TypedVal::Bytes(b"PING".to_vec()),
    ];
    let ok_run =
        terrane::wasm::run_wasm_typed(&wasm, &linked_mod, "ping_retry", &ping_args, &run_cfg)
            .expect("run ping_retry");
    assert_eq!(
        ok_run.return_val,
        terrane::wasm::TypedVal::Bytes(b"PONG-OK".to_vec())
    );
    assert_eq!(ok_run.net_connects, 1);
    assert_eq!(ok_run.net_sends, 1);
    assert_eq!(ok_run.net_recvs, 1);

    // Structured async racing connects to both peers and returns the lower-latency handle.
    let race_run = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked_mod,
        "fastest_peer",
        &[
            terrane::wasm::TypedVal::Bytes(b"rpc.internal:9000".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"fast.internal:9000".to_vec()),
        ],
        &run_cfg,
    )
    .expect("run race_connect");
    assert!(matches!(race_run.return_val, terrane::wasm::TypedVal::I64(h) if h >= 0));
    assert_eq!(race_run.net_connects, 2);

    // Allowlist confinement blocks unlisted peer address.
    let blocked = terrane::wasm::run_wasm_typed(
        &wasm,
        &linked_mod,
        "ping_retry",
        &[
            terrane::wasm::TypedVal::Bytes(b"evil.invalid:443".to_vec()),
            terrane::wasm::TypedVal::Bytes(b"PING".to_vec()),
        ],
        &run_cfg,
    )
    .expect("run blocked");
    assert_eq!(
        blocked.return_val,
        terrane::wasm::TypedVal::Bytes(b"blocked".to_vec())
    );
    assert_eq!(blocked.net_blocked, 1);

    // Deterministic packet drop fault (`drop_every = 1`) exhausts retries cleanly.
    let mut drop_cfg = run_cfg;
    drop_cfg.net_peers.insert(
        "rpc.internal:9000".to_owned(),
        terrane::wasm::SimNetPeer::echo().with_drop_every(1),
    );
    let dropped =
        terrane::wasm::run_wasm_typed(&wasm, &linked_mod, "ping_retry", &ping_args, &drop_cfg)
            .expect("run drop");
    assert_eq!(
        dropped.return_val,
        terrane::wasm::TypedVal::Bytes(b"dropped".to_vec())
    );
    assert_eq!(dropped.net_drops, 3);

    // Static capability attenuation blocks std/net under allow: alloc.
    assert_attenuation_blocks(
        "# no_net_client\n## Permissions\n- Only: alloc\n## Dependencies\n- `std` (allow: alloc)\n## Behavior\n### `ping_retry(addr: bytes, payload: bytes) -> bytes`\n",
        &module,
        &cfg,
        "std/net",
    );
}

#[test]
fn links_and_executes_high_level_std_data_structures_together() {
    let spec_src = "# cli_router_demo
Composes `std/core/cursor`, `std/alloc/str_buf`, `std/alloc/deque`, `std/alloc/set`, and `std/alloc/str_map` under `allow: alloc`.

## Permissions
- Only: alloc

## Dependencies
- `std` (allow: alloc)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 100,000

## Behavior

### `route_and_format(cmd: bytes) -> bytes`
- Given `len(cmd) <= 64`

| cmd | returns |
| --- | --- |
| \"  check  \" | \"{\\\"cmd\\\":\\\"check\\\",\\\"id\\\":1,\\\"unique\\\":2,\\\"front\\\":10}\" |
| \"prove\" | \"{\\\"cmd\\\":\\\"prove\\\",\\\"id\\\":2,\\\"unique\\\":2,\\\"front\\\":10}\" |
| \"unknown\" | \"{\\\"cmd\\\":\\\"unknown\\\",\\\"id\\\":-1,\\\"unique\\\":2,\\\"front\\\":10}\" |
";
    let mod_src = "(module cli_router_demo
      (fn route_and_format
        (params (ref cmd bytes))
        (eff alloc)
        (req (le (len cmd) 64))
        (ret bytes)
        (body
          (let clen (len cmd))
          (let t0 (call std/core/cursor::trim_start cmd 0 clen))
          (let t1 (call std/core/cursor::trim_end cmd t0 clen))
          (let tlen (sub t1 t0))
          (let trimmed (alloc_bytes tlen))
          (copy_bytes trimmed 0 cmd t0 tlen)

          (let routes (call std/alloc/str_map::str_map_new 8))
          (let _r1 (call std/alloc/str_map::str_map_insert routes \"check\" 1))
          (let _r2 (call std/alloc/str_map::str_map_insert routes \"prove\" 2))
          (let id (call std/alloc/str_map::str_map_get_or routes trimmed -1))

          (let seen (call std/alloc/set::set_new 8))
          (let _s1 (call std/alloc/set::set_insert seen 1))
          (let _s2 (call std/alloc/set::set_insert seen 2))
          (let _s3 (call std/alloc/set::set_insert seen 1))
          (let uniq (call std/alloc/set::set_len seen))

          (let q (call std/alloc/deque::deque_new 8))
          (let _q1 (call std/alloc/deque::deque_push_back q 20))
          (let _q2 (call std/alloc/deque::deque_push_front q 10))
          (let front (call std/alloc/deque::deque_pop_front_or q -1))

          (let sb (call std/alloc/str_buf::str_buf_new 64))
          (let _b1 (call std/alloc/str_buf::str_buf_push_bytes sb \"{\\\"cmd\\\":\"))
          (let _b2 (call std/alloc/str_buf::str_buf_push_json_str sb trimmed))
          (let _b3 (call std/alloc/str_buf::str_buf_push_bytes sb \",\\\"id\\\":\"))
          (let _b4 (call std/alloc/str_buf::str_buf_push_i64 sb id))
          (let _b5 (call std/alloc/str_buf::str_buf_push_bytes sb \",\\\"unique\\\":\"))
          (let _b6 (call std/alloc/str_buf::str_buf_push_i64 sb uniq))
          (let _b7 (call std/alloc/str_buf::str_buf_push_bytes sb \",\\\"front\\\":\"))
          (let _b8 (call std/alloc/str_buf::str_buf_push_i64 sb front))
          (let _b9 (call std/alloc/str_buf::str_buf_push_u8 sb 125))
          (ret (call std/alloc/str_buf::str_buf_finish sb)))))";

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(mod_src).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &repo_verify_cfg());
    assert!(
        report.passed,
        "high-level std composition failed verification: {report:#?}"
    );
}

#[test]
fn std_alloc_blake3_matches_rust_blake3_across_multi_chunk_inputs() {
    let root = repo_root();
    let mod_src =
        fs::read_to_string(root.join("plates/std/alloc/.trn/blake3.trn")).expect("read blake3.trn");
    let module = parse_module(&mod_src).expect("parse blake3.trn");
    let wasm = emit_wasm(&module).expect("emit blake3 wasm");

    for &len in &[0usize, 1, 3, 63, 64, 65, 1023, 1024, 1025, 2048, 3000, 7777] {
        let input: Vec<u8> = (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect();
        let expected = blake3::hash(&input).to_hex().to_string();
        let cfg = RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        };
        let run = run_wasm_with_bytes(&wasm, "blake3_hex", &input, &[], OutputKind::Bytes, &cfg)
            .expect("run blake3_hex");
        let got = String::from_utf8(run.output_bytes.expect("hex bytes")).expect("utf8");
        assert_eq!(got, expected, "BLAKE3 mismatch for input length {len}");
    }
}

#[test]
fn self_hosted_plate_merkle_matches_rust_blake3_reference() {
    let root = repo_root();
    let plates_dir = root.join("plates");
    for plate_name in ["std", "cli", "greeter"] {
        let plate = load_plate(plate_name, &plates_dir).expect("load plate");
        let mut expected_merkle = blake3::Hasher::new();
        expected_merkle.update(b"terrane-plate-v1\n");
        expected_merkle.update(plate_name.as_bytes());
        expected_merkle.update(b"\n");
        for (ns, m) in &plate.members {
            let spec_raw = fs::read(&m.spec_path).expect("read spec");
            let expected_spec_hash = blake3::hash(&spec_raw).to_hex().to_string();
            assert_eq!(
                m.spec_hash, expected_spec_hash,
                "spec_hash mismatch for {ns}"
            );
            let canonical_ir = terrane::ir::format_module(&m.module);
            let expected_mod_hash = blake3::hash(canonical_ir.as_bytes()).to_hex().to_string();
            assert_eq!(
                m.module_hash, expected_mod_hash,
                "module_hash mismatch for {ns}"
            );
            expected_merkle.update(ns.as_bytes());
            expected_merkle.update(b":");
            expected_merkle.update(expected_spec_hash.as_bytes());
            expected_merkle.update(b":");
            expected_merkle.update(expected_mod_hash.as_bytes());
            expected_merkle.update(b"\n");
        }
        assert_eq!(
            plate.merkle_hash,
            expected_merkle.finalize().to_hex().to_string(),
            "Merkle root mismatch for plate '{plate_name}'"
        );
    }
}

#[test]
fn links_and_executes_btree_clock_cache_bitset_and_sort_together() {
    let cfg = repo_verify_cfg();
    let spec = parse_spec(
        r"# app/ds_combo

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 1,000,000

## Behavior

### `combo_check() -> int`

Composes `std/core/sort`, `std/alloc/bitset`, `std/alloc/clock_cache`, and `std/alloc/btree_map` across a single linked Plate module.

| returns |
| --- |
| 100 |
",
    )
    .expect("parse combo spec");

    let module = parse_module(
        "(module app/ds_combo
           (fn combo_check
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let arr (alloc 5))
               (store arr 0 40)
               (store arr 1 10)
               (store arr 2 50)
               (store arr 3 20)
               (store arr 4 30)
               (do (call std/core/sort::sort_i64 arr))
               (let idx30 (call std/core/sort::binary_search arr 30))
               (if (ne idx30 2) (then (ret 1)))

               (let_mut bs (call std/alloc/bitset::bitset_new 128))
               (let _s1 (call std/alloc/bitset::bitset_set bs 3))
               (let _s2 (call std/alloc/bitset::bitset_set bs 67))
               (if (ne (call std/alloc/bitset::bitset_count bs) 2) (then (ret 2)))
               (if (ne (call std/alloc/bitset::bitset_next_set bs 4) 67) (then (ret 3)))

               (let_mut cc (call std/alloc/clock_cache::clock_cache_new 3))
               (let _p0 (call std/alloc/clock_cache::clock_cache_put cc 1 100))
               (let _p1 (call std/alloc/clock_cache::clock_cache_put cc 2 200))
               (let _p2 (call std/alloc/clock_cache::clock_cache_put cc 3 300))
               ; Touch key 1 so it gets a CLOCK second chance
               (let v1 (call std/alloc/clock_cache::clock_cache_get_or cc 1 -1))
               (let _p3 (call std/alloc/clock_cache::clock_cache_put cc 4 400))
               (if (or (ne v1 100) (ne (call std/alloc/clock_cache::clock_cache_len cc) 3)) (then (ret 4)))

               (let_mut bt (call std/alloc/btree_map::btree_new 4))
               (let _b1 (call std/alloc/btree_map::btree_insert bt 50 5))
               (let _b2 (call std/alloc/btree_map::btree_insert bt 10 1))
               (let _b3 (call std/alloc/btree_map::btree_insert bt 30 3))
               (let out (alloc 4))
               (let rcnt (call std/alloc/btree_map::btree_range_keys bt 10 50 out))
               (if (or (ne rcnt 3) (ne (load out 0) 10) (ne (load out 1) 30) (ne (load out 2) 50))
                 (then (ret 5)))
               (if (not (call std/alloc/btree_map::btree_remove bt 30)) (then (ret 6)))
               (if (ne (call std/alloc/btree_map::btree_len bt) 2) (then (ret 7)))
               (ret 100))))",
    )
    .expect("parse combo module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "combo_check failed: {report:#?}");
    assert_eq!(report.scenarios_passed, 1);
}

#[test]
fn links_and_executes_std_async_concurrency_primitives_and_rejects_unlocked_access() {
    let cfg = repo_verify_cfg();
    let spec = parse_spec(
        r"# app/async_sync_combo

## Permissions
- Only: `alloc, async`

## Dependencies
- `std` (allow: `alloc, async`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 100,000

## Behavior

### `sync_combo() -> int`

Composes `watch`, `oneshot`, `once`, `ring_buf`, `semaphore`, and `mutex`/`rwlock` across one linked Plate module.

| returns |
| --- |
| 200 |
",
    )
    .expect("parse async sync combo spec");

    let module = parse_module(
        "(module app/async_sync_combo
           (fn sync_combo
             (params)
             (eff alloc async)
             (ret i64)
             (body
               (let_mut w (call std/async/watch::watch_new 10))
               (let_mut rx (call std/async/watch::watch_subscribe w))
               (let _w1 (call std/async/watch::watch_send w 25))
               (if (ne (call std/async/watch::watch_borrow w rx) 25) (then (ret 1)))

               (let_mut os (call std/async/oneshot::oneshot_new))
               (let _os1 (call std/async/oneshot::oneshot_send os 77))
               (if (ne (call std/async/oneshot::oneshot_try_recv_or os -1) 77) (then (ret 2)))

               (let_mut oc (call std/async/once::once_new))
               (let _oc1 (call std/async/once::once_set oc 55))
               (let _oc2 (call std/async/once::once_set oc 99))
               (if (ne (call std/async/once::once_get_or oc -1) 55) (then (ret 3)))

               (let_mut rb (call std/async/ring_buf::ring_new 4))
               (let _rb1 (call std/async/ring_buf::ring_try_push rb 11))
               (let _rb2 (call std/async/ring_buf::ring_try_push rb 22))
               (if (ne (call std/async/ring_buf::ring_try_pop_or rb -1) 11) (then (ret 4)))

               (let_mut sem (call std/async/semaphore::sem_new 3))
               (if (not (call std/async/semaphore::sem_try_acquire sem 2)) (then (ret 5)))
               (if (call std/async/semaphore::sem_try_acquire sem 2) (then (ret 6)))
               (let _rel (call std/async/semaphore::sem_release sem 2))

               (let_mut mtx (call std/async/mutex::mutex_new 40))
               (if (call std/async/mutex::mutex_try_lock mtx 1)
                 (then
                   (let v (call std/async/mutex::mutex_get_locked mtx 1))
                   (do (call std/async/mutex::mutex_set_locked mtx 1 (add v 2)))
                   (let _u (call std/async/mutex::mutex_unlock mtx 1))))
               (let_mut rw (call std/async/mutex::rwlock_new 9))
               (if (call std/async/mutex::rwlock_try_write rw 5)
                 (then
                   (do (call std/async/mutex::rwlock_write_val rw 5 200))
                   (let _wu (call std/async/mutex::rwlock_write_unlock rw 5))))
               (if (call std/async/mutex::rwlock_try_read rw)
                 (then
                   (let out (call std/async/mutex::rwlock_read_val rw))
                   (let _ru (call std/async/mutex::rwlock_read_unlock rw))
                   (ret out)))
               (ret 0))))",
    )
    .expect("parse async sync combo module");

    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(report.passed, "sync_combo failed: {report:#?}");
    assert_eq!(report.scenarios_passed, 1);

    // Negative check: calling `mutex_set_locked` without acquiring the mutex must fail Z3 proof!
    let bad_spec = parse_spec(
        r"# app/bad_lock

## Permissions
- Only: `alloc, async`

## Dependencies
- `std` (allow: `alloc, async`)

## Behavior

### `racy_write() -> int`
",
    )
    .expect("parse bad_lock spec");
    let bad_mod = parse_module(
        "(module app/bad_lock
           (fn racy_write
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let_mut mtx (call std/async/mutex::mutex_new 0))
               (do (call std/async/mutex::mutex_set_locked mtx 1 99))
               (ret 0))))",
    )
    .expect("parse bad_lock module");
    let bad_report = verify_module_against_spec(&bad_spec, &bad_mod, &cfg);
    assert!(!bad_report.passed, "unlocked mutex write must be rejected");
    assert!(
        bad_report.failures.iter().any(|f| f.stage == "proof"),
        "expected Z3 proof failure for unlocked mutex access, got: {:#?}",
        bad_report.failures
    );
}
