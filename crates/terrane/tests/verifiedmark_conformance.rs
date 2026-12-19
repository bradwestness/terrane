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
        "evidence",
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
    assert_eq!(val["schema_version"], "verifiedmark-report/0.3");
    assert_eq!(val["profile"], "verifiedmark-wasm/0.3");
    if let Some(evs) = obj.get("evidence") {
        let arr = evs.as_array().expect("evidence must be JSON array");
        for ev in arr {
            assert_eq!(ev["core"], "verifiedmark-core/0.3");
            assert_eq!(ev["profile"], "verifiedmark-wasm/0.3");
            assert!(ev["spec"].is_string() && ev["spec_digest"].is_string());
            assert!(ev["effective_policy"]["overflow"].is_string());
            assert!(ev["effective_policy"]["permissions"]["mode"].is_string());
            assert!(ev["checked_inputs"].is_object());
            assert!(ev["eligible"].is_boolean());
        }
    }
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

fn fresh_vm_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane_vm02_{tag}_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    fs::create_dir_all(&dir).expect("mkdir temp");
    dir
}

fn run_verify_json(cwd: &Path, args: &[&str]) -> (bool, serde_json::Value) {
    let out = Command::new(terrane_bin())
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run terrane verify --json");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "invalid JSON ({e}); stdout={stdout}\nstderr={}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.success(), val)
}

fn write_spec_and_mod(dir: &Path, stem: &str, spec_md: &str, trn_src: &str) -> PathBuf {
    let spec_path = dir.join(format!("{stem}.trn.v.md"));
    let trn_dir = dir.join(".trn");
    fs::create_dir_all(&trn_dir).expect("mkdir .trn");
    fs::write(&spec_path, spec_md).expect("write spec");
    fs::write(trn_dir.join(format!("{stem}.trn")), trn_src).expect("write trn");
    spec_path
}

fn sha256_prefixed(data: &[u8]) -> String {
    let hex = terrane::wasm::call_cli_bytes(
        "sha256_hex",
        &[terrane::wasm::WasmArg::Bytes(data)],
        50_000_000,
    )
    .expect("sha256_hex");
    format!("sha256:{}", String::from_utf8(hex).expect("hex utf8"))
}

