//! End-to-end tests for per-Plate `.trno` object & compiled-artifact caching,
//! persistent BLAKE3 Z3 proof verdict caching, `--no-cache` bypass, fail-closed
//! cache corruption recovery, and the `scripts/affected-plates.py` Plate-DAG CI planner.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_owned()
    }
}

fn host_terrane_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_terrane"))
}

fn built_tool_bins() -> &'static (PathBuf, PathBuf) {
    static BINS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    BINS.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("terrane_inc_cache_tools_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create tool dir");
        let build_bin = dir.join(exe_name("terrane-build"));
        let verify_bin = dir.join(exe_name("terrane-verify"));
        for (plate, out) in [
            ("plates/tools/terrane_build", &build_bin),
            ("plates/tools/terrane_verify", &verify_bin),
        ] {
            let status = Command::new(host_terrane_bin())
                .current_dir(repo_root())
                .args(["build", plate, "--native", "-o"])
                .arg(out)
                .status()
                .expect("spawn terrane build");
            assert!(status.success(), "failed building {plate}");
        }
        (build_bin, verify_bin)
    })
}

fn write_demo_workspace(root: &Path, magic_val: i64) {
    let plates = root.join("plates");
    fs::create_dir_all(plates.join("math/.trn")).expect("mkdir math");
    fs::create_dir_all(plates.join("app/.trn")).expect("mkdir app");

    fs::write(
        plates.join("math/_plate.trn.v.md"),
        "# math\n\nMinimal arithmetic Plate.\n\n## Permissions\n- Only: `pure`\n",
    )
    .expect("write math manifest");
    fs::write(
        plates.join("math/calc.trn.v.md"),
        "# math/calc\n\nSimple pure helper.\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n## Behavior\n\n### `magic(x: int) -> int`\n\nAdds the configured constant to `x`.\n\n- Given `0 <= x <= 1000`\n- Returns `result >= 0`\n",
    )
    .expect("write math spec");
    fs::write(
        plates.join("math/.trn/calc.trn"),
        format!(
            "(module math/calc\n  (fn magic (params (val x i64)) (eff) (req (and (ge x 0) (le x 1000))) (ens (ge result 0)) (ret i64) (body (ret (add x {magic_val})))))\n"
        ),
    )
    .expect("write math trn");

    fs::write(
        plates.join("app/_plate.trn.v.md"),
        "# app\n\nExecutable app Plate.\n\n## Permissions\n- Only: `io`\n\n## Entrypoint\n- `app/main::main`\n",
    )
    .expect("write app manifest");
    fs::write(
        plates.join("app/main.trn.v.md"),
        "# app/main\n\nApp entrypoint.\n\n## Permissions\n- Only: `io`\n\n## Dependencies\n- `math` (allow: `pure`)\n\n## Behavior\n\n### `main() -> int`\n\nPrints `math/calc::magic(10)` and exits 0.\n\n- Returns `result == 0`\n",
    )
    .expect("write app spec");
    fs::write(
        plates.join("app/.trn/main.trn"),
        "(module app/main\n  (fn main (params) (eff io) (ens (eq result 0)) (ret i64)\n    (body (do (host io.write_i64 (call math/calc::magic 10)) (host io.write_bytes \"\\n\")) (ret 0))))\n",
    )
    .expect("write app trn");
}

fn list_dir_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

