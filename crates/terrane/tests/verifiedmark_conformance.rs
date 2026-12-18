//! Cross-implementation `VerifiedMark` Core v0.2 & WebAssembly Profile (`verifiedmark-wasm/0.2`)
//! conformance test suite.
//!
//! Exercises:
//! 1. The standalone, zero-import portable `plates/compiler/.trn/bootstrap/spec_parser.wasm` linter
//!    (`lint_markdown_spec_self_hosted` in both strict Core and WebAssembly Profile modes),
//! 2. Full Stage-0 + self-hosted `terrane::spec::parse_spec` hydration (`spec_parser.wasm` +
//!    `spec_values.wasm` + `orchestrator.wasm` + `spec_verify.wasm`),
//! 3. End-to-end `terrane lint` CLI (`--profile core|wasm`, `--json`),
//! 4. Live Z3 + Wasm verification of Core v0.2 conformance specs with struct-literal `#### Fuzz`.
//!
//! Runs against the canonical `bradwestness/verifiedmark` conformance corpus (`conformance/valid/`,
//! `conformance/invalid/`, and `conformance/profiles/wasm/`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    BOOTSTRAP_SPEC_PARSER_WASM, lint_markdown_spec_self_hosted, parse_module,
    parse_spec_words_self_hosted,
};

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn resolve_conformance_root() -> PathBuf {
    if let Ok(env_dir) = std::env::var("VERIFIEDMARK_CONFORMANCE_DIR") {
        let p = PathBuf::from(&env_dir);
        assert!(
            p.join("valid").is_dir() && p.join("invalid").is_dir(),
            "VERIFIEDMARK_CONFORMANCE_DIR='{env_dir}' does not contain valid/ and invalid/"
        );
        return p;
    }
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root");
    let sibling = repo_root.join("../verifiedmark/conformance");
    if sibling.join("valid").is_dir() && sibling.join("invalid").is_dir() {
        return sibling;
    }
    let vendored = repo_root.join("tests/conformance/verifiedmark");
    assert!(
        vendored.join("valid").is_dir() && vendored.join("invalid").is_dir(),
        "no VerifiedMark conformance corpus found (checked VERIFIEDMARK_CONFORMANCE_DIR, {}, and {})",
        sibling.display(),
        vendored.display()
    );
    vendored
}

fn collect_md(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("md"))
        .collect();
    files.sort();
    files
}