#[test]
fn verifiedmark_v02_structured_witnesses_example_stateful_fsm_and_range_fuzz() {
    let dir = fresh_vm_temp_dir("witnesses");

    // 1. Example table failure includes structured `inputs` map + `seed`.
    let ex_spec = "# ex_mod\n## Permissions\n- Only: `pure`\n## Behavior\n### `add1(x: int) -> int`\n- Returns `result == x + 1`\n\n| x | returns |\n| --- | --- |\n| 5 | 99 |\n";
    let ex_mod =
        "(module ex_mod (fn add1 (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))";
    write_spec_and_mod(&dir, "ex_mod", ex_spec, ex_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "ex_mod.trn.v.md"]);
    assert!(!ok && rep["stage"] == "scenario", "ex_mod: {rep}");
    let w = &rep["diagnostics"][0]["witness"];
    assert_eq!(w["kind"], "scenario");
    assert_eq!(w["seed"], 0);
    assert_eq!(w["inputs"]["x"], "5");

    // 2. Single-variable range `#### Fuzz` failure emits `stage: "scenario"` + `witness.kind: "fuzz"`.
    let fz_spec = "# fz_mod\n## Permissions\n- Only: `pure`\n## Behavior\n### `id(n: int) -> int`\n- Returns `result == n`\n#### Fuzz (10 runs, `n`: int(0..=5))\n- `id(n) > 10`\n";
    let fz_mod = "(module fz_mod (fn id (params (val n i64)) (eff) (ret i64) (body (ret n))))";
    write_spec_and_mod(&dir, "fz_mod", fz_spec, fz_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "fz_mod.trn.v.md"]);
    assert!(!ok && rep["stage"] == "scenario", "fz_mod: {rep}");
    let w = &rep["diagnostics"][0]["witness"];
    assert_eq!(w["kind"], "fuzz");
    assert!(
        w["inputs"]["n"].is_string(),
        "fuzz witness missing inputs: {w}"
    );
    assert!(w["seed"].is_number(), "fuzz witness missing seed: {w}");

    // 3. Stateful `#### Scenario:` failure emits structured `witness` with `seed`.
    let sf_spec = "# sf_mod\n## Permissions\n- Only: `alloc, db`\n## Behavior\n### `put_k() -> int`\n#### Scenario: bad expectation\n- Given `seed = 42`\n- When `put_k()`\n- Then `returns == 999`\n";
    let sf_mod = "(module sf_mod (fn put_k (params) (eff alloc db) (ret i64) (body (let _ok (host db.put \"k\" \"v\")) (ret 1))))";
    write_spec_and_mod(&dir, "sf_mod", sf_spec, sf_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "sf_mod.trn.v.md"]);
    assert!(!ok && rep["stage"] == "scenario", "sf_mod: {rep}");
    assert_eq!(rep["diagnostics"][0]["witness"]["kind"], "scenario");
    assert_eq!(rep["diagnostics"][0]["witness"]["seed"], 42);

    // 4. `#### State Machine` failure emits `witness.kind == "fsm"` with `state`, `event`, `seed`.
    let fsm_spec = "# fsm_mod\n## Permissions\n- Only: `pure`\n## Behavior\n### `step(s: St, e: Ev) -> int`\n#### State Machine\n```mermaid\nstateDiagram-v2\n  [*] --> A\n  A --> B : Go\n  B --> [*]\n```\n";
    let fsm_mod = "(module fsm_mod (enum St (variant A) (variant B)) (enum Ev (variant Go)) (fn step (params (val s St) (val e Ev)) (eff) (ret i64) (body (ret 1))))";
    write_spec_and_mod(&dir, "fsm_mod", fsm_spec, fsm_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "fsm_mod.trn.v.md"]);
    assert!(!ok && rep["stage"] == "scenario", "fsm_mod: {rep}");
    let w = &rep["diagnostics"][0]["witness"];
    assert_eq!(w["kind"], "fsm");
    assert_eq!(w["inputs"]["state"], "B");
    assert_eq!(w["inputs"]["event"], "Go");
    assert_eq!(w["seed"], 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verifiedmark_v02_topology_maps_to_dependencies_stage() {
    let dir = fresh_vm_temp_dir("topology");
    let spec = "# topo_mod\n## Permissions\n- Only: `pure`\n## Topology\n```mermaid\nflowchart LR\n  topo_mod -->|alloc| fake_dep\n```\n## Behavior\n### `f() -> int`\n- Returns `result == 1`\n";
    let trn = "(module topo_mod (fn f (params) (eff) (ret i64) (body (ret 1))))";
    write_spec_and_mod(&dir, "topo_mod", spec, trn);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "topo_mod.trn.v.md"]);
    assert!(!ok, "mismatched topology must fail");
    assert_eq!(rep["stage"], "dependencies", "rep: {rep}");
    assert_eq!(rep["diagnostics"][0]["stage"], "dependencies", "rep: {rep}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verifiedmark_v02_module_level_state_machine_with_verify() {
    let dir = fresh_vm_temp_dir("h2_fsm");
    let spec = "# h2_fsm\n## Permissions\n- Only: `pure`\n## State Machine\n- Verify: `step`\n```mermaid\nstateDiagram-v2\n  [*] --> A\n  A --> B : Go\n  B --> [*]\n```\n## Behavior\n### `step(s: St, e: Ev) -> int`\n";
    let ok_mod = "(module h2_fsm (enum St (variant A) (variant B)) (enum Ev (variant Go)) (fn step (params (val s St) (val e Ev)) (eff) (ret i64) (body (match s (case A (ret 1)) (case B (ret -1))))))";
    write_spec_and_mod(&dir, "h2_fsm", spec, ok_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "h2_fsm.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "h2_fsm ok: {rep}");

    let bad_mod = "(module h2_fsm (enum St (variant A) (variant B)) (enum Ev (variant Go)) (fn step (params (val s St) (val e Ev)) (eff) (ret i64) (body (ret 1))))";
    write_spec_and_mod(&dir, "h2_fsm", spec, bad_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "h2_fsm.trn.v.md"]);
    assert!(!ok && rep["stage"] == "scenario", "h2_fsm bad: {rep}");
    assert_eq!(rep["diagnostics"][0]["witness"]["kind"], "fsm");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verifiedmark_v02_expect_failure_rejects_inconclusive_and_unit_auto_tests() {
    // 1. Inconclusive solver timeout/unknown must NOT satisfy `## Expect Failure`.
    let exp = terrane::spec::ExpectFailure {
        stage: "proof".to_owned(),
        contains: None,
    };
    let timeout_rep = terrane::spec::VerifyReport::empty(
        "t".to_owned(),
        "t".to_owned(),
        false,
        vec![terrane::spec::VerifyFailure::new(
            "proof",
            "f (postcondition) failed (solver timeout/unknown): postcondition at 1:1",
        )],
    );
    let (matched, fails) = terrane::spec::eval_expect_failure(&exp, &timeout_rep);
    assert!(
        !matched && !fails.is_empty(),
        "inconclusive timeout must not pass Expect Failure"
    );

    // 2. Zero-arg `() -> unit` exports in `## Tests` are auto-executed by `terrane test`.
    let dir = fresh_vm_temp_dir("unit_tests");
    let tdir = dir.join("tests");
    fs::create_dir_all(&tdir).expect("mkdir tests");
    let ok_spec =
        "# u_ok\n## Permissions\n- Only: `pure`\n## Tests\n### `test_unit_pass() -> unit`\n";
    let ok_mod = "(module u_ok (fn test_unit_pass (params) (eff) (ret unit) (body (ret unit))))";
    write_spec_and_mod(&tdir, "u_ok", ok_spec, ok_mod);
    let out = Command::new(terrane_bin())
        .current_dir(&dir)
        .args(["test", "--json", "tests/u_ok.trn.v.md"])
        .output()
        .expect("run terrane test");
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert!(
        out.status.success() && val["passed"] == true,
        "unit ok: {val}"
    );
    assert_eq!(
        val["tests_passed"], 1,
        "expected 1 auto-executed unit test: {val}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verifiedmark_v02_report_emits_sha256_digests_and_wit_aggregates() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rel = "plates/examples/ring_math.trn.v.md";
    let (ok, rep) = run_verify_json(&repo_root, &["verify", "--json", rel]);
    assert!(ok, "ring_math verify failed: {rep}");
    let expected = sha256_prefixed(&fs::read(repo_root.join(rel)).expect("read ring_math"));
    assert_eq!(rep["digests"][rel], expected, "digests mismatch: {rep}");

    let wit_fsm = Command::new(terrane_bin())
        .current_dir(&repo_root)
        .args(["wit", "plates/examples/order_fsm.trn.v.md"])
        .output()
        .expect("terrane wit order_fsm");
    assert!(wit_fsm.status.success());
    let s_fsm = String::from_utf8_lossy(&wit_fsm.stdout);
    assert!(s_fsm.contains("enum orderstate"), "{s_fsm}");
    assert!(s_fsm.contains("enum orderevent"), "{s_fsm}");
    assert!(s_fsm.contains("variant transitionresult"), "{s_fsm}");

    let wit_geo = Command::new(terrane_bin())
        .current_dir(&repo_root)
        .args(["wit", "plates/examples/geometry.trn.v.md"])
        .output()
        .expect("terrane wit geometry");
    assert!(wit_geo.status.success());
    let s_geo = String::from_utf8_lossy(&wit_geo.stdout);
    assert!(s_geo.contains("record point"), "{s_geo}");
    assert!(s_geo.contains("record rect"), "{s_geo}");
}

#[test]
fn verifiedmark_v02_implements_behavioral_subtyping() {
    let dir = fresh_vm_temp_dir("implements");
    let plates = dir.join("plates/demo");
    fs::create_dir_all(plates.join(".trn")).expect("mkdir plates/demo");
    let iface = "# demo/iface\n## Permissions\n- Only: `pure`\n## Interface\n### `inc(x: int) -> int`\n- Given `x >= 0`\n- Returns `result > x`\n";
    fs::write(plates.join("iface.trn.v.md"), iface).expect("write iface");

    let good_spec = "# demo/good\n## Permissions\n- Only: `pure`\n## Implements\n- `demo/iface`\n## Behavior\n### `inc(x: int) -> int`\n- Given `x >= 0`\n- Returns `result == x + 1`\n";
    let good_mod =
        "(module demo/good (fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))";
    write_spec_and_mod(&plates, "good", good_spec, good_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "plates/demo/good.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "good implements failed: {rep}");

    // Violating interface postcondition must fail!
    let bad_spec = "# demo/bad\n## Permissions\n- Only: `pure`\n## Implements\n- `demo/iface`\n## Behavior\n### `inc(x: int) -> int`\n- Given `x >= 0`\n- Returns `result == x`\n";
    let bad_mod = "(module demo/bad (fn inc (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    write_spec_and_mod(&plates, "bad", bad_spec, bad_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "plates/demo/bad.trn.v.md"]);
    assert!(!ok, "weakened implements must fail: {rep}");

    // Widening capabilities beyond interface ceiling must fail!
    let wide_spec = "# demo/wide\n## Permissions\n- Only: `io`\n## Implements\n- `demo/iface`\n## Behavior\n### `inc(x: int) -> int`\n- Given `x >= 0`\n- Returns `result == x + 1`\n";
    let wide_mod = "(module demo/wide (fn inc (params (val x i64)) (eff io) (ret i64) (body (do (host io.write_i64 x)) (ret (add x 1)))))";
    write_spec_and_mod(&plates, "wide", wide_spec, wide_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "plates/demo/wide.trn.v.md"]);
    assert!(!ok, "widened capabilities must fail: {rep}");
    let _ = fs::remove_dir_all(&dir);
}

fn make_attestation_json(
    profile: &str,
    passed: bool,
    spec_key: &str,
    spec_digest: &str,
    artifact: Option<(&str, &str)>,
) -> serde_json::Value {
    let mut ev = serde_json::json!({
        "spec": spec_key,
        "spec_digest": spec_digest,
        "core": "verifiedmark-core/0.3",
        "profile": profile,
        "effective_policy": {
            "permissions": { "mode": "only", "capabilities": ["pure"] },
            "overflow": "unbounded"
        },
        "checked_inputs": {},
        "eligible": passed
    });
    if let Some((ak, ad)) = artifact {
        ev["artifact"] = serde_json::json!({ "path": ak, "digest": ad, "abi": "wasm-core-v1" });
    }
    let mut rep = serde_json::json!({
        "schema_version": "verifiedmark-report/0.3",
        "profile": profile,
        "tool": { "name": "test-verifier", "version": "0.3.0" },
        "passed": passed,
        "stage": if passed { "ok" } else { "proof" },
        "message": "test attestation",
        "summary": { "specs_checked": 1, "proofs_proved": 1, "examples_checked": 0 },
        "diagnostics": [],
        "digests": { spec_key: spec_digest },
        "evidence": [ev]
    });
    if let Some((ak, ad)) = artifact {
        rep["extensions"] = serde_json::json!({ "artifact_digests": { ak: ad } });
    }
    rep
}

#[test]
fn verifiedmark_v02_incoming_imports_sidecar_attestations_caps_and_cycles() {
    let dir = fresh_vm_temp_dir("imports");
    let dep_md = "# dep\n## Permissions\n- Only: `pure`\n## Behavior\n### `f(x: int) -> int`\n- Returns `result == x`\n";
    let dep_path = dir.join("dep.rs.v.md");
    fs::write(&dep_path, dep_md).expect("write dep");
    let dep_sha = sha256_prefixed(dep_md.as_bytes());
    let dep_b3 = format!("blake3:{}", blake3::hash(dep_md.as_bytes()).to_hex());

    let cons_spec = "# cons\n## Permissions\n- Only: `pure`\n## Imports\n- `dep` from `dep.rs.v.md` (allow: `pure`)\n## Behavior\n### `run(x: int) -> int`\n- Returns `result == x`\n";
    let cons_mod = "(module cons (fn run (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    write_spec_and_mod(&dir, "cons", cons_spec, cons_mod);

    // 1. Missing attestation fails closed at dependencies stage.
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies",
        "missing sidecar: {rep}"
    );

    // 2. Valid sibling sidecar with sha256 digest passes.
    let sc_path = dir.join("dep.rs.v.md.verified.json");
    let ok_att =
        make_attestation_json("verifiedmark-rust/0.2", true, "dep.rs.v.md", &dep_sha, None);
    fs::write(&sc_path, ok_att.to_string()).expect("write sidecar");
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "valid sha256 sidecar: {rep}");

    // 3. Valid sibling sidecar with blake3 digest also passes.
    let b3_att = make_attestation_json("verifiedmark-rust/0.2", true, "dep.rs.v.md", &dep_b3, None);
    fs::write(&sc_path, b3_att.to_string()).expect("write blake3 sidecar");
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(ok && rep["passed"] == true, "valid blake3 sidecar: {rep}");

    // 4. Negative sidecars: passed=false, wrong profile, stale digest all fail at dependencies.
    for (lbl, bad) in [
        (
            "passed=false",
            make_attestation_json(
                "verifiedmark-rust/0.2",
                false,
                "dep.rs.v.md",
                &dep_sha,
                None,
            ),
        ),
        (
            "wrong profile",
            make_attestation_json(
                "verifiedmark-dotnet/0.2",
                true,
                "dep.rs.v.md",
                &dep_sha,
                None,
            ),
        ),
        (
            "stale digest",
            make_attestation_json(
                "verifiedmark-rust/0.2",
                true,
                "dep.rs.v.md",
                &format!("sha256:{}", "0".repeat(64)),
                None,
            ),
        ),
    ] {
        fs::write(&sc_path, bad.to_string()).expect("write bad sidecar");
        let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
        assert!(!ok && rep["stage"] == "dependencies", "{lbl}: {rep}");
    }
    let _ = fs::remove_file(&sc_path);

    // 5. `--attestations` bundle with `extensions.artifact_digests` passes, and rejects swapped artifact.
    let art_path = dir.join("dep.wasm");
    fs::write(&art_path, b"\x00asm\x01\x00\x00\x00").expect("write art");
    let art_sha = sha256_prefixed(b"\x00asm\x01\x00\x00\x00");
    let bundle = serde_json::json!([{
        "spec": "dep.rs.v.md",
        "report": make_attestation_json("verifiedmark-rust/0.2", true, "dep.rs.v.md", &dep_sha, Some(("dep.wasm", &art_sha)))
    }]);
    let att_file = dir.join("receipts.json");
    fs::write(&att_file, bundle.to_string()).expect("write bundle");
    let (ok, rep) = run_verify_json(
        &dir,
        &[
            "verify",
            "--json",
            "--attestations=receipts.json",
            "cons.trn.v.md",
        ],
    );
    assert!(ok && rep["passed"] == true, "bundle ok: {rep}");
    fs::write(&art_path, b"\x00asm\x01\x00\x00\x01").expect("swap art");
    let (ok, rep) = run_verify_json(
        &dir,
        &[
            "verify",
            "--json",
            "--attestations=receipts.json",
            "cons.trn.v.md",
        ],
    );
    assert!(
        !ok && rep["stage"] == "dependencies",
        "swapped artifact must fail: {rep}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verifiedmark_v02_incoming_imports_caps_and_cycles() {
    let dir = fresh_vm_temp_dir("imports_caps_cycles");
    let dep_path = dir.join("dep.rs.v.md");
    let sc_path = dir.join("dep.rs.v.md.verified.json");
    let cons_spec = "# cons\n## Permissions\n- Only: `pure`\n## Imports\n- `dep` from `dep.rs.v.md` (allow: `pure`)\n## Behavior\n### `run(x: int) -> int`\n- Returns `result == x`\n";
    let cons_mod = "(module cons (fn run (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    write_spec_and_mod(&dir, "cons", cons_spec, cons_mod);

    // 1. Capability widening in imported spec fails at dependencies.
    let net_dep = "# dep\n## Permissions\n- Only: `net`\n## Behavior\n### `f(x: int) -> int`\n";
    fs::write(&dep_path, net_dep).expect("write net dep");
    let net_att = make_attestation_json(
        "verifiedmark-rust/0.2",
        true,
        "dep.rs.v.md",
        &sha256_prefixed(net_dep.as_bytes()),
        None,
    );
    fs::write(&sc_path, net_att.to_string()).expect("write net sidecar");
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies",
        "cap widening must fail: {rep}"
    );

    // 2. Cyclic import (`cons.trn.v.md` -> `dep.rs.v.md` -> `cons.trn.v.md`) fails at dependencies.
    let cyc_dep = "# dep\n## Permissions\n- Only: `pure`\n## Imports\n- `cons.trn.v.md`\n## Behavior\n### `f(x: int) -> int`\n";
    fs::write(&dep_path, cyc_dep).expect("write cyc dep");
    let cyc_att = make_attestation_json(
        "verifiedmark-rust/0.2",
        true,
        "dep.rs.v.md",
        &sha256_prefixed(cyc_dep.as_bytes()),
        None,
    );
    fs::write(&sc_path, cyc_att.to_string()).expect("write cyc sidecar");
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "cons.trn.v.md"]);
    assert!(
        !ok && rep["stage"] == "dependencies",
        "cyclic import must fail: {rep}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verifiedmark_v02_expect_failure_on_behavior_specs() {
    let dir = fresh_vm_temp_dir("expect_failure_behavior");
    let base_spec = "# limit\n## Permissions\n- Only: `pure`\n## Behavior\n### `within_limit(value: int) -> bool`\n- Returns `result == (value <= 7)`\n\n| value | returns |\n| --- | --- |\n| 6 | true |\n| 7 | true |\n| 8 | false |\n";
    let bad_mod = "(module limit (fn within_limit (params (val value i64)) (eff) (ret bool) (body (ret (lt value 7)))))";
    let good_mod = "(module limit (fn within_limit (params (val value i64)) (eff) (ret bool) (body (ret (le value 7)))))";

    // 1. Matching stage (`proof`) on negative `## Behavior` spec passes cleanly.
    let match_spec =
        format!("{base_spec}\n## Expect Failure\n- Stage: `proof`\n- Contains: `within_limit`\n");
    write_spec_and_mod(&dir, "limit", &match_spec, bad_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "limit.trn.v.md"]);
    assert!(
        ok && rep["passed"] == true && rep["stage"] == "ok",
        "matching stage should pass: {rep}"
    );
    assert_eq!(rep["diagnostics"].as_array().map(Vec::len), Some(0));

    // 2. Wrong `Contains` substring fails even when stage matches.
    let bad_sub_spec = format!(
        "{base_spec}\n## Expect Failure\n- Stage: `proof`\n- Contains: `nonexistent_symbol`\n"
    );
    write_spec_and_mod(&dir, "limit", &bad_sub_spec, bad_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "limit.trn.v.md"]);
    assert!(
        !ok && rep["passed"] == false && rep["stage"] == "scenario",
        "mismatched Contains must fail: {rep}"
    );

    // 3. Wrong stage (`scenario` when `proof` fails first, even though example table also fails) must fail.
    let wrong_stage_spec = format!("{base_spec}\n## Expect Failure\n- Stage: `scenario`\n");
    write_spec_and_mod(&dir, "limit", &wrong_stage_spec, bad_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "limit.trn.v.md"]);
    assert!(
        !ok && rep["passed"] == false && rep["stage"] == "scenario",
        "wrong stage must fail: {rep}"
    );
    assert!(
        rep["diagnostics"][0]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("expected failure at stage 'scenario'"),
        "expected wrong-stage diagnostic: {rep}"
    );

    // 4. Unexpected pass on valid implementation must fail.
    let unexp_spec = format!("{base_spec}\n## Expect Failure\n- Stage: `proof`\n");
    write_spec_and_mod(&dir, "limit", &unexp_spec, good_mod);
    let (ok, rep) = run_verify_json(&dir, &["verify", "--json", "limit.trn.v.md"]);
    assert!(
        !ok && rep["passed"] == false && rep["stage"] == "scenario",
        "unexpected pass must fail: {rep}"
    );
    assert!(
        rep["diagnostics"][0]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("but verification passed"),
        "expected unexpected-pass diagnostic: {rep}"
    );

    let _ = fs::remove_dir_all(&dir);
}

