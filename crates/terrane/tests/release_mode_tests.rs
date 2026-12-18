//! End-to-end tests for Terrane `--release` execution mode (fuel OFF, Cranelift `OptLevel::Speed`,
//! optional epoch interruption), release AOT precompilation, CLI `--release` routing, and
//! `HttpPlateServer` release-mode serving.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use terrane::spec::{HttpPlateServer, ServePlateConfig, resolve_linked_trn_source};
use terrane::wasm::{
    OutputKind, RunConfig, RuntimeError, emit_wasm, parse_module, precompile_aot,
    precompile_aot_release, run_wasm, run_wasm_with_bytes,
};

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn release_mode_matches_debug_output_with_zero_fuel_overhead() {
    let mod_src = "(module rel_sum
      (fn sum_up
        (params (val n i64))
        (eff)
        (req (ge n 0))
        (ret i64)
        (body
          (let_mut acc 0)
          (let_mut i 0)
          (while
            (inv (and (ge i 0) (le i n)))
            (decreases (sub n i))
            (lt i n)
            (set acc (add acc (mul i i)))
            (set i (add i 1)))
          (ret acc))))";
    let module = parse_module(mod_src).expect("parse module");
    let wasm = emit_wasm(&module).expect("emit wasm");

    let dbg_cfg = RunConfig {
        fuel_limit: 5_000_000,
        release: false,
        ..RunConfig::default()
    };
    let dbg_res = run_wasm(&wasm, "sum_up", &[5_000], &dbg_cfg).expect("debug run");
    assert!(
        dbg_res.fuel_consumed > 50_000,
        "debug run must charge fuel, got {}",
        dbg_res.fuel_consumed
    );

    // Release mode ignores `fuel_limit` (even `fuel_limit = 1`) and reports `fuel_consumed = 0`
    // while returning the exact same result.
    let rel_cfg = RunConfig {
        fuel_limit: 1,
        release: true,
        epoch_deadline_ms: None,
        ..RunConfig::default()
    };
    let rel_res = run_wasm(&wasm, "sum_up", &[5_000], &rel_cfg).expect("release run");
    assert_eq!(rel_res.return_value, dbg_res.return_value);
    assert_eq!(rel_res.fuel_consumed, 0);
    assert_eq!(rel_res.arena_bytes_used, dbg_res.arena_bytes_used);

    // Also verify byte-slice bridge (`run_wasm_with_bytes`) with real `std/alloc/blake3`.
    let blake_path = repo_root().join("plates/std/alloc/.trn/blake3.trn");
    let blake_src = resolve_linked_trn_source(&blake_path).expect("link blake3");
    let blake_mod = parse_module(&blake_src).expect("parse blake3");
    let blake_wasm = emit_wasm(&blake_mod).expect("emit blake3");
    let payload = b"terrane release mode deterministic blake3 check";

    let b_dbg = run_wasm_with_bytes(
        &blake_wasm,
        "blake3_digest",
        payload,
        &[],
        OutputKind::Bytes,
        &dbg_cfg,
    )
    .expect("blake3 debug");
    let b_rel = run_wasm_with_bytes(
        &blake_wasm,
        "blake3_digest",
        payload,
        &[],
        OutputKind::Bytes,
        &rel_cfg,
    )
    .expect("blake3 release");
    assert_eq!(b_rel.output_bytes, b_dbg.output_bytes);
    assert_eq!(
        b_rel.output_bytes.as_deref(),
        Some(blake3::hash(payload).as_bytes().as_slice())
    );
    assert!(b_dbg.fuel_consumed > 0);
    assert_eq!(b_rel.fuel_consumed, 0);
}

#[test]
fn release_mode_epoch_interruption_traps_infinite_loop() {
    // Raw Wasm module with an infinite loop to verify Wasmtime epoch interruption terminates
    // runaway guest code in release mode without per-instruction fuel metering.
    let mod_src = "(module inf_loop
      (fn spin
        (params)
        (eff)
        (ret i64)
        (body
          (let_mut x 0)
          (while true
            (set x (add x 1)))
          (ret x))))";
    let module = parse_module(mod_src).expect("parse inf_loop");
    let wasm = emit_wasm(&module).expect("emit inf_loop");

    let cfg = RunConfig {
        release: true,
        epoch_deadline_ms: Some(40),
        ..RunConfig::default()
    };
    let err = run_wasm(&wasm, "spin", &[], &cfg).expect_err("infinite loop must trap on epoch");
    match err {
        RuntimeError::Wasmtime(msg) => {
            assert!(
                msg.to_ascii_lowercase().contains("epoch")
                    || msg.to_ascii_lowercase().contains("interrupt"),
                "expected epoch interruption error, got: {msg}"
            );
        }
        other => panic!("unexpected error variant: {other:?}"),
    }
}

