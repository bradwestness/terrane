//! End-to-end conformance tests for VerifiedMark Core 0.3, Report 0.3, and `verifiedmark-wasm/0.3`:
//! - `#42` / `#50`: `verifiedmark-report/0.3` + `evidence[]` + v0.3 federation `## Imports`
//! - `#43`: 1-run fuzz endpoint count validation (with cross-section `## Constants`)
//! - `#67`: Scoped HTTP request counts (`was called N times` / `in last call` / `advance_clock`)
//! - `#68`: Modeled invocation failure assertions (`Then fails with "<fault>"` + non-modeled rejection)
//! - `#70`: Immutable `let` bindings in `#### Simulate`
//! - `#45`: Explicit multi-receiver Mermaid sequence participants

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);

fn terrane_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_terrane"))
}

fn fresh_tmp(tag: &str) -> PathBuf {
    let id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("terrane_core03_{tag}_{}_{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_spec_and_mod(dir: &Path, stem: &str, spec_md: &str, mod_src: &str) {
    fs::create_dir_all(dir.join(".trn")).expect("mkdir .trn");
    fs::write(dir.join(format!("{stem}.trn.v.md")), spec_md).expect("write spec");
    fs::write(dir.join(format!(".trn/{stem}.trn")), mod_src).expect("write trn");
}

fn run_verify_json(cwd: &Path, args: &[&str]) -> (bool, serde_json::Value) {
    let out = Command::new(terrane_bin())
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("spawn terrane verify");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let val: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("invalid JSON ({e}): stdout={stdout:?} stderr={stderr:?}"));
    (out.status.success(), val)
}

#[test]
fn report_v03_evidence_single_dir_policy_and_real_federation() {
    let dir = fresh_tmp("evidence_fed");

    // 1. Provider spec verified directly by Terrane -> emits verifiedmark-report/0.3 + evidence[].
    let dep_spec = "\
# dep
## Permissions
- Only: `pure`
## Limits
- Overflow: checked
- Wasm size: <= 16 KB
## Behavior
### `inc(x: int) -> int`
- Given `x >= 0`
- Given `x < 1000`
- Returns `result == x + 1`
";
    let dep_mod =
        "(module dep (fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))";
    write_spec_and_mod(&dir, "dep", dep_spec, dep_mod);

    let (ok, dep_rep) = run_verify_json(&dir, &["verify", "--json", "dep.trn.v.md"]);
    assert!(ok && dep_rep["passed"] == true, "dep verify: {dep_rep}");
    assert_eq!(dep_rep["schema_version"], "verifiedmark-report/0.3");
    assert_eq!(dep_rep["profile"], "verifiedmark-wasm/0.3");
    let ev = &dep_rep["evidence"][0];
    assert_eq!(ev["spec"], "dep.trn.v.md");
    assert_eq!(ev["spec_digest"], dep_rep["digests"]["dep.trn.v.md"]);
    assert_eq!(ev["core"], "verifiedmark-core/0.3");
    assert_eq!(ev["profile"], "verifiedmark-wasm/0.3");
    assert_eq!(ev["eligible"], true);
    assert_eq!(ev["effective_policy"]["overflow"], "checked");
    assert_eq!(ev["effective_policy"]["permissions"]["mode"], "only");
    assert_eq!(ev["effective_policy"]["limits"]["wasm_size"], "16384 B");
    assert!(
        ev["checked_inputs"]
            .as_object()
            .expect("checked_inputs obj")
            .contains_key(".trn/dep.trn"),
        "checked_inputs must hash companion .trn: {ev}"
    );

    // Save provider report as sibling sidecar for consumer federation.
    let sidecar = dir.join("dep.trn.v.md.verified.json");
    fs::write(&sidecar, dep_rep.to_string()).expect("write sidecar");

    // 2. Consumer with matching `Overflow: checked` & `allow: pure` trusts provider evidence.
    let cons_spec = "\
# cons
## Permissions
- Only: `pure`
## Limits
- Overflow: checked
## Imports
- `dep` from `dep.trn.v.md` (allow: `pure`)
## Behavior
### `id(x: int) -> int`
- Returns `result == x`
";
    let cons_mod = "(module cons (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    write_spec_and_mod(&dir, "cons", cons_spec, cons_mod);
    let (ok, cons_rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(
        ok && cons_rep["passed"] == true,
        "valid federation: {cons_rep}"
    );
    assert_eq!(cons_rep["evidence"][0]["eligible"], true);

    // 3. Directory verify emits evidence[] for every checked subject.
    let (ok, dir_rep) = run_verify_json(&dir, &["verify", "--json", "."]);
    assert!(ok && dir_rep["passed"] == true, "dir verify: {dir_rep}");
    assert_eq!(
        dir_rep["evidence"].as_array().map(Vec::len),
        Some(2),
        "dir evidence count: {dir_rep}"
    );

    // 4. Overflow mismatch (consumer unbounded vs evidence checked) fails closed at dependencies.
    let cons_unbounded = cons_spec.replace("## Limits\n- Overflow: checked\n", "");
    fs::write(dir.join("cons.trn.v.md"), &cons_unbounded).expect("write cons unbounded");
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies" && rep["evidence"][0]["eligible"] == false,
        "overflow mismatch must fail closed: {rep}"
    );
    fs::write(dir.join("cons.trn.v.md"), cons_spec).expect("restore cons");

    // 5. Stale checked_inputs (editing dep's .trn after verification) fails closed at dependencies.
    fs::write(
        dir.join(".trn/dep.trn"),
        "(module dep (fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 2)))))",
    )
    .expect("tamper dep.trn");
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies",
        "stale checked_inputs must fail closed: {rep}"
    );
    fs::write(dir.join(".trn/dep.trn"), dep_mod).expect("restore dep.trn");
    assert_bad_evidence_and_plate_ceiling(&dir, &sidecar, &dep_rep);
    let _ = fs::remove_dir_all(&dir);
}