fn build_start_wasm(start_body: &[u8]) -> Vec<u8> {
    let mut w = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00];
    let push_sec = |out: &mut Vec<u8>, id: u8, payload: &[u8]| {
        out.push(id);
        out.push(u8::try_from(payload.len()).expect("small section"));
        out.extend_from_slice(payload);
    };
    push_sec(&mut w, 1, &[2, 0x60, 0, 0, 0x60, 0, 1, 0x7E]);
    push_sec(&mut w, 3, &[2, 0, 1]);
    push_sec(&mut w, 5, &[1, 0x00, 1]);
    push_sec(&mut w, 7, &[1, 4, b'p', b'i', b'n', b'g', 0x00, 1]);
    push_sec(&mut w, 8, &[0]);
    push_sec(&mut w, 12, &[1]);
    let ping_body = [0x00, 0x42, 0x2A, 0x0B];
    let mut code = vec![2];
    code.push(u8::try_from(start_body.len()).expect("start len"));
    code.extend_from_slice(start_body);
    code.push(u8::try_from(ping_body.len()).expect("ping len"));
    code.extend_from_slice(&ping_body);
    push_sec(&mut w, 10, &code);
    let mut data = vec![1, 0x01, 16];
    data.extend_from_slice(&[0u8; 16]);
    push_sec(&mut w, 11, &data);
    w
}

