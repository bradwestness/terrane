//! End-to-end tests for native Terrane Plate test suites (`<plate>/tests/*.trn.v.md`,
//! `## Tests`, `## Expect Failure`, and `terrane test [path] [--filter] [--json]`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn terrane_test_runs_all_native_plate_test_suites_and_supports_filter() {
    let out = Command::new(terrane_bin())
        .args(["test", "plates", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("run terrane test plates --json");
    assert!(
        out.status.success(),
        "terrane test plates failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let report: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("parse terrane test JSON");
    assert_eq!(report["passed"], true);
    let specs_run = report["specs_run"].as_u64().expect("specs_run");
    let tests_passed = report["tests_passed"].as_u64().expect("tests_passed");
    assert!(
        specs_run >= 11,
        "expected >= 11 native test suites, got {specs_run}"
    );
    assert!(
        tests_passed >= 45,
        "expected >= 45 native tests, got {tests_passed}"
    );

    // `--filter json_suite` runs only the std/json positive test suite.
    let filt = Command::new(terrane_bin())
        .args(["test", "plates", "--filter", "json_suite", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("run terrane test --filter json_suite");
    assert!(filt.status.success(), "filtered terrane test failed");
    let fjson: serde_json::Value =
        serde_json::from_slice(&filt.stdout).expect("parse filtered JSON");
    assert_eq!(fjson["specs_run"], 1);
    assert_eq!(fjson["results"][0]["spec"], "std/json/tests/json_suite");
}

#[test]
fn terrane_test_fails_when_expect_failure_unexpectedly_passes() {
    let dir = std::env::temp_dir().join(format!(
        "terrane_neg_test_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    let tests_dir = dir.join("tests");
    let trn_dir = tests_dir.join(".trn");
    fs::create_dir_all(&trn_dir).expect("mkdir");

    fs::write(
        tests_dir.join("unexpected_pass.trn.v.md"),
        "# demo/tests/unexpected_pass\n\
         ## Permissions\n\
         - Only: `pure`\n\
         ## Expect Failure\n\
         - Stage: `proof`\n\
         ## Tests\n\
         ### `always_ok() -> bool`\n",
    )
    .expect("write spec");
    fs::write(
        trn_dir.join("unexpected_pass.trn"),
        "(module demo/tests/unexpected_pass\n  (fn always_ok (params) (eff) (ret bool) (body (ret true))))\n",
    )
    .expect("write mod");

    let out = Command::new(terrane_bin())
        .args(["test", dir.to_str().expect("utf8")])
        .output()
        .expect("run terrane test on unexpected pass");
    assert!(
        !out.status.success(),
        "## Expect Failure must fail when verification unexpectedly passes"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("expected failure at stage 'proof'"),
        "expected diagnostic mentioning expected stage, got:\n{stdout}"
    );

    let _ = fs::remove_dir_all(&dir);
}