fn assert_bad_evidence_and_plate_ceiling(dir: &Path, sidecar: &Path, dep_rep: &serde_json::Value) {
    // 6. Ineligible evidence (`eligible: false`), widened permissions, and legacy v0.2 report all fail.
    let mut bad_elig = dep_rep.clone();
    bad_elig["evidence"][0]["eligible"] = serde_json::json!(false);
    let mut bad_perm = dep_rep.clone();
    bad_perm["evidence"][0]["effective_policy"]["permissions"] =
        serde_json::json!({ "mode": "only", "capabilities": ["http"] });
    let mut bad_v02 = dep_rep.clone();
    bad_v02["schema_version"] = serde_json::json!("verifiedmark-report/0.2");
    bad_v02.as_object_mut().expect("obj").remove("evidence");

    for (label, bad) in [
        ("eligible=false", bad_elig),
        ("widened permissions", bad_perm),
        ("legacy v0.2 without evidence", bad_v02),
    ] {
        fs::write(sidecar, bad.to_string()).expect("write bad sidecar");
        let (ok, rep) = run_verify_json(dir, &["verify", "--json", "cons.trn.v.md"]);
        assert!(
            !ok && rep["stage"] == "dependencies",
            "{label} must fail at dependencies: {rep}"
        );
    }

    // 7. Ancestor `_plate.trn.v.md` policy violation sets `eligible: false` in evidence[].
    fs::write(
        dir.join("_plate.trn.v.md"),
        "# root\n## Permissions\n- Only: `pure`\n## Limits\n- Wasm size: <= 64 B\n",
    )
    .expect("write tight plate");
    let (ok, rep) = run_verify_json(dir, &["verify", "--json", "dep.trn.v.md"]);
    assert!(
        !ok && rep["evidence"][0]["eligible"] == false,
        "ancestor policy failure must set eligible=false: {rep}"
    );
}