#[test]
fn verifiedmark_v02_wasm_fuel_metering_is_invocation_only() {
    let big_lit = "A".repeat(1024);
    let trn_mod = format!(
        "(module static_seg\n  (fn first_byte (params) (eff) (ret i64) (body (ret (load_u8 \"{big_lit}\" 0)))))\n"
    );
    let spec_unbounded = "# static_seg\n## Permissions\n- Only: `pure`\n## Behavior\n### `first_byte() -> int`\n- Returns `0 <= result <= 255`\n\n| returns |\n| --- |\n| 65 |\n";
    let m = terrane::wasm::parse_module(&trn_mod).expect("parse module");
    let r0 = verify_module_against_spec(
        &parse_spec(spec_unbounded).expect("parse unbounded spec"),
        &m,
        &VerifyConfig::default(),
    );
    assert!(r0.passed, "unbounded verify failed: {:?}", r0.failures);
    let exact_fuel = r0.peak_fuel;
    assert!(
        exact_fuel > 0 && exact_fuel < 64,
        "invocation fuel {exact_fuel} must not charge 1024B static segment startup"
    );
    let spec_exact = format!(
        "# static_seg\n## Permissions\n- Only: `pure`\n## Limits\n- Fuel: <= {exact_fuel}\n## Behavior\n### `first_byte() -> int`\n- Returns `0 <= result <= 255`\n\n| returns |\n| --- |\n| 65 |\n"
    );
    let r_exact = verify_module_against_spec(
        &parse_spec(&spec_exact).expect("spec"),
        &m,
        &VerifyConfig::default(),
    );
    assert!(
        r_exact.passed,
        "exact boundary must pass: {:?}",
        r_exact.failures
    );

    let tight = exact_fuel - 1;
    let spec_tight = format!(
        "# static_seg\n## Permissions\n- Only: `pure`\n## Limits\n- Fuel: <= {tight}\n## Behavior\n### `first_byte() -> int`\n- Returns `0 <= result <= 255`\n\n| returns |\n| --- |\n| 65 |\n"
    );
    let r_tight = verify_module_against_spec(
        &parse_spec(&spec_tight).expect("spec"),
        &m,
        &VerifyConfig::default(),
    );
    assert!(!r_tight.passed && r_tight.failures.iter().any(|f| f.stage == "budget"));
}

