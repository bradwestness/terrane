//! End-to-end tests for versioned `~/.terrane/` shim dispatch, sibling `z3` lookup priority,
//! pure-Terrane `terrane upgrade` (SHA-256 verification, atomic upgrade, rollback, package-manager
//! ownership guard), `install.sh`, and Homebrew/Scoop/Winget manifest generation.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;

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

fn host_triple() -> &'static str {
    if cfg!(windows) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(target_os = "macos") {
        "aarch64-apple-darwin"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64-unknown-linux-gnu"
    } else {
        "x86_64-unknown-linux-gnu"
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let raw = terrane::wasm::call_cli_bytes(
        "sha256_hex",
        &[terrane::wasm::WasmArg::Bytes(data)],
        5_000_000_000,
    )
    .expect("sha256_hex");
    String::from_utf8(raw).expect("utf8 sha256")
}

/// Starts a minimal single-threaded HTTP/1.1 fixture server on `127.0.0.1:0`.
struct MockReleaseServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockReleaseServer {
    fn start(routes: BTreeMap<String, (u16, Vec<u8>)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().expect("local addr");
        listener
            .set_nonblocking(true)
            .expect("set_nonblocking mock server");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut buf = [0u8; 4096];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let path = req
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/");
                        let (status, body) = routes
                            .get(path)
                            .cloned()
                            .unwrap_or_else(|| (404, b"not found".to_vec()));
                        let reason = if status == 200 { "OK" } else { "Not Found" };
                        let header = format!(
                            "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(&body);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base_url: format!("http://{addr}"),
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for MockReleaseServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[cfg(unix)]
#[test]
fn native_smt_z3_prefers_sibling_z3_before_system_paths() {
    use std::os::unix::fs::PermissionsExt;

    let bin = env!("CARGO_BIN_EXE_terrane");
    let dir = std::env::temp_dir().join(format!("terrane_sib_z3_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir sib_z3");

    let trn = dir.join("probe_z3.trn");
    let exe = dir.join("probe_z3");
    fs::write(
        &trn,
        r#"(module probe_z3
  (fn main (params) (eff alloc io smt) (ret i64)
    (body
      (let out (host smt.z3 "(check-sat)\n"))
      (do (host io.write_bytes out))
      (ret 0))))"#,
    )
    .expect("write probe_z3.trn");

    let emit = Command::new(bin)
        .args(["emit"])
        .arg(&trn)
        .args(["-o"])
        .arg(&exe)
        .arg("--native")
        .output()
        .expect("emit native probe_z3");
    assert!(
        emit.status.success(),
        "emit failed: {}",
        String::from_utf8_lossy(&emit.stderr)
    );

    // Place an executable sibling `z3` in the same directory as `probe_z3`.
    let sib_z3 = dir.join("z3");
    fs::write(
        &sib_z3,
        "#!/bin/sh\ncat >/dev/null\nprintf 'unsat\\n;sibling-z3-marker\\n'\n",
    )
    .expect("write mock sibling z3");
    fs::set_permissions(&sib_z3, fs::Permissions::from_mode(0o755)).expect("chmod +x z3");

    let run = Command::new(&exe).output().expect("run probe_z3");
    assert_eq!(run.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains(";sibling-z3-marker"),
        "expected sibling z3 output before system z3, got: {stdout:?}"
    );

    // Removing sibling z3 falls back cleanly to system z3.
    fs::remove_file(&sib_z3).expect("remove mock sibling z3");
    let run_sys = Command::new(&exe).output().expect("run probe_z3 fallback");
    assert_eq!(run_sys.status.code(), Some(0));
    let sys_out = String::from_utf8_lossy(&run_sys.stdout);
    assert!(
        sys_out.contains("sat") && !sys_out.contains(";sibling-z3-marker"),
        "expected system z3 fallback output, got: {sys_out:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
struct UpgradeFixture {
    root: PathBuf,
    shim_bin: PathBuf,
    net_bin: PathBuf,
    installed_shim: PathBuf,
    archive_sha: String,
    server: MockReleaseServer,
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn build_mock_release_fixture(dir: &Path) -> UpgradeFixture {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let build_dir = dir.join("built");
    fs::create_dir_all(&build_dir).expect("mkdir built");

    let shim_bin = build_dir.join(exe_name("terrane"));
    let net_bin = build_dir.join(exe_name("terrane-net"));
    for (plate, out) in [
        ("plates/tools/terrane", &shim_bin),
        ("plates/tools/terrane_net", &net_bin),
    ] {
        let res = Command::new(bin)
            .current_dir(repo_root())
            .args(["build", plate, "--native", "-o"])
            .arg(out)
            .output()
            .expect("build native tool");
        assert!(
            res.status.success(),
            "build {plate} failed: {}",
            String::from_utf8_lossy(&res.stderr)
        );
    }

    let root = dir.join("terrane_home");
    let root_bin = root.join("bin");
    let v060_bin = root.join("toolchains").join("0.6.0").join("bin");
    fs::create_dir_all(&root_bin).expect("mkdir root/bin");
    fs::create_dir_all(&v060_bin).expect("mkdir v060/bin");
    fs::copy(&shim_bin, root_bin.join(exe_name("terrane"))).expect("install shim");
    fs::copy(&shim_bin, v060_bin.join(exe_name("terrane"))).expect("install v060 terrane");
    fs::copy(&net_bin, v060_bin.join(exe_name("terrane-net"))).expect("install v060 net");
    fs::copy(&shim_bin, v060_bin.join(exe_name("terrane-build"))).expect("install v060 build");
    fs::write(v060_bin.join(exe_name("z3")), b"mock-sibling-z3-v060").expect("install v060 z3");
    fs::write(root.join("current"), "0.6.0\n").expect("write current=0.6.0");

    let pkg_stage = dir.join("pkg_v070");
    fs::create_dir_all(&pkg_stage).expect("mkdir pkg_v070");
    fs::copy(&shim_bin, pkg_stage.join(exe_name("terrane"))).expect("stage terrane");
    fs::copy(&net_bin, pkg_stage.join(exe_name("terrane-net"))).expect("stage terrane-net");
    fs::copy(&shim_bin, pkg_stage.join(exe_name("terrane-build"))).expect("stage terrane-build");

    let triple = host_triple();
    let archive_name = if cfg!(windows) {
        format!("terrane-native-{triple}.zip")
    } else {
        format!("terrane-native-{triple}.tar.gz")
    };
    let archive_path = dir.join(&archive_name);
    let mut tar_cmd = if cfg!(windows) {
        let mut c = Command::new("tar.exe");
        c.args(["-a", "-cf"])
            .arg(&archive_path)
            .arg("-C")
            .arg(&pkg_stage)
            .args(["terrane.exe", "terrane-net.exe", "terrane-build.exe"]);
        c
    } else {
        let mut c = Command::new("tar");
        c.args(["-czf"])
            .arg(&archive_path)
            .arg("-C")
            .arg(&pkg_stage)
            .args(["terrane", "terrane-net", "terrane-build"]);
        c
    };
    let tar_out = tar_cmd.output().expect("pack mock release archive");
    assert!(
        tar_out.status.success(),
        "archive pack failed: {}",
        String::from_utf8_lossy(&tar_out.stderr)
    );
    let archive_bytes = fs::read(&archive_path).expect("read archive");
    let archive_sha = sha256_hex(&archive_bytes);

    let mut routes = BTreeMap::new();
    routes.insert(
        "/latest.json".to_owned(),
        (200, br#"{"tag_name": "v0.7.0"}"#.to_vec()),
    );
    routes.insert(
        "/v0.7.0/SHA256SUMS.txt".to_owned(),
        (200, format!("{archive_sha}  {archive_name}\n").into_bytes()),
    );
    routes.insert(
        format!("/v0.7.0/{archive_name}"),
        (200, archive_bytes.clone()),
    );
    routes.insert(
        "/v0.7.1/SHA256SUMS.txt".to_owned(),
        (
            200,
            format!("{}  {archive_name}\n", "0".repeat(64)).into_bytes(),
        ),
    );
    routes.insert(format!("/v0.7.1/{archive_name}"), (200, archive_bytes));

    UpgradeFixture {
        installed_shim: root_bin.join(exe_name("terrane")),
        root,
        shim_bin,
        net_bin,
        archive_sha,
        server: MockReleaseServer::start(routes),
    }
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_shim_version(shim: &Path, expected: &str) {
    let out = Command::new(shim)
        .arg("--version")
        .output()
        .expect("run shim --version");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), expected);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_upgrade_and_rollback(fx: &UpgradeFixture) {
    assert_shim_version(&fx.installed_shim, "terrane 0.6.0");

    let chk = Command::new(&fx.installed_shim)
        .args([
            "upgrade",
            "--check",
            "--source",
            &fx.server.base_url,
            "--json",
        ])
        .output()
        .expect("run upgrade --check");
    assert_eq!(chk.status.code(), Some(0));
    let cj: serde_json::Value = serde_json::from_slice(&chk.stdout).expect("parse check JSON");
    assert_eq!(cj["ok"], true);
    assert_eq!(cj["current_version"], "0.6.0");
    assert_eq!(cj["latest_version"], "0.7.0");
    assert_eq!(cj["update_available"], true);

    let bad = Command::new(&fx.installed_shim)
        .args([
            "upgrade",
            "--version",
            "0.7.1",
            "--source",
            &fx.server.base_url,
            "--json",
        ])
        .output()
        .expect("run bad sha upgrade");
    assert_eq!(bad.status.code(), Some(1));
    let bj: serde_json::Value = serde_json::from_slice(&bad.stdout).expect("parse bad JSON");
    assert_eq!(bj["ok"], false);
    assert!(
        bj["error"]
            .as_str()
            .unwrap_or("")
            .contains("SHA-256 verification failed")
    );
    assert_eq!(
        fs::read_to_string(fx.root.join("current")).unwrap().trim(),
        "0.6.0"
    );
    assert!(!fx.root.join("toolchains").join("0.7.1").exists());

    let upg = Command::new(&fx.installed_shim)
        .args(["upgrade", "--source", &fx.server.base_url, "--json"])
        .output()
        .expect("run upgrade");
    assert_eq!(
        upg.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&upg.stdout),
        String::from_utf8_lossy(&upg.stderr)
    );
    let uj: serde_json::Value = serde_json::from_slice(&upg.stdout).expect("parse upgrade JSON");
    assert_eq!(uj["ok"], true);
    assert_eq!(uj["action"], "upgrade");
    assert_eq!(uj["from"], "0.6.0");
    assert_eq!(uj["to"], "0.7.0");
    assert_eq!(uj["sha256"], fx.archive_sha);
    assert_eq!(
        fs::read(
            fx.root
                .join("toolchains")
                .join("0.7.0")
                .join("bin")
                .join(exe_name("z3"))
        )
        .expect("carried over sibling z3"),
        b"mock-sibling-z3-v060"
    );
    assert_shim_version(&fx.installed_shim, "terrane 0.7.0");

    let rb = Command::new(&fx.installed_shim)
        .args(["upgrade", "--rollback", "--json"])
        .output()
        .expect("run rollback");
    assert_eq!(rb.status.code(), Some(0));
    let rj: serde_json::Value = serde_json::from_slice(&rb.stdout).expect("parse rollback JSON");
    assert_eq!(rj["action"], "rollback");
    assert_eq!(rj["from"], "0.7.0");
    assert_eq!(rj["to"], "0.6.0");
    assert_shim_version(&fx.installed_shim, "terrane 0.6.0");
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_pkg_manager_guard_and_installer(dir: &Path, fx: &UpgradeFixture) {
    let brew_bin = dir
        .join("opt")
        .join("homebrew")
        .join("Cellar")
        .join("terrane")
        .join("0.6.0")
        .join("bin");
    fs::create_dir_all(&brew_bin).expect("mkdir mock brew bin");
    fs::copy(&fx.shim_bin, brew_bin.join(exe_name("terrane"))).expect("copy brew shim");
    fs::copy(&fx.net_bin, brew_bin.join(exe_name("terrane-net"))).expect("copy brew net");
    let brew_upg = Command::new(brew_bin.join(exe_name("terrane")))
        .args(["upgrade", "--json"])
        .output()
        .expect("run brew-managed upgrade");
    assert_eq!(brew_upg.status.code(), Some(1));
    let mj: serde_json::Value = serde_json::from_slice(&brew_upg.stdout).expect("parse brew JSON");
    assert_eq!(mj["ok"], false);
    assert_eq!(mj["managed_by"], "homebrew");
    assert_eq!(mj["hint"], "brew upgrade terrane");

    #[cfg(unix)]
    {
        let inst_home = dir.join("installer_home");
        let inst = Command::new("sh")
            .arg(repo_root().join("install.sh"))
            .env("TERRANE_HOME", &inst_home)
            .env("TERRANE_BASE_URL", &fx.server.base_url)
            .output()
            .expect("run install.sh");
        assert!(
            inst.status.success(),
            "install.sh failed: stdout={} stderr={}",
            String::from_utf8_lossy(&inst.stdout),
            String::from_utf8_lossy(&inst.stderr)
        );
        assert_eq!(
            fs::read_to_string(inst_home.join("current"))
                .unwrap()
                .trim(),
            "0.7.0"
        );
        assert_shim_version(&inst_home.join("bin/terrane"), "terrane 0.7.0");
    }
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn versioned_shim_upgrade_sha256_rollback_pkg_guard_and_installer_e2e() {
    let dir = std::env::temp_dir().join(format!("terrane_upg_e2e_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let fx = build_mock_release_fixture(&dir);
    assert_upgrade_and_rollback(&fx);
    assert_pkg_manager_guard_and_installer(&dir, &fx);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn packaging_manifest_generator_produces_valid_homebrew_scoop_and_winget() {
    let dir = std::env::temp_dir().join(format!("terrane_pkg_gen_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir pkg_gen");

    let sums = dir.join("SHA256SUMS.txt");
    let d1 = "a".repeat(64);
    let d2 = "b".repeat(64);
    let d3 = "c".repeat(64);
    let d4 = "d".repeat(64);
    let d5 = "e".repeat(64);
    fs::write(
        &sums,
        format!(
            "{d1}  terrane-native-aarch64-apple-darwin.tar.gz\n\
             {d2}  terrane-x86_64-apple-darwin.tar.gz\n\
             {d3}  terrane-native-aarch64-unknown-linux-gnu.tar.gz\n\
             {d4}  terrane-native-x86_64-unknown-linux-gnu.tar.gz\n\
             {d5}  terrane-native-x86_64-pc-windows-msvc.zip\n"
        ),
    )
    .expect("write SHA256SUMS.txt");

    let out = dir.join("manifests");
    let py = if Path::new("/usr/bin/python3").exists() {
        "python3"
    } else {
        "python"
    };
    let status = Command::new(py)
        .arg(repo_root().join("deploy/packaging/generate_manifests.py"))
        .args(["--version", "0.7.0", "--sha256sums"])
        .arg(&sums)
        .args(["--out-dir"])
        .arg(&out)
        .output()
        .expect("run generate_manifests.py");
    assert!(
        status.status.success(),
        "generate_manifests.py failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );

    let rb = fs::read_to_string(out.join("homebrew/Formula/terrane.rb")).expect("read terrane.rb");
    assert!(rb.contains("version \"0.7.0\""));
    assert!(rb.contains(&format!("sha256 \"{d1}\"")));
    assert!(rb.contains(&format!("sha256 \"{d4}\"")));
    assert!(rb.contains("depends_on \"z3\""));

    let scoop: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out.join("scoop/bucket/terrane.json")).expect("read terrane.json"),
    )
    .expect("parse scoop JSON");
    assert_eq!(scoop["version"], "0.7.0");
    assert_eq!(scoop["architecture"]["64bit"]["hash"], d5);

    let wg_inst =
        fs::read_to_string(out.join(
            "winget/manifests/b/bradwestness/terrane/0.7.0/bradwestness.terrane.installer.yaml",
        ))
        .expect("read winget installer yaml");
    assert!(wg_inst.contains(&format!("InstallerSha256: {}", d5.to_uppercase())));

    let _ = fs::remove_dir_all(&dir);
}
