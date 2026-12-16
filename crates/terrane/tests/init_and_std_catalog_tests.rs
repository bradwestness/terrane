//! End-to-end tests for self-hosted `terrane init` project scaffolding (`app`, `--lib`,
//! `--workspace`, overwrite guard, `--force`) and `terrane std list` / embedded `std/` catalog.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn fresh_temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane_init_test_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn terrane_init_app_verifies_runs_and_guards_overwrites() {
    let root = fresh_temp_dir("app");
    let proj = root.join("hello-app");

    let init = Command::new(terrane_bin())
        .args(["init", proj.to_str().expect("utf8"), "--json"])
        .output()
        .expect("run terrane init");
    assert!(
        init.status.success(),
        "terrane init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&init.stdout).expect("valid init JSON output");
    assert_eq!(parsed["project"], "hello-app");
    assert_eq!(parsed["mode"], "app");
    assert_eq!(parsed["files"].as_array().expect("files").len(), 10);

    for rel in [
        ".gitattributes",
        ".gitignore",
        ".editorconfig",
        ".mcp.json",
        ".vscode/settings.json",
        ".github/workflows/ci.yml",
        "AGENTS.md",
        "_plate.trn.v.md",
        "main.trn.v.md",
        ".trn/main.trn",
    ] {
        assert!(proj.join(rel).is_file(), "missing scaffolded file {rel}");
    }

    let vscode_raw =
        fs::read_to_string(proj.join(".vscode/settings.json")).expect("read .vscode/settings.json");
    let vscode: serde_json::Value =
        serde_json::from_str(&vscode_raw).expect("valid .vscode/settings.json");
    assert_eq!(vscode["files.associations"]["*.trn"], "scheme");
    assert_eq!(vscode["search.exclude"]["**/.trn"], true);

    // Re-running without --force must refuse to overwrite.
    let dup = Command::new(terrane_bin())
        .args(["init", proj.to_str().expect("utf8")])
        .output()
        .expect("run duplicate init");
    assert!(!dup.status.success(), "duplicate init must fail");
    assert!(
        String::from_utf8_lossy(&dup.stderr).contains("--force"),
        "expected --force hint, got: {}",
        String::from_utf8_lossy(&dup.stderr)
    );

    // Re-running with --force succeeds cleanly.
    let forced = Command::new(terrane_bin())
        .args(["init", proj.to_str().expect("utf8"), "--force"])
        .output()
        .expect("run forced init");
    assert!(
        forced.status.success(),
        "forced init failed: {}",
        String::from_utf8_lossy(&forced.stderr)
    );

    // `terrane verify` inside the brand-new standalone project must pass out of the box!
    let verify = Command::new(terrane_bin())
        .arg("verify")
        .current_dir(&proj)
        .output()
        .expect("run terrane verify");
    assert!(
        verify.status.success(),
        "scaffolded app failed verify:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&verify.stdout),
        String::from_utf8_lossy(&verify.stderr)
    );

    // `terrane run -- Terrane` inside the scaffolded project executes cleanly.
    let run = Command::new(terrane_bin())
        .args(["run", "--", "Terrane"])
        .current_dir(&proj)
        .output()
        .expect("run terrane run");
    assert!(
        run.status.success(),
        "scaffolded app failed run:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("Hello, Terrane!"),
        "unexpected stdout: {}",
        String::from_utf8_lossy(&run.stdout)
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn terrane_init_lib_and_workspace_verify_out_of_the_box() {
    let root = fresh_temp_dir("modes");

    // 1. --lib mode
    let lib_dir = root.join("math_kit");
    let init_lib = Command::new(terrane_bin())
        .args(["init", lib_dir.to_str().expect("utf8"), "--lib"])
        .output()
        .expect("init lib");
    assert!(
        init_lib.status.success(),
        "init --lib failed: {}",
        String::from_utf8_lossy(&init_lib.stderr)
    );
    assert!(lib_dir.join("lib.trn.v.md").is_file());
    assert!(lib_dir.join(".trn/lib.trn").is_file());

    let verify_lib = Command::new(terrane_bin())
        .arg("verify")
        .current_dir(&lib_dir)
        .output()
        .expect("verify lib");
    assert!(
        verify_lib.status.success(),
        "scaffolded lib failed verify:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&verify_lib.stdout),
        String::from_utf8_lossy(&verify_lib.stderr)
    );

    // 2. --workspace mode
    let ws_dir = root.join("my_ws");
    let init_ws = Command::new(terrane_bin())
        .args(["init", ws_dir.to_str().expect("utf8"), "--workspace"])
        .output()
        .expect("init workspace");
    assert!(
        init_ws.status.success(),
        "init --workspace failed: {}",
        String::from_utf8_lossy(&init_ws.stderr)
    );
    assert!(ws_dir.join("plates/my_ws/_plate.trn.v.md").is_file());
    assert!(ws_dir.join("plates/my_ws/main.trn.v.md").is_file());
    assert!(ws_dir.join("plates/my_ws/.trn/main.trn").is_file());

    let verify_ws = Command::new(terrane_bin())
        .arg("verify")
        .current_dir(&ws_dir)
        .output()
        .expect("verify workspace");
    assert!(
        verify_ws.status.success(),
        "scaffolded workspace failed verify:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&verify_ws.stdout),
        String::from_utf8_lossy(&verify_ws.stderr)
    );

    // 3. Conflicting --lib --workspace must be rejected by cli.wasm::parse_argv.
    let conflict = Command::new(terrane_bin())
        .args(["init", "bad", "--lib", "--workspace"])
        .current_dir(&root)
        .output()
        .expect("init conflict");
    assert!(!conflict.status.success());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn terrane_std_list_works_from_isolated_dir_via_embedded_fallback_and_filters() {
    let isolated = fresh_temp_dir("std_list");

    // Full JSON catalog from an empty directory (exercises embedded EMBEDDED_STD_SPECS fallback).
    let full = Command::new(terrane_bin())
        .args(["std", "list", "--json"])
        .current_dir(&isolated)
        .output()
        .expect("terrane std list --json");
    assert!(
        full.status.success(),
        "std list --json failed: {}",
        String::from_utf8_lossy(&full.stderr)
    );
    let catalog: serde_json::Value =
        serde_json::from_slice(&full.stdout).expect("valid catalog JSON");
    let count = catalog["count"].as_u64().expect("count u64");
    assert!(count >= 35, "expected >= 35 std modules, got {count}");
    let modules = catalog["modules"].as_array().expect("modules array");
    assert!(
        modules
            .iter()
            .any(|m| m["module"] == "std/core/cursor" && m["permissions"] == "pure"),
        "expected std/core/cursor [pure] in catalog"
    );
    assert!(
        modules
            .iter()
            .any(|m| m["module"] == "std/alloc/btree_map" && m["permissions"] == "alloc"),
        "expected std/alloc/btree_map [alloc] in catalog"
    );
    assert!(
        modules
            .iter()
            .any(|m| m["module"] == "std/json/parser" && m["permissions"] == "alloc"),
        "expected std/json/parser [alloc] in catalog"
    );
    assert!(
        modules
            .iter()
            .any(|m| m["module"] == "std/json/builder" && m["permissions"] == "alloc"),
        "expected std/json/builder [alloc] in catalog"
    );
    assert!(
        !modules
            .iter()
            .any(|m| { m["module"].as_str().is_some_and(|n| n.contains("/tests/")) }),
        "tests/ suites must never appear in terrane std list catalog"
    );

    // Filtered plain-text output.
    let filtered = Command::new(terrane_bin())
        .args(["std", "list", "async"])
        .current_dir(&isolated)
        .output()
        .expect("terrane std list async");
    assert!(
        filtered.status.success(),
        "std list async failed: {}",
        String::from_utf8_lossy(&filtered.stderr)
    );
    let text = String::from_utf8_lossy(&filtered.stdout);
    assert!(
        text.contains("std/async/mutex") && text.contains("std/async/watch"),
        "unexpected filtered output: {text}"
    );
    assert!(
        !text.contains("std/core/cursor"),
        "filter 'async' should exclude std/core/cursor"
    );

    let _ = fs::remove_dir_all(&isolated);
}