#[test]
fn verifiedmark_v02_wasm_start_and_memory_init_fuel_isolated() {
    let heavy_start: &[u8] = &[
        1, 1, 0x7F, 0x41, 0x00, 0x41, 0x00, 0x41, 0x10, 0xFC, 0x08, 0x00, 0x00, 0x41, 0xE4, 0x00,
        0x21, 0x00, 0x03, 0x40, 0x20, 0x00, 0x41, 0x01, 0x6B, 0x22, 0x00, 0x0D, 0x00, 0x0B, 0x0B,
    ];
    let wasm_heavy = build_start_wasm(heavy_start);
    let baseline = terrane::wasm::run_wasm(
        &wasm_heavy,
        "ping",
        &[],
        &terrane::wasm::RunConfig::with_fuel(1_000),
    )
    .expect("heavy-start ping baseline");
    assert_eq!(baseline.return_value.as_deref(), Some("42"));
    assert!(baseline.fuel_consumed > 0 && baseline.fuel_consumed <= 4);

    let at_boundary = terrane::wasm::run_wasm(
        &wasm_heavy,
        "ping",
        &[],
        &terrane::wasm::RunConfig::with_fuel(baseline.fuel_consumed),
    )
    .expect("exact invocation fuel must pass despite heavy start");
    assert_eq!(at_boundary.return_value.as_deref(), Some("42"));
    assert_eq!(at_boundary.fuel_consumed, baseline.fuel_consumed);

    assert!(
        terrane::wasm::run_wasm(
            &wasm_heavy,
            "ping",
            &[],
            &terrane::wasm::RunConfig::with_fuel(baseline.fuel_consumed - 1),
        )
        .is_err()
    );

    let inf_start: &[u8] = &[0x00, 0x03, 0x40, 0x0C, 0x00, 0x0B, 0x0B];
    let inf_err = terrane::wasm::run_wasm(
        &build_start_wasm(inf_start),
        "ping",
        &[],
        &terrane::wasm::RunConfig::with_fuel(100),
    )
    .expect_err("infinite start loop must fail cleanly");
    assert!(
        inf_err
            .to_string()
            .contains("wasm instantiation exceeded host startup fuel allowance"),
        "expected distinct instantiation fuel error, got: {inf_err}"
    );
}