#[test]
fn cli_release_flag_works_for_build_run_emit_and_is_rejected_on_verify_test() {
    let root = repo_root();
    let tmp = std::env::temp_dir().join(format!(
        "terrane_release_cli_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    fs::create_dir_all(&tmp).expect("create temp dir");

    // 1. `terrane build greeter --aot --release --json`
    let cwasm_path = tmp.join("greeter.cwasm");
    let build = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "build",
            "greeter",
            "--aot",
            "--release",
            "--out",
            cwasm_path.to_str().expect("utf8"),
            "--json",
        ])
        .output()
        .expect("run terrane build --aot --release");
    assert!(
        build.status.success(),
        "build --aot --release failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let summary: serde_json::Value =
        serde_json::from_slice(&build.stdout).expect("valid build JSON");
    assert_eq!(summary["aot"], true);
    assert_eq!(summary["release"], true);
    assert!(cwasm_path.is_file() && fs::metadata(&cwasm_path).expect("meta").len() > 64);

    // 2. Compare `precompile_aot` vs `precompile_aot_release` directly.
    let greeter_src =
        terrane::spec::resolve_linked_trn_source(&root.join("plates/greeter/.trn/main.trn"))
            .expect("resolve linked greeter");
    let greeter_wasm = emit_wasm(&parse_module(&greeter_src).expect("parse")).expect("emit");
    let aot_dbg = precompile_aot(&greeter_wasm).expect("aot debug");
    let aot_rel = precompile_aot_release(&greeter_wasm).expect("aot release");
    assert!(aot_dbg.len() > 64 && aot_rel.len() > 64);
    assert_ne!(
        aot_dbg, aot_rel,
        "release AOT image (OptLevel::Speed, no fuel) must differ from fuel-metered debug AOT"
    );

    // 3. `terrane run greeter --release -- Alice`
    let run = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["run", "greeter", "--release", "--", "Alice"])
        .output()
        .expect("run greeter --release");
    assert!(
        run.status.success(),
        "run --release failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("Hello, Alice!"),
        "unexpected stdout: {}",
        String::from_utf8_lossy(&run.stdout)
    );

    // 4. `terrane verify --release` and `terrane test --release` must be rejected by CLI router.
    for cmd in ["verify", "test"] {
        let out = Command::new(terrane_bin())
            .current_dir(&root)
            .args([cmd, "plates", "--release"])
            .output()
            .expect("run rejected --release");
        assert!(
            !out.status.success(),
            "'{cmd} --release' must fail to preserve fuel verification"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn http_plate_server_serves_orders_api_in_release_mode() {
    let root = repo_root();
    let cfg = ServePlateConfig {
        host: "127.0.0.1".to_owned(),
        port: 0,
        plates_root: root.join("plates"),
        release: true,
        ..ServePlateConfig::default()
    };
    let server = HttpPlateServer::bind(Some(&root.join("plates/orders_api")), &cfg)
        .expect("bind orders_api in release mode");

    let health = server.dispatch_virtual("GET", "/health", b"");
    assert_eq!(health.status, 200);
    assert_eq!(health.fuel_consumed, 0);

    let created = server.dispatch_virtual(
        "POST",
        "/orders",
        br#"{"id":"rel-1","item":"widget","cents":1500}"#,
    );
    assert_eq!(created.status, 201);
    assert_eq!(created.fuel_consumed, 0);

    let fetched = server.dispatch_virtual("GET", "/orders/rel-1", b"");
    assert_eq!(fetched.status, 200);
    assert_eq!(fetched.fuel_consumed, 0);
    assert!(
        String::from_utf8_lossy(&fetched.body).contains("rel-1"),
        "unexpected body: {}",
        String::from_utf8_lossy(&fetched.body)
    );
}
