//! End-to-end integration tests for stateful `#### Scenario:` fixtures (`SimDb`, `SimFs`,
//! `SimHttp`) and compile-time dependency injection (`## Interface` + `## Bindings` with Z3
//! behavioral subtyping & capability confinement).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use terrane::spec::{
    HttpPlateServer, ServePlateConfig, VerifyConfig, apply_ancestor_plate_ceilings, parse_spec,
    verify_directory, verify_module_against_spec,
};
use terrane::wasm::parse_module;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn fresh_temp_dir(prefix: &str) -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("terrane_{prefix}_{}_{}", std::process::id(), n));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write file");
}

#[test]
fn stateful_scenarios_verify_sim_fs_and_sim_http_and_report_failures() {
    let spec_src = r#"# demo/stateful_hosts

## Permissions
- Only: `alloc, fs, http, db`

## Behavior

### `sync_file(in_path: bytes, out_path: bytes) -> bool`

Reads `in_path`, writes it to `out_path`, and deletes `in_path`.

#### Scenario: moves file from in_path to out_path
- Given `fs["in.txt"] = "hello-fs"`
- When `sync_file("in.txt", "out.txt")`
- Then `returns == true`
- Then `fs["out.txt"] == "hello-fs"`
- Then `fs["in.txt"] is absent`

### `fetch_rate() -> bytes`

Fetches exchange rate from mocked HTTP endpoint and caches it in `db["rate"]`.

#### Scenario: fetches mocked http response and persists to db
- Given `http GET "https://rates.test/usd" -> 200 "105"`
- Given `db["rate"] is absent`
- When `fetch_rate()`
- Then `returns == "105"`
- Then `returns contains "05"`
- Then `db["rate"] == "105"`
"#;

    let mod_src = r#"(module demo/stateful_hosts
  (fn sync_file
    (params (ref in_path bytes) (ref out_path bytes))
    (eff alloc fs)
    (ret bool)
    (body
      (if (not (host fs.exists in_path)) (then (ret false)))
      (let data (host fs.read_bytes in_path))
      (if (not (host fs.write_bytes out_path data)) (then (ret false)))
      (ret (host fs.delete in_path))))

  (fn fetch_rate
    (params)
    (eff alloc http db)
    (ret bytes)
    (body
      (let body (host http.get "https://rates.test/usd"))
      (do (host db.put "rate" body))
      (ret body))))
"#;

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(mod_src).expect("parse module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(
        rep.passed,
        "expected pass, got failures: {:?}",
        rep.failures
    );
    assert_eq!(rep.scenarios_passed, 2);

    // Negative assertion check: mismatched post-state fails cleanly at stage "scenario".
    let bad_spec_src = spec_src.replace(
        r#"Then `db["rate"] == "105"`"#,
        r#"Then `db["rate"] == "999"`"#,
    );
    let bad_spec = parse_spec(&bad_spec_src).expect("parse bad spec");
    let bad_rep = verify_module_against_spec(&bad_spec, &module, &VerifyConfig::default());
    assert!(!bad_rep.passed);
    assert!(
        bad_rep
            .failures
            .iter()
            .any(|f| f.stage == "scenario" && f.message.contains("db[\"rate\"]")),
        "expected scenario db mismatch failure, got: {:?}",
        bad_rep.failures
    );
}