const STR_PREDS_SPEC: &str = r#"# str_preds
## Permissions
- Only: `pure`
## Limits
- Overflow: checked
## Behavior

### `check_empty(s: bytes) -> bool`
- Returns `result == is_empty(s)`

| s | returns |
| --- | --- |
| "" | true |
| "a" | false |

#### Fuzz (10 runs, `s`: ascii(0..=16))
- `check_empty(s) == is_empty(s)`

### `check_get(s: bytes) -> bool`
- Returns `result == starts_with(s, "GET")`

| s | returns |
| --- | --- |
| "GET /" | true |
| "POST /" | false |
| "GE" | false |

#### Fuzz (10 runs, `s`: ascii(0..=16))
- `check_get(s) == starts_with(s, "GET")`

### `check_rs_ext(s: bytes) -> bool`
- Returns `result == ends_with(s, ".rs")`

| s | returns |
| --- | --- |
| "lib.rs" | true |
| "lib.md" | false |

#### Fuzz (10 runs, `s`: ascii(0..=16))
- `check_rs_ext(s) == ends_with(s, ".rs")`

### `prefix_implies_contains(s: bytes, p: bytes) -> bool`
- Given `starts_with(s, p)`
- Returns `result and contains(s, p)`

### `suffix_implies_contains(s: bytes, p: bytes) -> bool`
- Given `ends_with(s, p)`
- Returns `result and contains(s, p)`

