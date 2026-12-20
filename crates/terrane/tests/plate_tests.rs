//! Integration tests for Terrane **Plates** (`_plate.trn.v.md`), capability attenuation,
//! BLAKE3 Merkle hash pinning, call-graph tree-shaking, and the `std` meta-plate.

use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    VerifyConfig, inspect_plate, parse_spec, resolve_and_link, verify_directory,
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
    let plate1 = inspect_plate("std", &root.join("plates")).expect("load std plate");
    let plate2 = inspect_plate("std", &root.join("plates")).expect("reload std plate");
    assert_eq!(plate1.name, "std");
    assert_eq!(
        plate1.includes,
        vec![
            "std/core",
            "std/alloc",
            "std/json",
            "std/html",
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
    assert_eq!(plate1.members.len(), 42);
    assert_eq!(plate1.merkle_hash, plate2.merkle_hash);
    assert_eq!(plate1.merkle_hash.len(), 64);

    let report = verify_directory(
        &root.join("plates/std"),
        &root.join("plates/std"),
        &repo_verify_cfg(),
    )
    .expect("verify specs/std");
    assert!(report.passed, "std plate verification failed: {report:#?}");
    assert_eq!(report.specs_checked, 42);
    assert!(report.policies_loaded >= 13);
}

#[test]
fn std_demo_links_tree_shakes_proves_modularly_and_executes() {
    let root = repo_root();
    let spec_src =
        fs::read_to_string(root.join("plates/examples/std_demo.trn.v.md")).expect("spec");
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
    let std_plate = inspect_plate("std", &root.join("plates")).expect("load std");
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
        tmp.join("specs/a/_plate.trn.v.md"),
        "# a\n## Permissions\n- Only: pure\n## Includes\n- `b`\n",
    )
    .expect("write a");
    fs::write(
        tmp.join("specs/b/_plate.trn.v.md"),
        "# b\n## Permissions\n- Only: pure\n## Includes\n- `a`\n",
    )
    .expect("write b");

    let err = inspect_plate("a", &tmp.join("specs")).expect_err("must reject cycle");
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
        tmp.join("_plate.trn.v.md"),
        "# solo\n## Permissions\n- Only: pure\n",
    )
    .expect("write manifest");
    fs::write(
        tmp.join("math.trn.v.md"),
        "# solo/math\n## Permissions\n- Only: pure\n## Behavior\n### `inc(x: int) -> int`\n- Returns `result == x + 1`\n",
    )
    .expect("write spec");
    fs::write(
        tmp.join(".trn/math.trn"),
        "(module solo/math (fn inc (params (val x i64)) (eff) (ens (eq result (add x 1))) (ret i64) (body (ret (add x 1)))))",
    )
    .expect("write trn");

    let plate = inspect_plate("solo", &tmp).expect("load standalone root plate");
    assert_eq!(plate.name, "solo");
    assert!(plate.members.iter().any(|m| m.namespace == "solo/math"));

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
        fs::read_to_string(root.join("plates/examples/telemetry_sim.trn.v.md")).expect("spec");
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
    //    links cleanly, verifies, and emits ONLY `.trn.v.md`-listed functions into Wasm exports.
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
    let wit = terrane::wasm::export_wit_self_hosted(spec_text).expect("export wit");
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
    let wit = terrane::wasm::export_wit_self_hosted(spec_text).expect("export wit");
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
    let wit = terrane::wasm::export_wit_self_hosted(spec_text).expect("export wit");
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
    let wit = terrane::wasm::export_wit_self_hosted(spec_text).expect("export wit");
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
        let plate = inspect_plate(plate_name, &plates_dir).expect("load plate");
        let mut expected_merkle = blake3::Hasher::new();
        expected_merkle.update(b"terrane-plate-v1\n");
        expected_merkle.update(plate_name.as_bytes());
        expected_merkle.update(b"\n");
        for m in &plate.members {
            let ns = &m.namespace;
            let spec_raw = fs::read(plates_dir.join(&m.spec_rel)).expect("read spec");
            let expected_spec_hash = blake3::hash(&spec_raw).to_hex().to_string();
            assert_eq!(
                m.spec_hash, expected_spec_hash,
                "spec_hash mismatch for {ns}"
            );
            let mod_src = terrane::spec::read_module_source(&plates_dir.join(&m.module_rel))
                .expect("read mod");
            let canonical_ir =
                terrane::ir::format_module(&parse_module(&mod_src).expect("parse mod"));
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
fn use_aliases_std_ascii_and_cross_module_public_consts_end_to_end() {
    let tmp = std::env::temp_dir().join(format!("terrane_use_aliases_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let plates_root = tmp.as_path();

    // 1. Constant-only dependency plate `tags` (exports i64, bool, bytes constants in ## Constants, plus a private .trn const)
    fs::create_dir_all(plates_root.join("tags/.trn")).expect("mkdir tags");
    fs::write(
        plates_root.join("tags/_plate.trn.v.md"),
        "# tags\n\n## Permissions\n- Only: `pure`\n",
    )
    .expect("write tags plate");
    fs::write(
        plates_root.join("tags/codes.trn.v.md"),
        "# tags/codes\n\n## Constants\n- `MAGIC = 42`\n- `ENABLED = true`\n- `PREFIX = \"ok:\"`\n\n## Behavior\n\n### `noop() -> int`\n",
    )
    .expect("write tags spec");
    fs::write(
        plates_root.join("tags/.trn/codes.trn"),
        "(module tags/codes\n  (const MAGIC i64 42)\n  (const SECRET i64 99)\n  (fn noop (params) (eff) (ret i64) (body (ret MAGIC))))\n",
    )
    .expect("write tags trn");

    // 2. Consumer using `(use ...)` aliases for `std/core/ascii`, `std/alloc/str_buf`, and `tags/codes` (no fn call to tags/codes!)
    let consumer_spec = parse_spec(
        "# alias_demo\n\
         ## Permissions\n\
         - Only: `alloc`\n\
         ## Dependencies\n\
         - `std` (allow: `alloc`)\n\
         - `tags` (allow: `pure`)\n\
         ## Behavior\n\
         ### `classify_hex(b: int) -> bytes`\n\
         - Returns `len(result) >= 2`\n\
         | b | returns |\n\
         | --- | --- |\n\
         | 65 | \"ok:asc::hex\" |\n\
         | 90 | \"no\" |\n\
         ### `magic_plus(x: int) -> int`\n\
         - Given `0 <= x <= 100`\n\
         - Returns `result == x + 42`\n\
         | x | returns |\n\
         | --- | --- |\n\
         | 8 | 50 |\n",
    )
    .expect("parse consumer spec");

    let consumer_mod = parse_module(
        "(module alias_demo
           (use std/core/ascii as asc)
           (use std/alloc/str_buf as sb)
           (use tags/codes as t)
           (fn push_label
             (params (mut out sb::StrBuf))
             (eff alloc)
             (ret unit)
             (body
               (do (call sb::str_buf_push_bytes out t::PREFIX))
               (do (call sb::str_buf_push_bytes out \"asc::hex\"))
               (ret unit)))
           (fn classify_hex
             (params (val b i64))
             (eff alloc)
             (ret bytes)
             (body
               (if (and t::ENABLED (call asc::is_hex b))
                 (then
                   (let out (call sb::str_buf_new 32))
                   (do (call push_label out))
                   (let res (call sb::str_buf_finish out))
                   (if (lt (len res) 2) (then (ret \"ok\")))
                   (ret res)))
               (ret \"no\")))
           (fn magic_plus
             (params (val x i64))
             (eff)
             (ret i64)
             (body (ret (add x t::MAGIC)))))",
    )
    .expect("parse consumer mod");

    let mut cfg = repo_verify_cfg();
    cfg.plate_search_roots.push(plates_root.to_path_buf());
    let rep = verify_module_against_spec(&consumer_spec, &consumer_mod, &cfg);
    assert!(rep.passed, "alias_demo verify failed: {rep:#?}");
    assert!(rep.scenarios_passed >= 3);

    // Private `.trn` constant NOT in `## Constants` (`t::SECRET`) MUST be rejected!
    let private_const_spec = parse_spec(
        "# bad_priv_const\n## Permissions\n- Only: `pure`\n## Dependencies\n- `tags` (allow: `pure`)\n## Behavior\n### `leak() -> int`\n",
    )
    .expect("parse priv spec");
    let private_const_mod = parse_module(
        "(module bad_priv_const\n  (use tags/codes as t)\n  (fn leak (params) (eff) (ret i64) (body (ret t::SECRET))))",
    )
    .expect("parse priv mod");
    let priv_rep = verify_module_against_spec(&private_const_spec, &private_const_mod, &cfg);
    assert!(
        !priv_rep.passed,
        "private .trn constant not in ## Constants must be rejected"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn duplicate_and_malformed_use_aliases_are_rejected() {
    assert!(
        parse_module(
            "(module dup_use\n  (use std/core/ascii as a)\n  (use std/core/cursor as a)\n  (fn f (params) (eff) (ret i64) (body (ret 0))))"
        )
        .is_err(),
        "duplicate (use ...) alias must fail"
    );
    assert!(
        parse_module(
            "(module bad_use\n  (use std/core/ascii)\n  (fn f (params) (eff) (ret i64) (body (ret 0))))"
        )
        .is_err(),
        "malformed (use ...) without `as <alias>` must fail"
    );
}

fn write_multifile_mathkit(plates_root: &Path) -> (PathBuf, PathBuf) {
    let mk_dir = plates_root.join("mathkit");
    let calc_dir = mk_dir.join(".trn/calc");
    fs::create_dir_all(&calc_dir).expect("mkdir calc parts");
    fs::write(
        mk_dir.join("_plate.trn.v.md"),
        "# mathkit\n## Permissions\n- Only: `pure`\n",
    )
    .expect("write plate manifest");
    fs::write(
        mk_dir.join("calc.trn.v.md"),
        "# mathkit/calc\n\
         ## Permissions\n\
         - Only: `pure`\n\
         ## Dependencies\n\
         - `std` (allow: `pure`)\n\
         ## Behavior\n\
         ### `digit_bonus(b: int) -> int`\n\
         - Given `b >= 0 and b <= 255`\n\
         - Returns `result >= 0 and result <= 10`\n\
         | b | returns |\n\
         | --- | --- |\n\
         | 53 | 5 |\n\
         | 65 | 0 |\n",
    )
    .expect("write calc spec");
    fs::write(
        calc_dir.join("01_consts.trn"),
        "(module mathkit/calc\n  (const ZERO_ASCII i64 48))\n",
    )
    .expect("write part 1");
    fs::write(
        calc_dir.join("02_helpers.trn"),
        "(module mathkit/calc\n\
           (use std/core/ascii as asc)\n\
           (fn is_dec (params (val b i64)) (eff) (ret bool)\n\
             (body (ret (call asc::is_digit b)))))\n",
    )
    .expect("write part 2");
    fs::write(
        calc_dir.join("03_main.trn"),
        "(module mathkit/calc\n\
           (use std/core/ascii as a2)\n\
           (fn digit_bonus\n\
             (params (val b i64))\n\
             (eff)\n\
             (req (and (ge b 0) (le b 255)))\n\
             (ens (and (ge result 0) (le result 10)))\n\
             (ret i64)\n\
             (body\n\
               (if (call is_dec b)\n\
                 (then\n\
                   (let v (call a2::hex_val b))\n\
                   (if (and (ge v 0) (le v 10)) (then (ret v)) (else (ret 0))))\n\
                 (else (ret 0))))))\n",
    )
    .expect("write part 3");
    (mk_dir, calc_dir)
}

#[test]
fn multifile_private_trn_directory_verifies_links_and_rejects_ambiguity() {
    let tmp = std::env::temp_dir().join(format!("terrane_multifile_trn_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let plates_root = tmp.join("plates");
    let (mk_dir, calc_dir) = write_multifile_mathkit(&plates_root);

    let resolved = terrane::spec::resolve_spec_module_path(&mk_dir.join("calc.trn.v.md"));
    assert_eq!(resolved, calc_dir);
    let merged = terrane::spec::read_module_source(&resolved).expect("merge parts");
    assert!(merged.contains("std/core/ascii::is_digit"));
    assert!(merged.contains("std/core/ascii::hex_val"));

    let mut cfg = repo_verify_cfg();
    cfg.plate_search_roots.push(plates_root.clone());
    let plate = inspect_plate("mathkit", &plates_root).expect("load multifile plate");
    assert_eq!(plate.members.len(), 1);
    assert!(plate.members.iter().any(|m| m.namespace == "mathkit/calc"));
    let dir_rep = terrane::spec::verify_directory(&mk_dir, &mk_dir, &cfg).expect("verify_dir");
    assert!(
        dir_rep.passed,
        "multifile verify_directory failed: {dir_rep:#?}"
    );

    let app_spec = parse_spec(
        "# app_uses_mf\n## Permissions\n- Only: `pure`\n## Dependencies\n- `mathkit` (allow: `pure`)\n\
         ## Behavior\n### `double_bonus(b: int) -> int`\n- Given `b >= 0 and b <= 255`\n\
         - Returns `result >= 0 and result <= 20`\n| b | returns |\n| --- | --- |\n| 55 | 14 |\n",
    )
    .expect("parse app spec");
    let app_mod = parse_module(
        "(module app_uses_mf\n  (use mathkit/calc as c)\n  (fn double_bonus (params (val b i64)) (eff) (ret i64)\n    (body (ret (mul (call c::digit_bonus b) 2)))))",
    )
    .expect("parse app mod");
    let app_rep = verify_module_against_spec(&app_spec, &app_mod, &cfg);
    assert!(
        app_rep.passed,
        "consumer linking multifile dep failed: {app_rep:#?}"
    );

    fs::write(
        calc_dir.join("04_bad.trn"),
        "(module mathkit/wrong (fn bad (params) (eff) (ret i64) (body (ret 0))))\n",
    )
    .expect("write bad ns part");
    let ns_err = terrane::spec::read_module_source(&calc_dir)
        .expect_err("mismatched module namespace in fragment must fail");
    assert!(ns_err.contains("namespace"), "expected namespace: {ns_err}");
    fs::remove_file(calc_dir.join("04_bad.trn")).expect("remove bad ns part");

    let dup_file = mk_dir.join(".trn/calc.trn");
    fs::write(
        &dup_file,
        "(module mathkit/calc (fn digit_bonus (params (val b i64)) (eff) (ret i64) (body (ret 0))))\n",
    )
    .expect("write conflicting single file");
    let amb_err = terrane::spec::read_module_source(&dup_file)
        .expect_err("coexisting single file and multi-file dir must fail");
    assert!(
        amb_err.contains("ambiguous"),
        "expected ambiguity: {amb_err}"
    );
    let plate_amb = inspect_plate("mathkit", &plates_root)
        .expect_err("inspect_plate must reject ambiguous member");
    assert!(
        plate_amb.contains("ambiguous"),
        "expected plate ambiguity error, got: {plate_amb}"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn intra_plate_sibling_calls_verify_without_self_dep_while_blocking_undeclared_external_plates() {
    let tmp = std::env::temp_dir().join(format!("terrane_sib_dep_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let plates_root = tmp.join("plates");
    let demo_dir = plates_root.join("demo");
    let other_dir = plates_root.join("other");
    fs::create_dir_all(demo_dir.join(".trn")).expect("mkdir demo");
    fs::create_dir_all(other_dir.join(".trn")).expect("mkdir other");

    fs::write(
        demo_dir.join("_plate.trn.v.md"),
        "# demo\n## Permissions\n- Only: `pure`\n",
    )
    .expect("write demo plate");
    fs::write(
        demo_dir.join("helper.trn.v.md"),
        "# demo/helper\n## Permissions\n- Only: `pure`\n## Behavior\n### `double(x: int) -> int`\n- Given `x >= 0 and x <= 1000`\n- Returns `result == x * 2`\n",
    )
    .expect("write helper spec");
    fs::write(
        demo_dir.join(".trn/helper.trn"),
        "(module demo/helper (fn double (params (val x i64)) (eff) (ret i64) (body (ret (mul x 2)))))\n",
    )
    .expect("write helper trn");
    // `demo/main.trn.v.md` declares ZERO `## Dependencies` (no self-dep `- demo`!).
    fs::write(
        demo_dir.join("main.trn.v.md"),
        "# demo/main\n## Permissions\n- Only: `pure`\n## Behavior\n### `quad(x: int) -> int`\n- Given `x >= 0 and x <= 250`\n- Returns `result == x * 4`\n| x | returns |\n| --- | --- |\n| 7 | 28 |\n",
    )
    .expect("write main spec");
    fs::write(
        demo_dir.join(".trn/main.trn"),
        "(module demo/main\n  (use demo/helper as h)\n  (fn quad (params (val x i64)) (eff) (ret i64) (body (ret (call h::double (call h::double x))))))\n",
    )
    .expect("write main trn");

    // External plate `other` is NOT declared in `demo/bad.trn.v.md` -> MUST still fail!
    fs::write(
        other_dir.join("_plate.trn.v.md"),
        "# other\n## Permissions\n- Only: `pure`\n",
    )
    .expect("write other plate");
    fs::write(
        other_dir.join("secret.trn.v.md"),
        "# other/secret\n## Permissions\n- Only: `pure`\n## Behavior\n### `val() -> int`\n- Returns `result == 1`\n",
    )
    .expect("write other spec");
    fs::write(
        other_dir.join(".trn/secret.trn"),
        "(module other/secret (fn val (params) (eff) (ret i64) (body (ret 1))))\n",
    )
    .expect("write other trn");

    let cfg = VerifyConfig {
        plate_search_roots: vec![plates_root.clone()],
        ..VerifyConfig::default()
    };
    let ok_rep =
        terrane::spec::verify_directory(&demo_dir, &demo_dir, &cfg).expect("verify demo dir");
    assert!(
        ok_rep.passed,
        "intra-plate sibling call without self-dep must pass: {ok_rep:#?}"
    );

    let bad_spec = parse_spec(
        "# demo/bad\n## Permissions\n- Only: `pure`\n## Behavior\n### `leak() -> int`\n- Returns `result == 1`\n",
    )
    .expect("parse bad spec");
    let bad_mod = parse_module(
        "(module demo/bad (fn leak (params) (eff) (ret i64) (body (ret (call other/secret::val)))))",
    )
    .expect("parse bad mod");
    let bad_rep = verify_module_against_spec(&bad_spec, &bad_mod, &cfg);
    assert!(
        !bad_rep.passed,
        "undeclared external plate must still be rejected"
    );
    assert!(
        bad_rep.failures.iter().any(|f| f
            .message
            .contains("not provided by any declared dependency plate")),
        "expected undeclared plate diagnostic, got: {:?}",
        bad_rep.failures
    );

    let _ = fs::remove_dir_all(&tmp);
}