fn setup_di_workspace(root: &Path) {
    // 1. Dedicated interface Plate (`billing_iface/gateway`) — spec-only, NO `.trn` file!
    write_file(
        &root.join("billing_iface/_plate.trn.v.md"),
        "# billing_iface\n\n## Permissions\n- Only: `alloc`\n",
    );
    write_file(
        &root.join("billing_iface/gateway.trn.v.md"),
        r"# billing_iface/gateway

## Permissions
- Only: `alloc`

## Limits
- Overflow: checked

## Interface

### `charge(cents: int) -> bool`

Charges `cents`. Must reject non-positive amounts.

- Returns `(cents <= 0) implies (result == false)`
",
    );

    // 2. Concrete implementations Plate (`billing_impl`) with:
    //    - `good_gateway`: satisfies capability ceiling and Z3 contract
    //    - `declining_gateway`: valid alternative impl that always returns false
    //    - `buggy_gateway`: violates Z3 contract (returns true when cents == 0)
    //    - `http_gateway`: widens capabilities (uses `http` outside interface `Only: alloc`)
    write_file(
        &root.join("billing_impl/_plate.trn.v.md"),
        "# billing_impl\n\n## Permissions\n- Only: `alloc, http`\n",
    );
    write_file(
        &root.join("billing_impl/good_gateway.trn.v.md"),
        "# billing_impl/good_gateway\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `charge(cents: int) -> bool`\n\n- Returns `(cents <= 0) implies (result == false)`\n",
    );
    write_file(
        &root.join("billing_impl/.trn/good_gateway.trn"),
        "(module billing_impl/good_gateway\n  (fn charge (params (val cents i64)) (eff alloc) (ens (implies (le cents 0) (eq result false))) (ret bool) (body (ret (gt cents 0)))))\n",
    );
    write_file(
        &root.join("billing_impl/declining_gateway.trn.v.md"),
        "# billing_impl/declining_gateway\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `charge(cents: int) -> bool`\n\n- Returns `result == false`\n",
    );
    write_file(
        &root.join("billing_impl/.trn/declining_gateway.trn"),
        "(module billing_impl/declining_gateway\n  (fn charge (params (val cents i64)) (eff alloc) (ens (eq result false)) (ret bool) (body (ret false))))\n",
    );
    write_file(
        &root.join("billing_impl/buggy_gateway.trn.v.md"),
        "# billing_impl/buggy_gateway\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `charge(cents: int) -> bool`\n",
    );
    write_file(
        &root.join("billing_impl/.trn/buggy_gateway.trn"),
        "(module billing_impl/buggy_gateway\n  (fn charge (params (val cents i64)) (eff alloc) (ret bool) (body (ret (ge cents 0)))))\n",
    );
    write_file(
        &root.join("billing_impl/http_gateway.trn.v.md"),
        "# billing_impl/http_gateway\n\n## Permissions\n- Only: `alloc, http`\n\n## Behavior\n\n### `charge(cents: int) -> bool`\n\n- Returns `(cents <= 0) implies (result == false)`\n",
    );
    write_file(
        &root.join("billing_impl/.trn/http_gateway.trn"),
        "(module billing_impl/http_gateway\n  (fn charge (params (val cents i64)) (eff alloc http) (ens (implies (le cents 0) (eq result false))) (ret bool) (body (if (le cents 0) (then (ret false))) (let _r (host http.get \"https://pay.test/ok\")) (ret true))))\n",
    );

    // 3. Consumer Plate (`checkout`) depends ONLY on `billing_iface` (never `billing_impl`).
    write_file(
        &root.join("checkout/_plate.trn.v.md"),
        "# checkout\n\n## Permissions\n- Only: `alloc`\n\n## Bindings\n- `billing_iface/gateway` = `billing_impl/good_gateway`\n",
    );
    write_file(
        &root.join("checkout/service.trn.v.md"),
        r"# checkout/service

## Dependencies
- `billing_iface` (allow: `alloc`)

## Behavior

### `pay(cents: int) -> bool`

- Returns `(cents <= 0) implies (result == false)`

| cents | returns |
| --- | --- |
| 500 | true |
| 0 | false |
",
    );
    write_file(
        &root.join("checkout/.trn/service.trn"),
        "(module checkout/service\n  (fn pay (params (val cents i64)) (eff alloc) (ens (implies (le cents 0) (eq result false))) (ret bool) (body (ret (call billing_iface/gateway::charge cents)))))\n",
    );
}