### `alnum_hierarchy(s: bytes) -> bool`
- Given `is_ascii_alphanumeric(s)`
- Returns `result and is_ascii_printable(s) and is_ascii(s) and not has_control_chars(s)`

#### Fuzz (10 runs, `s`: ascii(0..=16))
- `is_ascii_alphanumeric(s) implies (alnum_hierarchy(s) and is_ascii_printable(s) and is_ascii(s) and not has_control_chars(s))`

### `literal_checks() -> bool`
- Returns `result and starts_with("hello", "he") and ends_with("hello", "lo") and contains("hello", "ell") and is_ascii_printable("hello") and is_ascii_alphanumeric("abc123") and has_control_chars("a\nb") and not has_control_chars("abc") and is_empty("")`

#### Fuzz (4 runs, `x`: int(0..=3))
- `literal_checks() and starts_with("hello", "he") and ends_with("hello", "lo") and contains("hello", "ell") and is_ascii("hi") and is_ascii_printable("hi!") and is_ascii_alphanumeric("a1") and has_control_chars("a\nb") and not has_control_chars("ok")`

### `check_ctrl(s: bytes) -> bool`
- Returns `result == has_control_chars(s)`

| s | returns |
| --- | --- |
| "hello" | false |
| "a\nb" | true |
| "" | false |
"#;