#[test]
fn verifiedmark_core_valid_fixtures_pass_wasm_linter_and_full_parser() {
    let root = resolve_conformance_root();
    let files = collect_md(&root.join("valid"));
    assert!(
        files.len() >= 6,
        "expected >= 6 valid Core fixtures, got {}",
        files.len()
    );

    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(path).expect("read fixture");
        if let Err(e) = lint_markdown_spec_self_hosted(&text, true).expect("wasm runtime") {
            failures.push(format!(
                "spec_parser.wasm (core) rejected valid/{name}: {e:?}"
            ));
        }
        if let Err(e) = parse_spec_words_self_hosted(&text).expect("wasm runtime") {
            failures.push(format!(
                "spec_parser.wasm (wasm) rejected valid/{name}: {e:?}"
            ));
        }
        if let Err(e) = parse_spec(&text) {
            failures.push(format!("parse_spec rejected valid/{name}: {e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Valid Core conformance failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn verifiedmark_wasm_profile_fixtures_pass_wasm_and_reject_strict_core() {
    let root = resolve_conformance_root();
    let files = collect_md(&root.join("profiles/wasm"));
    assert!(
        !files.is_empty(),
        "expected >= 1 wasm profile conformance fixture"
    );

    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(path).expect("read fixture");
        if let Err(e) = lint_markdown_spec_self_hosted(&text, false).expect("wasm runtime") {
            failures.push(format!(
                "spec_parser.wasm (wasm) rejected profiles/wasm/{name}: {e:?}"
            ));
        }
        if lint_markdown_spec_self_hosted(&text, true)
            .expect("wasm runtime")
            .is_ok()
        {
            failures.push(format!(
                "spec_parser.wasm (strict core) unexpectedly accepted Wasm-profile fixture profiles/wasm/{name}"
            ));
        }
        if let Err(e) = parse_spec(&text) {
            failures.push(format!("parse_spec rejected profiles/wasm/{name}: {e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Wasm profile conformance failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn verifiedmark_core_invalid_fixtures_fail_wasm_linter_and_full_parser() {
    let root = resolve_conformance_root();
    let files = collect_md(&root.join("invalid"));
    assert!(
        files.len() >= 6,
        "expected >= 6 invalid Core fixtures, got {}",
        files.len()
    );

    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(path).expect("read fixture");
        if lint_markdown_spec_self_hosted(&text, true)
            .expect("wasm runtime")
            .is_ok()
        {
            failures.push(format!(
                "spec_parser.wasm (core) unexpectedly accepted invalid/{name}"
            ));
        }
        if parse_spec_words_self_hosted(&text)
            .expect("wasm runtime")
            .is_ok()
        {
            failures.push(format!(
                "spec_parser.wasm (wasm) unexpectedly accepted invalid/{name}"
            ));
        }
        if parse_spec(&text).is_ok() {
            failures.push(format!("parse_spec unexpectedly accepted invalid/{name}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Invalid Core conformance failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn portable_spec_parser_wasm_has_zero_host_imports() {
    // Parse raw Wasm sections and verify section ID 2 (Import) is absent so
    // `spec_parser.wasm` can be embedded directly into any Wasm host (browser,
    // Deno, Node, Python, .NET, Wasmtime) with an empty import object.
    let wasm = BOOTSTRAP_SPEC_PARSER_WASM;
    assert!(wasm.starts_with(b"\0asm"), "missing Wasm magic header");
    let mut i = 8usize;
    let mut saw_import_section = false;
    while i < wasm.len() {
        let sec_id = wasm[i];
        i += 1;
        let mut size = 0usize;
        let mut shift = 0u32;
        loop {
            let b = wasm[i];
            i += 1;
            size |= usize::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        if sec_id == 2 && size > 0 {
            saw_import_section = true;
        }
        i += size;
    }
    assert!(
        !saw_import_section,
        "portable spec_parser.wasm must have zero host imports"
    );
}

#[test]
fn terrane_lint_cli_checks_valid_wasm_and_invalid_verifiedmark_corpora() {
    let root = resolve_conformance_root();

    let ok_core = Command::new(terrane_bin())
        .args([
            "lint",
            root.join("valid").to_str().expect("utf8"),
            "--profile",
            "core",
            "--json",
        ])
        .output()
        .expect("run terrane lint valid core");
    assert!(
        ok_core.status.success(),
        "terrane lint valid core failed: {}",
        String::from_utf8_lossy(&ok_core.stderr)
    );
    let parsed_ok: serde_json::Value =
        serde_json::from_slice(&ok_core.stdout).expect("valid lint JSON");
    assert_eq!(parsed_ok["ok"], true);
    assert_eq!(parsed_ok["profile"], "core");
    assert!(parsed_ok["checked"].as_u64().unwrap_or(0) >= 6);

    let ok_wasm = Command::new(terrane_bin())
        .args([
            "lint",
            root.join("profiles/wasm").to_str().expect("utf8"),
            "--profile",
            "wasm",
            "--json",
        ])
        .output()
        .expect("run terrane lint wasm profile");
    assert!(
        ok_wasm.status.success(),
        "terrane lint wasm profile failed: {}",
        String::from_utf8_lossy(&ok_wasm.stderr)
    );

    let bad_core = Command::new(terrane_bin())
        .args([
            "lint",
            root.join("invalid").to_str().expect("utf8"),
            "--profile",
            "core",
            "--json",
        ])
        .output()
        .expect("run terrane lint invalid core");
    assert!(
        !bad_core.status.success(),
        "terrane lint invalid must exit non-zero"
    );
    let parsed_bad: serde_json::Value =
        serde_json::from_slice(&bad_core.stdout).expect("valid invalid lint JSON");
    assert_eq!(parsed_bad["ok"], false);
    assert!(parsed_bad["failed"].as_u64().unwrap_or(0) >= 6);
    assert_eq!(
        parsed_bad["failed"].as_u64(),
        parsed_bad["checked"].as_u64(),
        "every invalid fixture must fail: {parsed_bad}"
    );
}

fn read_conformance_fixture(root: &Path, stem: &str) -> String {
    let vmd = root.join(format!("{stem}.v.md"));
    if vmd.exists() {
        return fs::read_to_string(&vmd).unwrap_or_else(|e| panic!("read {}: {e}", vmd.display()));
    }
    let md = root.join(format!("{stem}.md"));
    fs::read_to_string(&md).unwrap_or_else(|e| panic!("read {}: {e}", md.display()))
}

#[test]
fn verifiedmark_core_fixtures_verify_end_to_end_with_z3_and_struct_fuzz() {
    let root = resolve_conformance_root();

    // 1. `01_pure_contracts.(v.)md` verified verbatim against a pure Terrane implementation.
    let refund_spec_text = read_conformance_fixture(&root, "valid/01_pure_contracts");
    let refund_spec = parse_spec(&refund_spec_text).expect("parse 01_pure_contracts");
    let refund_mod = parse_module(
        "(module Orders/RefundRules
           (fn can_refund
             (params (val amount_cents i64) (val captured_cents i64) (val refunded_cents i64))
             (eff)
             (ret bool)
             (body
               (ret (and (gt amount_cents 0) (le amount_cents (sub captured_cents refunded_cents)))))))",
    )
    .expect("parse Orders/RefundRules");
    let refund_rep =
        verify_module_against_spec(&refund_spec, &refund_mod, &VerifyConfig::default());
    assert!(
        refund_rep.passed,
        "Orders/RefundRules must satisfy 01_pure_contracts verbatim: {:?}",
        refund_rep.failures
    );
    assert_eq!(refund_rep.scenarios_passed, 3);

    // 2. `02_invariants_and_fuzz.v.md` verified VERBATIM with `- Only: pure` via Terrane's
    // zero-allocation WebAssembly 2.0 multi-value value-struct ABI (`0 B` arena memory):
    // proves `## Constants`, `## Invariants`, table cases, AND live struct-literal `#### Fuzz`
    // (`increment(Counter { value: v }, d).value >= v`).
    let counter_spec_text = read_conformance_fixture(&root, "valid/02_invariants_and_fuzz");
    let counter_spec = parse_spec(&counter_spec_text).expect("parse 02_invariants_and_fuzz");
    let counter_mod = parse_module(
        "(module Core/Counter
           (struct Counter (field value i64))
           (fn increment
             (params (val c Counter) (val delta i64))
             (eff)
             (ret Counter)
             (body
               (let cur (get c value))
               (if (gt delta (sub 1000 cur))
                 (then (ret (new Counter 1000)))
                 (else (ret (new Counter (add cur delta))))))))",
    )
    .expect("parse Core/Counter module");
    let counter_rep =
        verify_module_against_spec(&counter_spec, &counter_mod, &VerifyConfig::default());
    assert!(
        counter_rep.passed,
        "Core/Counter must satisfy 02_invariants_and_fuzz verbatim in pure mode: {:?}",
        counter_rep.failures
    );
    assert_eq!(
        counter_rep.peak_arena_bytes, 0,
        "pure value-struct Core/Counter must allocate 0 arena bytes"
    );
    assert!(
        counter_rep.scenarios_passed >= 27,
        "expected 2 table rows + 25 fuzz runs >= 27 scenarios, got {}",
        counter_rep.scenarios_passed
    );

    // 3. `07_bitwise_contracts.v.md` verified VERBATIM under default `Overflow: checked`
    // (bijective `int2bv(s64_of_bv(x)) -> x` and `(= (s64_of_bv x) (s64_of_bv y)) -> (= x y)`
    // cancellation proves `(1 << result) == v`, `(result & mask) == result`, and bitwise fuzz).
    let bit_spec_text = read_conformance_fixture(&root, "valid/07_bitwise_contracts");
    let bit_spec = parse_spec(&bit_spec_text).expect("parse 07_bitwise_contracts");
    let bit_mod = parse_module(
        "(module Core/BitMath
           (fn pow2_shift
             (params (val v i64))
             (eff)
             (ret i64)
             (body
               (if (le v 1) (then (ret -1)))
               (let_mut k 1)
               (while
                 (inv (and (ge k 1) (le k 63)))
                 (decreases (sub 63 k))
                 (le k 62)
                 (if (eq (shl 1 k) v) (then (ret k)))
                 (set k (add k 1)))
               (ret -1)))
           (fn align_down_pow2
             (params (val n i64) (val mask i64))
             (eff)
             (ret i64)
             (body (ret (band n mask)))))",
    )
    .expect("parse Core/BitMath");
    let bit_rep = verify_module_against_spec(&bit_spec, &bit_mod, &VerifyConfig::default());
    assert!(
        bit_rep.passed,
        "Core/BitMath must satisfy 07_bitwise_contracts verbatim: {:?}",
        bit_rep.failures
    );
    assert!(
        bit_rep.scenarios_passed >= 38,
        "expected 8 table rows + 30 bitwise fuzz runs >= 38 scenarios, got {}",
        bit_rep.scenarios_passed
    );
}

#[test]
fn verifiedmark_clock_fs_absent_http_timeout_stdout_contains_and_simulate_givens() {
    let spec_md = r#"# Core/HostDemo

## Permissions
- Only: `alloc, io, clock, rng, fs, http, db`

## Behavior

### `check_env(url: bytes) -> int`

#### Scenario: virtual clock, advance_clock, fs is absent, http timeout, stdout contains
- Given `clock = "2026-01-01T00:00:00Z"`
- Given `fs["/tmp/lock"] is absent`
- Given `http POST "https://api.example/charge" -> timeout`
- When `check_env("https://api.example/charge")`
- Then `returns == 1767225600000`
- Then `stdout contains "timeout:504"`
- Then `http POST "https://api.example/charge" was called`
- When `advance_clock(6m)`
- When `check_env("https://api.example/charge")`
- Then `returns == 1767225960000`

### `sim_probe(tag: int) -> int`

#### Simulate (5 seeds, seed_start: 100)
- Given `clock = "2026-01-01T00:00:00Z"`
- Given `db["ready"] = "yes"`
- `sim_probe(1) >= 1767225600000`
"#;

    let module_src = r#"(module Core/HostDemo
      (fn check_env
        (params (ref url bytes))
        (eff alloc io clock fs http)
        (ret i64)
        (body
          (if (host fs.exists "/tmp/lock") (then (ret -1)))
          (let _body (host http.post url "ping"))
          (let st (host http.last_status))
          (if (eq st 504)
            (then (do (host io.write_bytes "event=timeout:504\n")))
            (else (do (host io.write_bytes "event=other\n"))))
          (ret (host clock.now))))
      (fn sim_probe
        (params (val tag i64))
        (eff alloc clock rng db)
        (ret i64)
        (body
          (if (not (host db.has "ready")) (then (ret -1)))
          (let r (band (host rng.next_i64) 255))
          (ret (add (host clock.now) (add tag r))))))"#;

    let spec = parse_spec(spec_md).expect("parse Core HostDemo spec");
    let module = parse_module(module_src).expect("parse Core HostDemo module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(
        rep.passed,
        "Core HostDemo should pass all clock/fs/http/stdout/simulate checks: {:?}",
        rep.failures
    );
    assert_eq!(
        rep.scenarios_passed, 6,
        "1 stateful scenario + 5 simulate seeds"
    );

    // Negative parse checks mandated by VerifiedMark Core v0.2 §8.3 / §8.5:
    let bad_sim_seed = "# Bad/SimSeed\n## Behavior\n### `f(x: int) -> int`\n#### Simulate (3 seeds)\n- Given `seed = 42`\n- `f(1) == 1`\n";
    assert!(
        parse_spec(bad_sim_seed).is_err(),
        "Given seed = ... must be rejected inside #### Simulate"
    );

    let bad_sim_order = "# Bad/SimOrder\n## Behavior\n### `f(x: int) -> int`\n#### Simulate (3 seeds)\n- `f(1) == 1`\n- Given `clock = \"2026-01-01T00:00:00Z\"`\n";
    assert!(
        parse_spec(bad_sim_order).is_err(),
        "Given after a property rule bullet must be rejected inside #### Simulate"
    );

    let bad_clock = "# Bad/Clock\n## Behavior\n### `f() -> int`\n#### Scenario: bad\n- Given `clock = \"2026-13-40T99:00:00Z\"`\n- When `f()`\n- Then `returns == 0`\n";
    assert!(
        parse_spec(bad_clock).is_err(),
        "invalid RFC 3339 timestamp must be rejected"
    );

    let bad_dur = "# Bad/Dur\n## Behavior\n### `f() -> int`\n#### Scenario: bad\n- When `advance_clock(10x)`\n- When `f()`\n- Then `returns == 0`\n";
    assert!(
        parse_spec(bad_dur).is_err(),
        "invalid advance_clock duration unit must be rejected"
    );
}

fn assert_valid_verifiedmark_report_v0_2(val: &serde_json::Value) {
    let allowed_top = [
        "schema_version",
        "profile",
        "tool",
        "passed",
        "stage",
        "message",
        "summary",
        "diagnostics",
        "digests",
        "reports",
        "extensions",
    ];
    let allowed_stages = [
        "parse",
        "dependencies",
        "check",
        "capabilities",
        "export",
        "proof",
        "budget",
        "scenario",
        "simulate",
        "coverage",
        "mutation",
        "tool",
    ];
    let obj = val.as_object().expect("report root must be JSON object");
    for k in obj.keys() {
        assert!(
            allowed_top.contains(&k.as_str()),
            "unexpected top-level key '{k}' (additionalProperties: false)"
        );
    }
    if let Some(digests) = obj.get("digests") {
        let map = digests.as_object().expect("digests must be JSON object");
        for (path, digest) in map {
            let s = digest.as_str().expect("digest must be string");
            let hex = s
                .strip_prefix("sha256:")
                .or_else(|| s.strip_prefix("blake3:"))
                .unwrap_or_else(|| {
                    panic!("digest for '{path}' must use sha256:/blake3: prefix: {s}")
                });
            assert!(
                hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "digest for '{path}' must be 64 lowercase hex chars: {s}"
            );
        }
    }
    assert_eq!(val["schema_version"], "verifiedmark-report/0.2");
    assert_eq!(val["profile"], "verifiedmark-wasm/0.2");
    assert_eq!(val["tool"]["name"], "terrane");
    assert_ne!(val["tool"]["version"].as_str().unwrap_or(""), "");
    let passed = val["passed"].as_bool().expect("passed bool");
    let stage = val["stage"].as_str().expect("stage string");
    if passed {
        assert_eq!(stage, "ok");
    } else {
        assert!(
            allowed_stages.contains(&stage),
            "invalid failing stage '{stage}'"
        );
    }
    assert_ne!(val["message"].as_str().unwrap_or(""), "");
    let diags = val["diagnostics"].as_array().expect("diagnostics array");
    if !passed {
        assert!(!diags.is_empty(), "failed report must have >= 1 diagnostic");
    }
    for d in diags {
        let ds = d["stage"].as_str().expect("diagnostic stage");
        assert!(
            allowed_stages.contains(&ds),
            "invalid diagnostic stage '{ds}'"
        );
        assert_ne!(d["message"].as_str().unwrap_or(""), "");
    }
}

#[test]
fn terrane_verify_json_conforms_to_verifiedmark_report_v0_2() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");

    // 1. Passing single-file report.
    let ok_out = Command::new(terrane_bin())
        .current_dir(repo_root)
        .args(["verify", "plates/examples/arena_sum.trn.v.md", "--json"])
        .output()
        .expect("run terrane verify --json");
    assert!(
        ok_out.status.success(),
        "verify ok failed: {}",
        String::from_utf8_lossy(&ok_out.stderr)
    );
    let ok_json: serde_json::Value =
        serde_json::from_slice(&ok_out.stdout).expect("parse passing verifiedmark-report/0.2");
    assert_valid_verifiedmark_report_v0_2(&ok_json);
    assert_eq!(ok_json["passed"], true);
    assert!(ok_json["summary"]["proofs_proved"].as_u64().unwrap_or(0) >= 1);

    // 2. Passing directory report.
    let dir_out = Command::new(terrane_bin())
        .current_dir(repo_root)
        .args(["verify", "plates/greeter", "--json"])
        .output()
        .expect("run terrane verify dir --json");
    assert!(
        dir_out.status.success(),
        "verify dir failed: {}",
        String::from_utf8_lossy(&dir_out.stderr)
    );
    let dir_json: serde_json::Value =
        serde_json::from_slice(&dir_out.stdout).expect("parse dir verifiedmark-report/0.2");
    assert_valid_verifiedmark_report_v0_2(&dir_json);
    assert_eq!(dir_json["passed"], true);

    // 3. Failing Z3 proof report (must include witness + non-empty diagnostics).
    let tmp = std::env::temp_dir().join(format!("terrane_vm_report_{}", std::process::id()));
    let _ = fs::create_dir_all(tmp.join(".trn"));
    let bad_spec = tmp.join("fail_proof.trn.v.md");
    let bad_mod = tmp.join(".trn/fail_proof.trn");
    fs::write(
        &bad_spec,
        "# fail_proof\n## Permissions\n- Only: `pure`\n## Behavior\n### `inc(x: int) -> int`\n- Given `0 <= x <= 10`\n- Returns `result > x`\n",
    )
    .expect("write bad spec");
    fs::write(
        &bad_mod,
        "(module fail_proof (fn inc (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
    )
    .expect("write bad mod");
    let fail_out = Command::new(terrane_bin())
        .current_dir(repo_root)
        .args(["verify", bad_spec.to_str().expect("utf8"), "--json"])
        .output()
        .expect("run failing terrane verify --json");
    assert!(
        !fail_out.status.success(),
        "failing spec must exit non-zero"
    );
    let fail_json: serde_json::Value =
        serde_json::from_slice(&fail_out.stdout).expect("parse failing verifiedmark-report/0.2");
    assert_valid_verifiedmark_report_v0_2(&fail_json);
    assert_eq!(fail_json["passed"], false);
    assert_eq!(fail_json["stage"], "proof");
    assert!(
        fail_json.get("witness").is_none(),
        "top-level witness is forbidden in v0.2"
    );
    assert_eq!(fail_json["diagnostics"][0]["witness"]["kind"], "smt");

    // 4. Parse error report via `--json`.
    let parse_bad = tmp.join("bad_parse.trn.v.md");
    fs::write(&parse_bad, "not a heading\n").expect("write parse bad");
    let parse_out = Command::new(terrane_bin())
        .current_dir(repo_root)
        .args(["verify", parse_bad.to_str().expect("utf8"), "--json"])
        .output()
        .expect("run parse-error terrane verify --json");
    assert!(
        !parse_out.status.success(),
        "parse error must exit non-zero"
    );
    let parse_json: serde_json::Value =
        serde_json::from_slice(&parse_out.stdout).expect("parse-error verifiedmark-report/0.2");
    assert_valid_verifiedmark_report_v0_2(&parse_json);
    assert_eq!(parse_json["passed"], false);
    assert_eq!(parse_json["stage"], "parse");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn verifiedmark_fuzz_refutation_reports_scenario_with_replay_witness() {
    let tmp = std::env::temp_dir().join(format!("terrane_vm_fuzz_{}", std::process::id()));
    fs::create_dir_all(tmp.join(".trn")).expect("create paired workspace");
    let spec = tmp.join("limit.trn.v.md");
    let markdown = "# limit\n## Permissions\n- Only: `pure`\n## Behavior\n\
                    ### `within_limit(value: i64) -> bool`\n\
                    - Returns `result == (value <= 7)`\n\
                    #### Fuzz (2 runs, `value`: int(6..=8))\n\
                    - `within_limit(value) == (value == 7)`\n";
    fs::write(&spec, markdown).expect("write fuzz spec");
    fs::write(
        tmp.join(".trn/limit.trn"),
        "(module limit (fn within_limit (params (val value i64)) (eff) (ret bool) (body (ret (le value 7)))))",
    )
    .expect("write paired implementation");
    let verification = Command::new(terrane_bin())
        .args(["verify", "--json"])
        .arg(&spec)
        .output()
        .expect("run CLI verification");
    assert_eq!(verification.status.code(), Some(1));
    let report: serde_json::Value =
        serde_json::from_slice(&verification.stdout).expect("report JSON");
    assert_valid_verifiedmark_report_v0_2(&report);
    assert_eq!(report["stage"], "scenario");
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["stage"], "scenario");
    assert_eq!(diagnostic["witness"]["kind"], "fuzz");
    assert!(diagnostic["witness"]["seed"].as_u64().is_some());
    assert_eq!(diagnostic["witness"]["inputs"]["value"], "6");

    fs::write(
        &spec,
        format!(
            "{markdown}\n## Expect Failure\n- Stage: `scenario`\n- Contains: `property falsified`\n"
        ),
    )
    .expect("write expected failure");
    let expected = Command::new(terrane_bin())
        .arg("test")
        .arg(&spec)
        .output()
        .expect("run CLI test");
    assert!(
        expected.status.success(),
        "expected scenario failure: {}",
        String::from_utf8_lossy(&expected.stderr)
    );

    let (contract, _) = markdown
        .split_once("#### Fuzz")
        .expect("fixture contains fuzz");
    fs::write(
        &spec,
        format!(
            "{contract}\n| value | returns | seed |\n| --- | --- | --- |\n| 7 | false | 21 |\n"
        ),
    )
    .expect("write wrong table example");
    let example = Command::new(terrane_bin())
        .args(["verify", "--json"])
        .arg(&spec)
        .output()
        .expect("verify wrong example");
    fs::remove_dir_all(&tmp).expect("remove paired workspace");
    assert_eq!(example.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&example.stdout).expect("report JSON");
    assert_valid_verifiedmark_report_v0_2(&report);
    assert_eq!(report["stage"], "scenario");
    assert_eq!(report["diagnostics"][0]["witness"]["seed"], 21);
}

#[test]
fn verifiedmark_v02_strict_aliases_and_new_constructs() {
    // 1. Removed 0.1 aliases must be rejected in both core and wasm modes.
    for bad_spec in [
        "# a\n## Permissions\n- Allows: `alloc`\n",
        "# a\n## Permissions\n- Denies: `net`\n",
        "# a\n## Permissions\n- Forbid: `net`\n",
        "# a\n## Permissions\n- no net\n",
        "# a\n## Permissions\n- Only: `console`\n",
        "# a\n## Permissions\n- Only: `none`\n",
        "# a\n## Permissions\n- Only: `memory`\n",
        "# a\n## Permissions\n- Only: `time`\n",
        "# a\n## Permissions\n- Only: `filesystem`\n",
        "# a\n## Limits\n- SMT mode: checked\n",
        "# a\n## Limits\n- Arithmetic: checked\n",
        "# a\n## Limits\n- Overflow: int\n",
        "# a\n## Limits\n- Overflow: bv64\n",
        "# a\n## Limits\n- Overflow: wrapping\n",
        "# a\n## Limits\n- Preset: standard\n",
        "# a\n## Limits\n- Profile: strict\n",
        "# a\n## Limits\n- Wasm: <= 4 KB\n",
        "# a\n## Limits\n- Arena: <= 4 KB\n",
        "# a\n## Limits\n- Instructions: <= 100\n",
        "# a\n## States\n```mermaid\nstateDiagram-v2\n  [*] --> A\n```\n",
        "# a\n## Behavior\n### `f(x: int) -> int`\n- Given `result > 0`\n",
        "# a\n## Behavior\n### `f(x: int) -> int`\n- When `result > 0`, returns `result == x`\n",
        "# a\n## Implements\n- `Foo` : `bar/baz`\n## Interface\n### `f() -> bool`\n",
        "# a\n## Implements\n- `bar/baz`\n## Tests\n### `t() -> bool`\n",
        "# a\n## Bindings\n- `a/i` = `a/x`\n- `a/i` = `a/y`\n",
        "# a\n## Imports\n- `evil` from `/etc/passwd`\n",
        "# a\n## Imports\n- `evil` from ` ../foo.v.md`\n",
        "# a\n## Imports\n- `evil` from `C:\\foo.v.md`\n",
        "# a\n## Imports\n- `evil` from `a\x01b.v.md`\n",
    ] {
        assert!(
            lint_markdown_spec_self_hosted(bad_spec, false)
                .expect("wasm")
                .is_err(),
            "expected wasm linter to reject:\n{bad_spec}"
        );
    }

    // 2. Removed 0.1 inline type aliases rejected by full parser.
    for bad_ty in ["float", "void", "buffer", "list", "str", "text"] {
        let s = format!("# a\n## Behavior\n### `f(x: {bad_ty}) -> int`\n");
        assert!(
            parse_spec(&s).is_err(),
            "expected type '{bad_ty}' to be rejected"
        );
    }

    // 3. New 0.2 constructs accepted (including `bv` in core_only, `## State Machine`, `#<hex>` pin, version tag, hyphenated namespace, qualified binding RHS).
    let core_ok = "# my-app/rules v1\n## Permissions\n- Only: `pure`\n## Limits\n- Overflow: bv\n## Implements\n- `MyType` : `my-app/iface`\n## Imports\n- `p` from `../other/p.v.md`\n- `../w/c.wasm.v.md` (allow: `pure`)\n## State Machine\n- Verify: `step`\n```mermaid\nstateDiagram-v2\n  [*] --> Idle\n```\n## Behavior\n### `step(s: int) -> int`\n- Given `s >= 0`\n- Returns `result >= 0`\n";
    assert!(
        lint_markdown_spec_self_hosted(core_ok, true)
            .expect("wasm")
            .is_ok(),
        "core_ok should pass strict Core 0.2 linter"
    );
    let wasm_ok = "# app/api\n## Dependencies\n- `std/html` #a1b2c3d4 (allow: `alloc`)\n## Bindings\n- `app/iface` = `app/impl_mod::ConcreteType`\n## Behavior\n### `f(s: string) -> bool`\n- Returns `true`\n";
    assert!(
        lint_markdown_spec_self_hosted(wasm_ok, false)
            .expect("wasm")
            .is_ok(),
        "wasm_ok should pass Wasm 0.2 linter"
    );
}

fn lower_inline_expr_self_hosted(
    input: &str,
) -> Result<Result<String, String>, terrane::wasm::RuntimeError> {
    let bytes = terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_ORCHESTRATOR_WASM,
        "lower_inline_expr",
        &[terrane::wasm::WasmArg::Bytes(input.as_bytes())],
        terrane::wasm::OutputKind::Bytes,
        &terrane::wasm::RunConfig {
            fuel_limit: 5_000_000,
            ..terrane::wasm::RunConfig::default()
        },
    )?
    .output_bytes
    .unwrap_or_default();
    if bytes.first() == Some(&0) {
        return Ok(Err(String::from_utf8_lossy(&bytes[1..]).into_owned()));
    }
    Ok(Ok(String::from_utf8(bytes).expect("valid utf8")))
}

#[test]
fn verifiedmark_v02_expr_ops_escapes_and_fail_closed_verification() {
    // 4. Inline expression operators, precedence, hex literals, and `if c then a else b`.
    for bad_expr in ["a && b", "a || b", "a => b", "!a", "is(x, Ok)"] {
        assert!(
            lower_inline_expr_self_hosted(bad_expr)
                .expect("wasm")
                .is_err(),
            "expected removed operator '{bad_expr}' to be rejected"
        );
    }
    assert_eq!(
        lower_inline_expr_self_hosted("a implies b implies c")
            .expect("wasm")
            .expect("ok"),
        "(implies a (implies b c))"
    );
    assert_eq!(
        lower_inline_expr_self_hosted("flag == x > 0")
            .expect("wasm")
            .expect("ok"),
        "(eq flag (gt x 0))"
    );
    assert_eq!(
        lower_inline_expr_self_hosted("if x > 0 then x else -x")
            .expect("wasm")
            .expect("ok"),
        "(select (gt x 0) x (neg x))"
    );
    assert_eq!(
        lower_inline_expr_self_hosted("x & 0xFF == 0")
            .expect("wasm")
            .expect("ok"),
        "(eq (band x 255) 0)"
    );
    assert_eq!(
        lower_inline_expr_self_hosted("x is not Err")
            .expect("wasm")
            .expect("ok"),
        "(not (is x Err))"
    );

    // 5. `## Imports` and `## Implements` fail closed at the `dependencies` verification stage.
    for (label, section) in [
        ("imports", "## Imports\n- `p` from `../other/p.v.md`\n"),
        ("implements", "## Implements\n- `T` : `other/iface`\n"),
    ] {
        let md = format!(
            "# demo/m\n## Permissions\n- Only: `pure`\n{section}## Behavior\n### `f() -> int`\n- Returns `result == 1`\n"
        );
        let spec = parse_spec(&md).expect("parse spec with v0.2 section");
        let m = parse_module("(module demo/m (fn f (params) (eff) (ret i64) (body (ret 1))))")
            .expect("parse mod");
        let rep = verify_module_against_spec(&spec, &m, &VerifyConfig::default());
        assert!(!rep.passed, "{label} must fail closed during verification");
        assert!(
            rep.failures.iter().any(|f| f.stage == "dependencies"),
            "{label} must fail at dependencies stage: {:?}",
            rep.failures
        );
    }

    // 6. `\uXXXX` escape support in example table strings.
    let uni_src = "# demo/u\n## Behavior\n### `f(s: string) -> int`\n| s | returns |\n| --- | --- |\n| \"\\u0041\\u00e9\" | 3 |\n";
    let uni_spec = parse_spec(uni_src).expect("parse unicode escape");
    let unicode_module = parse_module(
        "(module demo/u (fn f (params (ref s bytes)) (eff) (ret i64) (body (ret (len s)))))",
    )
    .expect("parse mod");
    let uni_rep = verify_module_against_spec(&uni_spec, &unicode_module, &VerifyConfig::default());
    assert!(
        uni_rep.passed,
        "unicode escape should verify: {:?}",
        uni_rep.failures
    );
}
