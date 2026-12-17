//! End-to-end CLI tests for `terrane run [plate] [-- args...]`, `terrane build [plate]`,
//! `terrane plate inspect`, single-Plate root repos, and legacy single-`.trn` compatibility.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repo root")
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane_cli_exec_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn cli_zero_flag_run_and_build_in_multi_plate_workspace() {
    let root = repo_root();

    // Workspace has two executable Plates (`cli` and `greeter`), so ambiguous zero-arg `terrane run`
    // cleanly prompts the user to pick one, while named Plates run with zero flags.
    let ambig = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["run"])
        .output()
        .expect("run ambiguous multi-plate");
    assert!(!ambig.status.success());
    let ambig_err = String::from_utf8_lossy(&ambig.stderr);
    assert!(
        ambig_err.contains("cli") && ambig_err.contains("greeter"),
        "expected ambiguity message naming cli and greeter, got: {ambig_err}"
    );

    let out_cli = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["run", "cli", "--", "--version"])
        .output()
        .expect("run cli executable plate");
    assert!(
        out_cli.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_cli.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out_cli.stdout), "terrane 0.1.0\n");

    let out_default = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["run", "greeter"])
        .output()
        .expect("run greeter default");
    assert!(
        out_default.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_default.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out_default.stdout),
        "Hello, Terrane!\n"
    );

    let out_named = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["run", "greeter", "--", "World"])
        .output()
        .expect("run named plate");
    assert!(out_named.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out_named.stdout),
        "Hello, World!\n"
    );

    let out_inspect = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["plate", "inspect", "greeter"])
        .output()
        .expect("plate inspect greeter");
    assert!(out_inspect.status.success());
    assert!(
        String::from_utf8_lossy(&out_inspect.stdout).contains("entrypoint: greeter/main::main")
    );

    let tmp = unique_temp_dir("build_out");
    let wasm_out = tmp.join("greeter.wasm");
    let build = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "build",
            "greeter",
            "--verify",
            "-o",
            wasm_out.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("terrane build --verify");
    assert!(
        build.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(wasm_out.is_file() && fs::metadata(&wasm_out).expect("meta").len() > 32);

    let aot_out = tmp.join("greeter.cwasm");
    let build_aot = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "build",
            "greeter",
            "--aot",
            "-o",
            aot_out.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("terrane build --aot");
    assert!(
        build_aot.status.success(),
        "aot build failed: {}",
        String::from_utf8_lossy(&build_aot.stderr)
    );
    assert!(aot_out.is_file() && fs::metadata(&aot_out).expect("meta").len() > 64);

    fs::remove_dir_all(&tmp).ok();
}

#[test]
fn cli_zero_flag_run_and_build_in_single_plate_root_repo() {
    let dir = unique_temp_dir("single_root");
    fs::create_dir_all(dir.join(".trn")).expect("mkdir .trn");
    fs::write(
        dir.join("_plate.trn.v.md"),
        "# solo\n\n## Permissions\n- Only: io\n",
    )
    .expect("write manifest");
    fs::write(
        dir.join("main.trn.v.md"),
        "# solo/main\n\n## Permissions\n- Only: io\n\n## Behavior\n\n### `main() -> int`\n- Returns `result == 0`\n",
    )
    .expect("write main spec");
    fs::write(
        dir.join(".trn/main.trn"),
        "(module solo/main\n  (const MSG bytes \"Solo OK\\n\")\n  (fn main\n    (params)\n    (eff io)\n    (ens (eq result 0))\n    (ret i64)\n    (body\n      (do (host io.write_bytes MSG))\n      (ret 0))))\n",
    )
    .expect("write main trn");

    let run = Command::new(terrane_bin())
        .current_dir(&dir)
        .args(["run"])
        .output()
        .expect("single-plate run");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), "Solo OK\n");

    let build = Command::new(terrane_bin())
        .current_dir(&dir)
        .args(["build"])
        .output()
        .expect("single-plate build");
    assert!(
        build.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(dir.join(".trn/build/solo.wasm").is_file());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cli_legacy_single_trn_file_run_stays_compatible() {
    let root = repo_root();
    let out = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "run",
            "plates/examples/.trn/hello_world.trn",
            "--fn",
            "greet",
            "--args",
            "3",
        ])
        .output()
        .expect("legacy single-file run");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("result=3"));
}

#[test]
fn cli_run_executable_plate_with_confined_host_fs_root() {
    let root = repo_root();
    let plate_dir = unique_temp_dir("host_fs_plate");
    let data_dir = unique_temp_dir("host_fs_data");
    fs::create_dir_all(plate_dir.join(".trn")).expect("create .trn");
    fs::write(data_dir.join("input.txt"), b"hello-host-fs").expect("write input");

    fs::write(
        plate_dir.join("_plate.trn.v.md"),
        "# fs_echo\n\n## Permissions\n- Only: `alloc, io, fs`\n\n## Limits\n- Profile: standard\n",
    )
    .expect("write _plate");
    fs::write(
        plate_dir.join("main.trn.v.md"),
        "# fs_echo/main\n\n## Permissions\n- Only: `alloc, io, fs`\n\n## Behavior\n\n### `main(path: string) -> int`\n",
    )
    .expect("write main.trn.v.md");
    fs::write(
        plate_dir.join(".trn/main.trn"),
        "(module fs_echo/main\n\
           (fn main\n\
             (params (ref path bytes))\n\
             (eff alloc io fs)\n\
             (ret i64)\n\
             (body\n\
               (let data (host fs.read_bytes path))\n\
               (do (host io.write_bytes data))\n\
               (let ok (host fs.write_bytes \"out.txt\" data))\n\
               (if ok (then (ret 0)) (else (ret 1))))))\n",
    )
    .expect("write main.trn");

    // 1. Read + write confined to `--fs-root` succeeds and persists `out.txt`
    let run_rw = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "run",
            plate_dir.to_str().expect("utf8"),
            "--fs-root",
            data_dir.to_str().expect("utf8"),
            "--",
            "input.txt",
        ])
        .output()
        .expect("run host-fs rw");
    assert!(
        run_rw.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run_rw.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run_rw.stdout), "hello-host-fs");
    assert_eq!(
        fs::read(data_dir.join("out.txt")).expect("read out.txt"),
        b"hello-host-fs"
    );

    // 2. `--fs-read-only` still reads `input.txt` but blocks writing `out.txt` (returns exit code 1)
    let readonly_out = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "run",
            plate_dir.to_str().expect("utf8"),
            "--fs-root",
            data_dir.to_str().expect("utf8"),
            "--fs-read-only",
            "--",
            "input.txt",
        ])
        .output()
        .expect("run host-fs ro");
    assert_eq!(readonly_out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&readonly_out.stdout),
        "hello-host-fs"
    );

    // 3. Path traversal (`../Cargo.toml`) is rejected safely (reads empty bytes)
    let run_trav = Command::new(terrane_bin())
        .current_dir(&root)
        .args([
            "run",
            plate_dir.to_str().expect("utf8"),
            "--fs-root",
            data_dir.to_str().expect("utf8"),
            "--fs-read-only",
            "--",
            "../Cargo.toml",
        ])
        .output()
        .expect("run host-fs traversal");
    assert_eq!(run_trav.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&run_trav.stdout), "1\n");

    let _ = fs::remove_dir_all(&plate_dir);
    let _ = fs::remove_dir_all(&data_dir);
}