const STR_PREDS_MOD: &str = r"(module str_preds
  (fn check_empty (params (ref s bytes)) (eff) (ret bool)
    (body (ret (eq (len s) 0))))
  (fn check_get (params (ref s bytes)) (eff) (ret bool)
    (body
      (if (lt (len s) 3) (then (ret false)))
      (ret (and (eq (load_u8 s 0) 71) (eq (load_u8 s 1) 69) (eq (load_u8 s 2) 84)))))
  (fn check_rs_ext (params (ref s bytes)) (eff) (ret bool)
    (body
      (let n (len s))
      (if (lt n 3) (then (ret false)))
      (ret (and (eq (load_u8 s (sub n 3)) 46) (eq (load_u8 s (sub n 2)) 114) (eq (load_u8 s (sub n 1)) 115)))))
  (fn prefix_implies_contains (params (ref s bytes) (ref p bytes)) (eff) (ret bool)
    (body (ret true)))
  (fn suffix_implies_contains (params (ref s bytes) (ref p bytes)) (eff) (ret bool)
    (body (ret true)))
  (fn alnum_hierarchy (params (ref s bytes)) (eff) (ret bool)
    (body (ret true)))
  (fn literal_checks (params) (eff) (ret bool)
    (body (ret true)))
  (fn check_ctrl (params (ref s bytes)) (eff) (ret bool)
    (body
      (let n (len s))
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i n) (forall k 0 i (and (ge (load_u8 s k) 32) (ne (load_u8 s k) 127)))))
        (decreases (sub n i))
        (lt i n)
        (let b (load_u8 s i))
        (if (or (lt b 32) (eq b 127)) (then (ret true)))
        (set i (add i 1)))
      (ret false)))
)";

#[test]
fn verifiedmark_v02_core_string_predicates_smt_and_fuzz() {
    let spec = parse_spec(STR_PREDS_SPEC).expect("parse str_preds spec");
    let module = terrane::wasm::parse_module(STR_PREDS_MOD).expect("parse str_preds module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(
        rep.passed,
        "str_preds must verify cleanly: {:?}",
        rep.failures
    );
    assert!(
        rep.obligations_proved >= 8,
        "expected >= 8 proved obligations, got {}",
        rep.obligations_proved
    );

    let bad_spec = "# bad_str\n## Permissions\n- Only: `pure`\n## Behavior\n### `f() -> bool`\n- Returns `contains(\"hello\", \"xyz\")`\n";
    let bad_mod = "(module bad_str (fn f (params) (eff) (ret bool) (body (ret true))))";
    let bad_rep = verify_module_against_spec(
        &parse_spec(bad_spec).expect("parse bad_str"),
        &terrane::wasm::parse_module(bad_mod).expect("parse bad_mod"),
        &VerifyConfig::default(),
    );
    assert!(
        !bad_rep.passed && bad_rep.failures.iter().any(|f| f.stage == "proof"),
        "false contains must fail proof: {bad_rep:?}"
    );
}