#[test]
fn fuzz_one_run_endpoint_counts_and_cross_section_constants() {
    let dir = fresh_tmp("fuzz43");
    let trn = "(module m (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))";

    // Singleton 1-run fuzz referencing ## Constants declared AFTER ## Behavior passes.
    let ok_const = "\
# Fuzz endpoint counts
## Permissions
- Only: `pure`
## Behavior
### `f(x: int) -> int`
- Returns `result == x`
#### Fuzz (1 runs, `x`: int(7..=LIMIT))
- `f(x) == 7`
## Constants
- `LIMIT = 7`
";
    write_spec_and_mod(&dir, "ok_const", ok_const, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "ok_const.trn.v.md"]);
    assert!(
        ok && rep["passed"] == true,
        "1-run singleton with later const: {rep}"
    );

    // 2-run varying fuzz passes.
    let ok_two = "\
# Two runs
## Permissions
- Only: `pure`
## Behavior
### `f(x: int) -> int`
- Returns `result == x`
#### Fuzz (2 runs, `x`: int(0..=10))
- `f(x) == x`
";
    write_spec_and_mod(&dir, "ok_two", ok_two, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "ok_two.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "2-run varying: {rep}");

    // Varying 1-run fuzz across int, bytes, ascii, and buf MUST fail at parse (#43).
    for (name, gen_sig, gen_expr) in [
        ("bad_int", "f(x: int) -> int", "`x`: int(0..=10)"),
        ("bad_bytes", "f(x: bytes) -> int", "`x`: bytes(1..=4)"),
        ("bad_ascii", "f(x: bytes) -> int", "`x`: ascii(1..=4)"),
        ("bad_buf", "f(x: buf) -> int", "`x`: buf(1..=4, int(0..=1))"),
    ] {
        let md = format!(
            "# {name}\n## Permissions\n- Only: `pure`\n## Behavior\n### `{gen_sig}`\n#### Fuzz (1 runs, {gen_expr})\n- `result == 0`\n"
        );
        write_spec_and_mod(&dir, name, &md, trn);
        let (ok, rep) = run_verify_json(&dir, &["verify", "--json", &format!("{name}.trn.v.md")]);
        assert!(
            !ok && rep["stage"] == "parse",
            "{name} must fail at parse: {rep}"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scenario_scoped_http_counts_and_advance_clock_preservation() {
    let dir = fresh_tmp("http67");
    let trn = r#"
(module caller
  (fn ping (params (val x i64))
    (eff alloc http)
    (ret i64)
    (body
      (let r (host http.post "https://api.test/v1/ping" "go"))
      (ret (add x (len r))))))
"#;

    // 1. Passing cumulative + in-last-call + timeout counting + advance_clock does NOT reset last call.
    let ok_spec = r#"# caller
## Permissions
- Allow: `alloc`, `http`
## Behavior
### `ping(x: int) -> int`
#### Scenario: cumulative, last call, timeout, and clock advance
- Given `http POST "https://api.test/v1/ping" -> timeout`
- When `ping(1)`
- Then `http POST "https://api.test/v1/ping" was called 1 times`
- Then `http POST "https://api.test/v1/ping" was called 1 times in last call`
- When `advance_clock(5s)`
- Then `http POST "https://api.test/v1/ping" was called 1 times in last call`
- Given `http POST "https://api.test/v1/ping" -> 200 'ok'`
- When `ping(2)`
- Then `http POST "https://api.test/v1/ping" was called 2 times`
- Then `http POST "https://api.test/v1/ping" was called 1 times in last call`
"#;
    write_spec_and_mod(&dir, "caller", ok_spec, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "caller.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "scoped http counts: {rep}");

    // 2. Wrong `in last call` count fails at scenario.
    let bad_last = ok_spec.replace(
        "was called 1 times in last call`\n",
        "was called 2 times in last call`\n",
    );
    write_spec_and_mod(&dir, "bad_last", &bad_last, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "bad_last.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "scenario",
        "wrong last-call count must fail at scenario: {rep}"
    );

    // 3. `in last call` before any call has run fails at scenario (even for 0 times).
    let before_call = r#"# caller
## Permissions
- Allow: `alloc`, `http`
## Behavior
### `ping(x: int) -> int`
#### Scenario: last call before any invocation
- When `advance_clock(5s)`
- Then `http POST "https://api.test/v1/ping" was called 0 times in last call`
"#;
    write_spec_and_mod(&dir, "before_call", before_call, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "before_call.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "scenario",
        "in last call before invocation must fail: {rep}"
    );

    // 4. Negative and non-integer HTTP counts fail at parse.
    for (name, clause) in [
        (
            "neg_http",
            r#"http POST "https://api.test/v1/ping" was called -1 times"#,
        ),
        (
            "nan_http",
            r#"http POST "https://api.test/v1/ping" was called two times"#,
        ),
    ] {
        let md = format!(
            "# caller\n## Permissions\n- Allow: `alloc`, `http`\n## Behavior\n### `ping(x: int) -> int`\n#### Scenario: bad\n- When `ping(1)`\n- Then `{clause}`\n"
        );
        write_spec_and_mod(&dir, name, &md, trn);
        let (ok, rep) = run_verify_json(&dir, &["verify", "--json", &format!("{name}.trn.v.md")]);
        assert!(
            !ok && rep["stage"] == "parse",
            "{name} must fail at parse: {rep}"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scenario_modeled_fault_assertions_and_non_modeled_rejections() {
    let dir = fresh_tmp("fault68");

    // 1. Modeled trap in .trn (oversized alloc_bytes -> Wasm `unreachable`), preserving host state
    //    and allowing subsequent `Then` checks and later `When` steps to continue.
    let trn = r#"
(module fault_mod
  (fn maybe_trap (params (val x i64))
    (eff alloc db)
    (ret i64)
    (body
      (if (lt x 0)
        (then
          (let _1 (host db.put "k" "before_trap"))
          (let _2 (alloc_bytes 70000000))
          (ret 0))
        (else
          (let _3 (host db.put "k" "after_ok"))
          (ret x))))))
"#;
    let ok_spec = r#"# fault_mod
## Permissions
- Allow: `alloc`, `db`
## Behavior
### `maybe_trap(x: int) -> int`
#### Scenario: modeled unreachable settles and continues
- When `maybe_trap(-1)`
- Then `fails with "unreachable"`
- Then `db["k"] == "before_trap"`
- When `maybe_trap(42)`
- Then `returns == 42`
- Then `db["k"] == "after_ok"`

#### Scenario: single-quoted fault name also accepted
- When `maybe_trap(-2)`
- Then `fails with 'unreachable'`
"#;
    write_spec_and_mod(&dir, "fault_mod", ok_spec, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "fault_mod.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "modeled unreachable: {rep}");

    // 2. Wrong fault name fails at scenario.
    let wrong_name = ok_spec.replace("\"unreachable\"", "\"div_by_zero\"");
    write_spec_and_mod(&dir, "wrong_fault", &wrong_name, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "wrong_fault.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "scenario",
        "wrong fault name must fail: {rep}"
    );

    // 3. Unhandled trap fails at scenario.
    let unhandled = r"# fault_mod
## Permissions
- Allow: `alloc`, `db`
## Behavior
### `maybe_trap(x: int) -> int`
#### Scenario: unhandled trap
- When `maybe_trap(-1)`
- Then `returns == 0`
";
    write_spec_and_mod(&dir, "unhandled", unhandled, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "unhandled.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "scenario",
        "unhandled trap must fail: {rep}"
    );

    assert_non_modeled_fault_rejections(&dir, trn);
    let _ = fs::remove_dir_all(&dir);
}

fn assert_non_modeled_fault_rejections(dir: &Path, trn: &str) {
    // 4. Violated spec `- Given` precondition NEVER satisfies `fails with "unreachable"`.
    let precond_spec = r#"# pre
## Permissions
- Only: `pure`
## Behavior
### `pos(x: int) -> int`
- Given `x >= 0`
- Returns `result == x`
#### Scenario: violated precondition must not satisfy fails with
- When `pos(-1)`
- Then `fails with "unreachable"`
"#;
    let precond_trn = "(module pre (fn pos (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    write_spec_and_mod(dir, "pre", precond_spec, precond_trn);
    let (ok, rep) = run_verify_json(dir, &["verify", "--json", "pre.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "scenario",
        "violated precondition must never satisfy fails with: {rep}"
    );

    // 5. Fuel/budget exhaustion NEVER satisfies `fails with`.
    let fuel_spec = r#"# fuel_mod
## Permissions
- Only: `pure`
## Limits
- Fuel: <= 5
## Behavior
### `spin(n: int) -> int`
#### Scenario: fuel exhaustion must not satisfy fails with
- When `spin(50)`
- Then `fails with "out_of_fuel"`
"#;
    let fuel_trn = r"
(module fuel_mod
  (fn spin (params (val n i64)) (eff) (ret i64)
    (body
      (let_mut s 0)
      (let_mut i 0)
      (while (inv (ge i 0)) (decreases (sub n i)) (lt i n)
        (set s (add s i))
        (set i (add i 1)))
      (ret s))))
";
    write_spec_and_mod(dir, "fuel_mod", fuel_spec, fuel_trn);
    let (ok, rep) = run_verify_json(dir, &["verify", "--json", "fuel_mod.trn.v.md"]);
    assert!(!ok, "fuel exhaustion must never satisfy fails with: {rep}");

    // 6. Malformed `fails with` fails at parse.
    for (name, clause) in [
        ("empty_fault", r#"fails with """#),
        ("unquoted_fault", "fails with unreachable"),
    ] {
        let md = format!(
            "# fault_mod\n## Permissions\n- Allow: `alloc`, `db`\n## Behavior\n### `maybe_trap(x: int) -> int`\n#### Scenario: bad\n- When `maybe_trap(-1)`\n- Then `{clause}`\n"
        );
        write_spec_and_mod(dir, name, &md, trn);
        let (ok, rep) = run_verify_json(dir, &["verify", "--json", &format!("{name}.trn.v.md")]);
        assert!(
            !ok && rep["stage"] == "parse",
            "{name} must fail at parse: {rep}"
        );
    }

    // 7. Direct Wasm `div_by_zero` and `out_of_bounds` traps surface canonical fault names.
    let wasm_bytes: Vec<u8> = vec![
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x06, 0x01, 0x60, 0x01, 0x7e, 0x01,
        0x7e, 0x03, 0x03, 0x02, 0x00, 0x00, 0x05, 0x03, 0x01, 0x00, 0x01, 0x07, 0x0e, 0x02, 0x04,
        b'd', b'i', b'v', b'z', 0x00, 0x00, 0x03, b'o', b'o', b'b', 0x00, 0x01, 0x0a, 0x13, 0x02,
        0x07, 0x00, 0x20, 0x00, 0x42, 0x00, 0x7f, 0x0b, 0x09, 0x00, 0x41, 0x80, 0x80, 0x04, 0x29,
        0x00, 0x00, 0x0b,
    ];
    let ir_mod = terrane::wasm::parse_module(
        "(module raw_traps \
         (fn divz (params (val x i64)) (eff) (ret i64) (body (ret x))) \
         (fn oob (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    )
    .expect("parse stub ir_mod");
    for (func, expected) in [("divz", "div_by_zero"), ("oob", "out_of_bounds")] {
        let res = terrane::wasm::run_wasm_typed(
            &wasm_bytes,
            &ir_mod,
            func,
            &[terrane::wasm::TypedVal::I64(1)],
            &terrane::wasm::RunConfig::default(),
        );
        assert!(
            res.unwrap_err().to_string().contains(expected),
            "{func} should surface {expected}"
        );
    }
}

#[test]
fn simulate_immutable_let_evaluates_once_per_seed_and_rejects_invalid_forms() {
    let dir = fresh_tmp("sim70");

    // Function that draws from RNG on each call; if `let draw = roll()` were re-evaluated
    // per property, `draw == draw` would still hold only if bound once, AND calling `roll()`
    // a second time inside the same seed yields a different value — we test BOTH:
    // (a) `draw` is stable across multiple properties in the same seed,
    // (b) a second `let` can derive from the first `let`,
    // (c) `roll()` mutates a DB counter so we prove `roll()` ran ONLY ONCE per seed!
    let trn = r#"
(module sim_let
  (fn roll (params (val x i64))
    (eff alloc rng db)
    (ret i64)
    (body
      (let prev (host db.get "calls"))
      (let next (add (len prev) 1))
      (let _1 (host db.put "calls" (alloc_bytes next)))
      (let r (host rng.next_i64))
      (ret (add x (band r 1023)))))
  (fn call_count (params)
    (eff alloc db)
    (ret i64)
    (body
      (ret (len (host db.get "calls"))))))
"#;
    let ok_spec = r"# sim_let
## Permissions
- Allow: `alloc`, `rng`, `db`
## Behavior
### `roll(x: int) -> int`
#### Simulate (16 seeds)
- `let first = roll(10)`
- `let doubled = first + first`
- `first >= 10`
- `first <= 1033`
- `doubled == first * 2`
- `call_count() == 1`
### `call_count() -> int`
";
    write_spec_and_mod(&dir, "sim_let", ok_spec, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "sim_let.trn.v.md"]);
    assert!(
        ok && rep["passed"] == true,
        "simulate let once-per-seed: {rep}"
    );

    // Failing property using `let` fails at `simulate` with seed witness.
    let bad_prop = ok_spec.replace("call_count() == 1", "call_count() == 2");
    write_spec_and_mod(&dir, "sim_bad_prop", &bad_prop, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "sim_bad_prop.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "simulate",
        "failing simulate let property must fail at simulate: {rep}"
    );

    // Parse-time rejections (#70): `let result`, duplicate `let`, `- Given` after `let`.
    for (name, block) in [
        ("let_result", "- `let result = roll(1)`\n- `result >= 1`"),
        (
            "dup_let",
            "- `let a = roll(1)`\n- `let a = roll(2)`\n- `a >= 1`",
        ),
        (
            "given_after_let",
            "- `let a = roll(1)`\n- Given `clock == 0`\n- `a >= 1`",
        ),
    ] {
        let md = format!(
            "# sim_let\n## Permissions\n- Allow: `alloc`, `rng`, `db`\n## Behavior\n### `roll(x: int) -> int`\n#### Simulate (4 seeds)\n{block}\n"
        );
        write_spec_and_mod(&dir, name, &md, trn);
        let (ok, rep) = run_verify_json(&dir, &["verify", "--json", &format!("{name}.trn.v.md")]);
        assert!(
            !ok && rep["stage"] == "parse",
            "{name} must fail at parse: {rep}"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sequence_participants_multi_receiver_resolution_and_errors() {
    let dir = fresh_tmp("seq45");

    // Local workspace module `ledger` referenced by explicit participant binding.
    let ledger_trn =
        "(module ledger (fn record (params (val x i64)) (eff) (ret bool) (body (ret (gt x 0)))))";
    let ledger_spec = "# ledger\n## Permissions\n- Only: `pure`\n## Behavior\n### `record(x: int) -> bool`\n- Returns `result == (x > 0)`\n";
    write_spec_and_mod(&dir, "ledger", ledger_spec, ledger_trn);

    // 1. Valid multi-receiver sequence with unbound external caller `Client`, bound local `Gateway`,
    //    and bound peer `Ledger` + nested call/return.
    let gw_trn = "\
(module gateway
  (fn dispatch (params (val x i64)) (eff) (ret bool) (body (ret (gt x 0))))
  (fn record (params (val x i64)) (eff) (ret bool) (body (ret (gt x 0)))))";
    let gw_spec = r"# gateway
## Permissions
- Only: `pure`
## Behavior
### `dispatch(x: int) -> bool`
- Returns `result == (x > 0)`
### `record(x: int) -> bool`
- Returns `result == (x > 0)`
#### Sequence
```mermaid
sequenceDiagram
  actor Client
  participant Gateway as gateway
  participant Ledger as ledger
  Client->>Gateway: dispatch(1)
  Gateway->>Ledger: record(1)
  Ledger-->>Gateway: true
  Gateway-->>Client: true
```
";
    write_spec_and_mod(&dir, "gateway", gw_spec, gw_trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "gateway.trn.v.md"]);
    assert!(
        ok && rep["passed"] == true,
        "valid multi-receiver sequence: {rep}"
    );

    // 2. Duplicate participant alias fails at `parse`.
    let dup_spec = gw_spec.replace(
        "participant Ledger as ledger",
        "participant Gateway as ledger",
    );
    write_spec_and_mod(&dir, "dup_seq", &dup_spec, gw_trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "dup_seq.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "parse",
        "duplicate participant must fail at parse: {rep}"
    );

    // 3. Missing participant target fails at `dependencies`.
    let missing_spec = gw_spec.replace(
        "participant Ledger as ledger",
        "participant Ledger as no_such/mod",
    );
    write_spec_and_mod(&dir, "miss_seq", &missing_spec, gw_trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "miss_seq.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies",
        "missing participant target must fail at dependencies: {rep}"
    );

    // 4. Unbound multi-receiver sequence (two distinct call targets without `as <Target>`) fails at `dependencies`.
    let unbound_spec = r"# gateway
## Permissions
- Only: `pure`
## Behavior
### `dispatch(x: int) -> bool`
- Returns `result == (x > 0)`
### `record(x: int) -> bool`
- Returns `result == (x > 0)`
#### Sequence
```mermaid
sequenceDiagram
  Client->>Gateway: dispatch(1)
  Gateway->>Ledger: record(1)
  Ledger-->>Gateway: true
  Gateway-->>Client: true
```
";
    write_spec_and_mod(&dir, "unbound_seq", unbound_spec, gw_trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "unbound_seq.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies",
        "unbound multi-receiver sequence must fail at dependencies: {rep}"
    );

    // 5. Ambiguous participant target across two search roots fails at `dependencies`.
    let alt_root = dir.join("alt");
    write_spec_and_mod(&alt_root, "ledger", ledger_spec, ledger_trn);
    let spec_obj = parse_spec(gw_spec).expect("parse gw_spec");
    let mod_obj = terrane::wasm::parse_module(gw_trn).expect("parse gw_trn");
    let cfg = VerifyConfig {
        spec_path: Some(dir.join("gateway.trn.v.md")),
        plate_search_roots: vec![dir.clone(), alt_root],
        ..VerifyConfig::default()
    };
    let amb_rep = verify_module_against_spec(&spec_obj, &mod_obj, &cfg);
    assert!(
        !amb_rep.passed
            && amb_rep
                .failures
                .iter()
                .any(|f| f.stage == "dependencies" && f.message.contains("ambiguous")),
        "ambiguous participant target must fail at dependencies: {amb_rep:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}