#[test]
fn compile_time_di_verifies_happy_path_overrides_and_rejects_subtyping_violations() {
    let root = fresh_temp_dir("di_bindings");
    setup_di_workspace(&root);

    let cfg = VerifyConfig {
        plate_search_roots: vec![root.clone()],
        ..VerifyConfig::default()
    };

    // 1. Happy path: consumer inherits binding from `checkout/_plate.trn.v.md` and proves + executes!
    let spec_path = root.join("checkout/service.trn.v.md");
    let raw_spec = fs::read_to_string(&spec_path).expect("read spec");
    let parsed = parse_spec(&raw_spec).expect("parse spec");
    let (eff_spec, pol_viols) = apply_ancestor_plate_ceilings(&spec_path, &parsed);
    assert!(pol_viols.is_empty(), "policy viols: {pol_viols:?}");
    let module = parse_module(
        &fs::read_to_string(root.join("checkout/.trn/service.trn")).expect("read module"),
    )
    .expect("parse module");

    let ok_rep = verify_module_against_spec(&eff_spec, &module, &cfg);
    assert!(ok_rep.passed, "happy path failed: {:?}", ok_rep.failures);
    assert_eq!(ok_rep.scenarios_passed, 2);

    // 2. Leaf binding override: rebinding to `declining_gateway` makes `pay(500)` return `false`!
    let mut override_spec = eff_spec.clone();
    override_spec.bindings.insert(
        "billing_iface/gateway".to_owned(),
        "billing_impl/declining_gateway".to_owned(),
    );
    let declined_rep = verify_module_against_spec(&override_spec, &module, &cfg);
    assert!(!declined_rep.passed);
    assert!(
        declined_rep.failures.iter().any(|f| f.stage == "scenario"),
        "expected scenario mismatch under declining_gateway, got: {:?}",
        declined_rep.failures
    );

    // 3. Unbound interface -> rejected at stage "dependencies".
    let mut unbound_spec = eff_spec.clone();
    unbound_spec.bindings.clear();
    let unbound_rep = verify_module_against_spec(&unbound_spec, &module, &cfg);
    assert!(!unbound_rep.passed);
    assert!(
        unbound_rep
            .failures
            .iter()
            .any(|f| f.stage == "dependencies" && f.message.contains("unbound interface")),
        "expected unbound interface failure, got: {:?}",
        unbound_rep.failures
    );

    // 4. Z3 behavioral subtyping violation (`buggy_gateway` returns true when cents == 0) -> "proof".
    let mut buggy_spec = eff_spec.clone();
    buggy_spec.bindings.insert(
        "billing_iface/gateway".to_owned(),
        "billing_impl/buggy_gateway".to_owned(),
    );
    let buggy_rep = verify_module_against_spec(&buggy_spec, &module, &cfg);
    assert!(!buggy_rep.passed);
    assert!(
        buggy_rep
            .failures
            .iter()
            .any(|f| f.stage == "proof" && f.message.contains("violates interface")),
        "expected behavioral subtyping Z3 proof failure, got: {:?}",
        buggy_rep.failures
    );

    // 5. Capability widening (`http_gateway` uses `http` outside `Only: alloc`) -> "capabilities".
    let mut wide_spec = eff_spec.clone();
    wide_spec.bindings.insert(
        "billing_iface/gateway".to_owned(),
        "billing_impl/http_gateway".to_owned(),
    );
    let wide_rep = verify_module_against_spec(&wide_spec, &module, &cfg);
    assert!(!wide_rep.passed);
    assert!(
        wide_rep.failures.iter().any(|f| f.stage == "capabilities"),
        "expected capability widening failure, got: {:?}",
        wide_rep.failures
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn directory_verify_accepts_spec_only_interface_and_rejects_forbidden_trn_impl() {
    let root = fresh_temp_dir("iface_dir_check");
    setup_di_workspace(&root);
    let cfg = VerifyConfig {
        plate_search_roots: vec![root.clone()],
        ..VerifyConfig::default()
    };

    let dir_ok = verify_directory(
        &root.join("billing_iface"),
        &root.join("billing_iface"),
        &cfg,
    )
    .expect("verify interface dir");
    assert!(
        dir_ok.passed,
        "interface dir should pass: {:?}",
        dir_ok.results
    );

    write_file(
        &root.join("billing_iface/.trn/gateway.trn"),
        "(module billing_iface/gateway (fn charge (params (val cents i64)) (eff alloc) (ret bool) (body (ret false))))\n",
    );
    let dir_bad = verify_directory(
        &root.join("billing_iface"),
        &root.join("billing_iface"),
        &cfg,
    )
    .expect("verify forbidden impl dir");
    assert!(!dir_bad.passed);
    assert!(
        dir_bad.results[0]
            .report
            .failures
            .iter()
            .any(|f| f.stage == "interface"),
        "expected interface violation, got: {:?}",
        dir_bad.results[0].report.failures
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn orders_api_http_server_uses_bound_payment_gateway() {
    let plates_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plates");
    let cfg = ServePlateConfig {
        port: 0,
        plates_root,
        ..ServePlateConfig::default()
    };
    let server = HttpPlateServer::bind(Some(Path::new("orders_api")), &cfg)
        .expect("bind orders_api with compile-time bound payments/gateway");

    // Create normal order -> 201, pay -> 200 (approved by payments/stub_gateway)
    let r1 = server.dispatch_virtual("POST", "/orders", br#"{"id":"ord-ok","cents":4200}"#);
    assert_eq!(r1.status, 201);
    let p1 = server.dispatch_virtual("POST", "/orders/ord-ok/pay", b"");
    assert_eq!(p1.status, 200);
    assert!(String::from_utf8_lossy(&p1.body).contains("\"paid\":true"));

    // Create oversized order (> 1_000_000 cents) -> 201, pay -> 402 (declined by stub_gateway)
    let r2 = server.dispatch_virtual("POST", "/orders", br#"{"id":"ord-big","cents":2000000}"#);
    assert_eq!(r2.status, 201);
    let p2 = server.dispatch_virtual("POST", "/orders/ord-big/pay", b"");
    assert_eq!(p2.status, 402);
    let g2 = server.dispatch_virtual("GET", "/orders/ord-big", b"");
    assert_eq!(g2.status, 200);
    assert!(String::from_utf8_lossy(&g2.body).contains("\"paid\":false"));
}

#[test]
fn multi_step_scenarios_verify_sim_http_request_log_and_single_quoted_json() {
    let spec_src = r#"# demo/webhook_service

## Permissions
- Only: `alloc, db, http`

## Behavior

### `dispatch_order(payload: bytes) -> bool`

Posts `payload` to the billing webhook once and caches `db["sent"] = "yes"`; skips duplicate sends.

#### Scenario: sends webhook once with single-quoted JSON and skips second call
- Given `http POST "https://hooks.test/charge" -> 200 '{"ok":true}'`
- Given `http GET "https://hooks.test/unused" -> 200 "no"`
- Given `db["sent"] is absent`
- When `dispatch_order('{"id":"ord-7","cents":500}')`
- Then `returns == true`
- Then `db["sent"] == "yes"`
- Then `http POST "https://hooks.test/charge" was called`
- Then `http POST "https://hooks.test/charge" was called with '{"id":"ord-7","cents":500}'`
- Then `http GET "https://hooks.test/unused" was not called`
- When `dispatch_order('{"id":"ord-7","cents":500}')`
- Then `returns == false`
"#;

    let mod_src = r#"(module demo/webhook_service
  (fn dispatch_order
    (params (ref payload bytes))
    (eff alloc db http)
    (ret bool)
    (body
      (if (host db.has "sent") (then (ret false)))
      (let _resp (host http.post "https://hooks.test/charge" payload))
      (do (host db.put "sent" "yes"))
      (ret true))))
"#;

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(mod_src).expect("parse module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(rep.passed, "expected pass, got: {:?}", rep.failures);
    assert_eq!(rep.scenarios_passed, 1);

    // Negative check: mismatched HTTP body fails cleanly at stage "scenario".
    let bad_body = spec_src.replace(
        r#"was called with '{"id":"ord-7","cents":500}'"#,
        r#"was called with '{"id":"wrong"}'"#,
    );
    let bad_rep = verify_module_against_spec(
        &parse_spec(&bad_body).expect("parse bad_body"),
        &module,
        &VerifyConfig::default(),
    );
    assert!(!bad_rep.passed);
    assert!(
        bad_rep
            .failures
            .iter()
            .any(|f| f.stage == "scenario" && f.message.contains("to be called with")),
        "expected HTTP body mismatch, got: {:?}",
        bad_rep.failures
    );

    // Negative check: `was not called` fails when the endpoint WAS called.
    let bad_not_called = spec_src.replace(
        r#"Then `http POST "https://hooks.test/charge" was called`"#,
        r#"Then `http POST "https://hooks.test/charge" was not called`"#,
    );
    let bad_nc_rep = verify_module_against_spec(
        &parse_spec(&bad_not_called).expect("parse bad_not_called"),
        &module,
        &VerifyConfig::default(),
    );
    assert!(!bad_nc_rep.passed);
    assert!(
        bad_nc_rep
            .failures
            .iter()
            .any(|f| f.stage == "scenario" && f.message.contains("not to be called")),
        "expected HTTP not-called failure, got: {:?}",
        bad_nc_rep.failures
    );
}

#[test]
fn single_module_scoped_dependency_isolates_sibling_modules() {
    let plates_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plates");
    let cfg = VerifyConfig {
        plate_search_roots: vec![plates_root],
        ..VerifyConfig::default()
    };

    // Spec depends ONLY on single-module interface `payments/gateway` (not directory `payments`),
    // bound to `payments/stub_gateway`.
    let spec_src = r"# demo/scoped_dep

## Permissions
- Only: `alloc`

## Dependencies
- `payments/gateway` (allow: `alloc`)

## Bindings
- `payments/gateway` = `payments/stub_gateway`

## Behavior

### `run_charge(cents: int) -> bool`

| cents | returns |
| --- | --- |
| 500 | true |
| 0 | false |
";
    let ok_mod = parse_module(
        "(module demo/scoped_dep\n  (fn run_charge (params (val cents i64)) (eff alloc) (ret bool) (body (ret (call payments/gateway::charge_order \"ord-1\" cents)))))\n",
    )
    .expect("parse ok_mod");
    let spec = parse_spec(spec_src).expect("parse scoped spec");
    let ok_rep = verify_module_against_spec(&spec, &ok_mod, &cfg);
    assert!(
        ok_rep.passed,
        "scoped interface dep failed: {:?}",
        ok_rep.failures
    );

    // Attempting to bypass the interface and call sibling `payments/stub_gateway` directly fails!
    let bypass_mod = parse_module(
        "(module demo/scoped_dep\n  (fn run_charge (params (val cents i64)) (eff alloc) (ret bool) (body (ret (call payments/stub_gateway::charge_order \"ord-1\" cents)))))\n",
    )
    .expect("parse bypass_mod");
    let bad_rep = verify_module_against_spec(&spec, &bypass_mod, &cfg);
    assert!(!bad_rep.passed, "expected sibling bypass to be rejected");
    assert!(
        bad_rep.failures.iter().any(|f| f.stage == "dependencies"),
        "expected dependencies stage failure, got: {:?}",
        bad_rep.failures
    );
}