fn run_build_json(
    build_bin: &Path,
    ws: &Path,
    out_bin: &Path,
    no_cache: bool,
) -> serde_json::Value {
    let mut cmd = Command::new(build_bin);
    cmd.current_dir(ws)
        .args(["build", "plates/app", "--native", "-o"])
        .arg(out_bin)
        .arg("--json");
    if no_cache {
        cmd.arg("--no-cache");
    }
    let output = cmd.output().expect("run terrane-build");
    assert!(
        output.status.success(),
        "terrane-build failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("parse build json")
}

fn run_bin_stdout(bin: &Path) -> String {
    let out = Command::new(bin).output().expect("exec built native bin");
    assert!(
        out.status.success(),
        "native bin exited with {:?}",
        out.status
    );
    String::from_utf8(out.stdout).expect("utf8 stdout")
}

#[test]
fn trno_build_cache_populates_hits_invalidates_and_recovers_from_corruption() {
    let (build_bin, _) = built_tool_bins();
    let ws = std::env::temp_dir().join(format!("terrane_trno_build_ws_{}", std::process::id()));
    let _ = fs::remove_dir_all(&ws);
    write_demo_workspace(&ws, 32);

    let out1 = ws.join(exe_name("app1"));
    let j1 = run_build_json(build_bin, &ws, &out1, false);
    assert_eq!(j1["cached"], false, "cold build must be a cache miss: {j1}");
    assert_eq!(run_bin_stdout(&out1).trim(), "42");

    let trno_mods = list_dir_files(&ws.join(".terrane/cache/trno"));
    let trno_arts = list_dir_files(&ws.join(".terrane/cache/artifacts"));
    assert_eq!(trno_mods.len(), 1, "expected 1 cached module .trno object");
    assert_eq!(
        trno_arts.len(),
        1,
        "expected 1 cached artifact .trno object"
    );
    let mod_bytes = fs::read(&trno_mods[0]).expect("read mod trno");
    assert!(mod_bytes.starts_with(b"TRNO\x01\x00\x00\x00\x01"));
    let art_bytes = fs::read(&trno_arts[0]).expect("read art trno");
    assert!(art_bytes.starts_with(b"TRNO\x01\x00\x00\x00\x02"));

    // Warm build hits artifact cache and yields bit-identical executable.
    let out2 = ws.join(exe_name("app2"));
    let j2 = run_build_json(build_bin, &ws, &out2, false);
    assert_eq!(
        j2["cached"], true,
        "warm build must hit artifact cache: {j2}"
    );
    assert_eq!(
        fs::read(&out1).expect("read out1"),
        fs::read(&out2).expect("read out2")
    );

    // `--no-cache` bypasses artifact cache and produces bit-identical output.
    let out3 = ws.join(exe_name("app3"));
    let j3 = run_build_json(build_bin, &ws, &out3, true);
    assert_eq!(j3["cached"], false, "--no-cache must bypass cache: {j3}");
    assert_eq!(
        fs::read(&out1).expect("read out1"),
        fs::read(&out3).expect("read out3")
    );

    // Corrupting both `.trno` caches must fail closed and cleanly recompile.
    fs::write(&trno_mods[0], b"TRNO_CORRUPTED_MOD").expect("corrupt mod trno");
    fs::write(&trno_arts[0], b"TRNO_CORRUPTED_ART").expect("corrupt art trno");
    let out4 = ws.join(exe_name("app4"));
    let j4 = run_build_json(build_bin, &ws, &out4, false);
    assert_eq!(j4["cached"], false, "corrupt cache must recompile: {j4}");
    assert_eq!(
        fs::read(&out1).expect("read out1"),
        fs::read(&out4).expect("read out4")
    );

    // Editing `math/.trn/calc.trn` invalidates both module & artifact BLAKE3 keys.
    write_demo_workspace(&ws, 90);
    let out5 = ws.join(exe_name("app5"));
    let j5 = run_build_json(build_bin, &ws, &out5, false);
    assert_eq!(j5["cached"], false, "edited module must miss cache: {j5}");
    assert_eq!(run_bin_stdout(&out5).trim(), "100");

    let _ = fs::remove_dir_all(&ws);
}

#[cfg(unix)]
#[test]
fn proof_cache_skips_z3_on_warm_verify_and_respects_no_cache() {
    use std::os::unix::fs::PermissionsExt;

    let (_, verify_bin) = built_tool_bins();
    let ws = std::env::temp_dir().join(format!("terrane_proof_cache_ws_{}", std::process::id()));
    let _ = fs::remove_dir_all(&ws);
    write_demo_workspace(&ws, 32);

    let tool_dir = ws.join("bin");
    fs::create_dir_all(&tool_dir).expect("mkdir bin");
    let local_verify = tool_dir.join("terrane-verify");
    fs::copy(verify_bin, &local_verify).expect("copy terrane-verify");

    // 1. Cold verify + prove populate `.terrane/cache/proofs/*.ok` using real Z3.
    let spec_rel = "plates/math/calc.trn.v.md";
    let mod_rel = "plates/math/.trn/calc.trn";
    let cold_v = Command::new(&local_verify)
        .current_dir(&ws)
        .args(["verify", spec_rel])
        .output()
        .expect("cold verify");
    assert!(
        cold_v.status.success(),
        "cold verify failed: {}",
        String::from_utf8_lossy(&cold_v.stderr)
    );
    let cold_p = Command::new(&local_verify)
        .current_dir(&ws)
        .args(["prove", mod_rel])
        .output()
        .expect("cold prove");
    assert!(cold_p.status.success(), "cold prove failed");
    assert!(
        !list_dir_files(&ws.join(".terrane/cache/proofs")).is_empty(),
        "expected cached .ok proof verdicts"
    );

    // 2. Shadow Z3 with a failing sibling `z3` executable directly beside `terrane-verify`.
    let mock_z3 = tool_dir.join("z3");
    fs::write(
        &mock_z3,
        "#!/bin/sh\necho 'mock-z3-must-not-run' >&2\nexit 99\n",
    )
    .expect("write failing sibling z3");
    fs::set_permissions(&mock_z3, fs::Permissions::from_mode(0o755)).expect("chmod mock z3");

    // 3. Warm `verify` and `prove` MUST succeed with 0 Z3 invocations!
    let warm_v = Command::new(&local_verify)
        .current_dir(&ws)
        .args(["verify", spec_rel])
        .output()
        .expect("warm verify");
    assert!(
        warm_v.status.success(),
        "warm verify should skip Z3 via proof cache: stderr={}",
        String::from_utf8_lossy(&warm_v.stderr)
    );
    let warm_p = Command::new(&local_verify)
        .current_dir(&ws)
        .args(["prove", mod_rel])
        .output()
        .expect("warm prove");
    assert!(
        warm_p.status.success(),
        "warm prove should skip Z3 via proof cache"
    );

    // 4. `--no-cache` MUST bypass proof cache and fail against the failing sibling Z3.
    let nocache_v = Command::new(&local_verify)
        .current_dir(&ws)
        .args(["verify", spec_rel, "--no-cache"])
        .output()
        .expect("no-cache verify");
    assert!(
        !nocache_v.status.success(),
        "verify --no-cache must invoke Z3 and fail against failing sibling z3"
    );
    let nocache_p = Command::new(&local_verify)
        .current_dir(&ws)
        .args(["prove", mod_rel, "--no-cache"])
        .output()
        .expect("no-cache prove");
    assert!(
        !nocache_p.status.success(),
        "prove --no-cache must invoke Z3 and fail against failing sibling z3"
    );

    let _ = fs::remove_dir_all(&ws);
}

fn run_affected_planner(extra_args: &[&str]) -> serde_json::Value {
    let py = if cfg!(windows) { "python" } else { "python3" };
    let out = Command::new(py)
        .current_dir(repo_root())
        .arg("scripts/affected-plates.py")
        .args(extra_args)
        .arg("--json")
        .output()
        .expect("run scripts/affected-plates.py");
    assert!(
        out.status.success(),
        "affected-plates.py failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("parse planner json")
}

#[test]
fn affected_plates_dag_planner_scopes_docs_leaf_and_core_prs() {
    let docs = run_affected_planner(&[
        "--event",
        "pull_request",
        "--changed-file",
        "README.md",
        "--changed-file",
        "docs/spec.md",
    ]);
    assert_eq!(docs["scope"], "docs");
    assert_eq!(docs["run_ci"], false);
    assert_eq!(docs["run_cross_platform"], false);

    let leaf = run_affected_planner(&[
        "--event",
        "pull_request",
        "--changed-file",
        "plates/examples/ring_math.trn.v.md",
    ]);
    assert_eq!(leaf["scope"], "plate-leaf");
    assert_eq!(leaf["run_ci"], true);
    assert_eq!(leaf["run_cross_platform"], false);
    assert_eq!(leaf["affected_plates"], serde_json::json!(["examples"]));

    let core = run_affected_planner(&[
        "--event",
        "pull_request",
        "--changed-file",
        "plates/std/core/fmt.trn.v.md",
    ]);
    assert_eq!(core["scope"], "full");
    assert_eq!(core["run_ci"], true);
    assert_eq!(core["run_cross_platform"], true);
    let aff = core["affected_plates"]
        .as_array()
        .expect("affected_plates array");
    assert!(aff.iter().any(|v| v == "greeter"));
    assert!(aff.iter().any(|v| v == "tools/terrane_build"));

    let native = run_affected_planner(&[
        "--event",
        "pull_request",
        "--changed-file",
        "plates/native/x86_64_elf/.trn/emit.trn",
    ]);
    assert_eq!(native["scope"], "full");
    assert_eq!(native["run_cross_platform"], true);
    assert!(
        native["affected_plates"]
            .as_array()
            .expect("array")
            .iter()
            .any(|v| v == "tools/terrane_build")
    );

    let main_push = run_affected_planner(&["--event", "push"]);
    assert_eq!(main_push["scope"], "full");
    assert_eq!(main_push["run_ci"], true);
    assert_eq!(main_push["run_cross_platform"], true);
}
