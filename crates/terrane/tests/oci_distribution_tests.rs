use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
fn sha256_digest(data: &[u8]) -> String {
    let hex = terrane::wasm::call_cli_bytes(
        "sha256_hex",
        &[terrane::wasm::WasmArg::Bytes(data)],
        500_000_000,
    )
    .expect("cli.wasm::sha256_hex");
    format!("sha256:{}", String::from_utf8(hex).expect("utf8 hex"))
}
use terrane::spec::oci_tar::{encode_ustar, unpack_plate_tar};
use terrane::spec::{
    MEDIA_TYPE_OCI_MANIFEST, MEDIA_TYPE_PLATE_TAR, MEDIA_TYPE_WASM_COMPONENT, OciRef, VerifyConfig,
    inspect_plate, parse_spec, pull_plate_oci, push_plate_oci, verify_module_against_spec,
};
use terrane::wasm::{RunConfig, TypedVal, is_wasm_component, parse_module, run_component_typed};

#[derive(Default)]
struct RegistryState {
    blobs: BTreeMap<String, Vec<u8>>,
    manifests: BTreeMap<String, Vec<u8>>,
    require_bearer: bool,
    corrupt_blob_digest: Option<String>,
}

struct MockOciRegistry {
    addr: SocketAddr,
    state: Arc<Mutex<RegistryState>>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockOciRegistry {
    fn start(require_bearer: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock OCI registry");
        let addr = listener.local_addr().expect("local_addr");
        listener
            .set_nonblocking(true)
            .expect("set_nonblocking mock registry");
        let state = Arc::new(Mutex::new(RegistryState {
            require_bearer,
            ..RegistryState::default()
        }));
        let shutdown = Arc::new(AtomicBool::new(false));
        let reg_state = Arc::clone(&state);
        let stop_flag = Arc::clone(&shutdown);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = handle_conn(stream, addr, &reg_state);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            addr,
            state,
            shutdown,
            handle: Some(handle),
        }
    }

    fn ref_str(&self, repo: &str, tag: &str) -> String {
        format!("http://{}/{repo}:{tag}", self.addr)
    }
}

impl Drop for MockOciRegistry {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct MockReq {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

fn read_http_request(stream: &mut TcpStream) -> Option<MockReq> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let sep = loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
    };
    let head = std::str::from_utf8(&buf[..sep]).ok()?.to_owned();
    let mut lines = head.lines();
    let req_line = lines.next()?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = buf[sep + 4..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_len);
    Some(MockReq {
        method,
        path,
        headers,
        body,
    })
}

fn write_http_resp(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    headers: &[(&str, String)],
    body: &[u8],
) {
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (k, v) in headers {
        head.push_str(k);
        head.push_str(": ");
        head.push_str(v);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_conn(
    mut stream: TcpStream,
    addr: SocketAddr,
    state: &Arc<Mutex<RegistryState>>,
) -> Option<()> {
    let req = read_http_request(&mut stream)?;
    if req.path.starts_with("/token") {
        write_http_resp(
            &mut stream,
            200,
            "OK",
            &[("Content-Type", "application/json".to_owned())],
            br#"{"token":"mock-scoped-jwt"}"#,
        );
        return Some(());
    }

    if state.lock().ok()?.require_bearer {
        let authed = req
            .headers
            .get("authorization")
            .is_some_and(|v| v == "Bearer mock-scoped-jwt");
        if !authed {
            let challenge = format!(
                "Bearer realm=\"http://{addr}/token\",service=\"mock-oci\",scope=\"repository:all:pull,push\""
            );
            write_http_resp(
                &mut stream,
                401,
                "Unauthorized",
                &[("WWW-Authenticate", challenge)],
                b"unauthorized",
            );
            return Some(());
        }
    }

    handle_v2_route(&mut stream, &req, state)
}

fn handle_v2_route(
    stream: &mut TcpStream,
    req: &MockReq,
    state: &Arc<Mutex<RegistryState>>,
) -> Option<()> {
    let (path_only, query) = req.path.split_once('?').unwrap_or((&req.path, ""));
    let rest = path_only.strip_prefix("/v2/")?;

    if let Some((repo, tail)) = rest.split_once("/blobs/uploads/") {
        if req.method == "POST" {
            let loc = format!("/v2/{repo}/blobs/uploads/u1");
            write_http_resp(stream, 202, "Accepted", &[("Location", loc)], &[]);
            return Some(());
        }
        if req.method == "PUT" {
            let digest = query.strip_prefix("digest=").unwrap_or(tail);
            state
                .lock()
                .ok()?
                .blobs
                .insert(digest.to_owned(), req.body.clone());
            write_http_resp(stream, 201, "Created", &[], &[]);
            return Some(());
        }
    }

    if let Some((_, digest)) = rest.split_once("/blobs/") {
        let st = state.lock().ok()?;
        if req.method == "HEAD" {
            let (code, msg) = if st.blobs.contains_key(digest) {
                (200, "OK")
            } else {
                (404, "Not Found")
            };
            write_http_resp(stream, code, msg, &[], &[]);
            return Some(());
        }
        if req.method == "GET" {
            if let Some(mut blob) = st.blobs.get(digest).cloned() {
                if st.corrupt_blob_digest.as_deref() == Some(digest) && !blob.is_empty() {
                    blob[0] ^= 0xFF;
                }
                write_http_resp(stream, 200, "OK", &[], &blob);
            } else {
                write_http_resp(stream, 404, "Not Found", &[], &[]);
            }
            return Some(());
        }
    }

    if let Some((repo, reference)) = rest.split_once("/manifests/") {
        let key = format!("{repo}:{reference}");
        if req.method == "PUT" {
            let dig = sha256_digest(&req.body);
            let dig_key = format!("{repo}:{dig}");
            let mut st = state.lock().ok()?;
            st.manifests.insert(key, req.body.clone());
            st.manifests.insert(dig_key, req.body.clone());
            write_http_resp(
                stream,
                201,
                "Created",
                &[("Docker-Content-Digest", dig)],
                &[],
            );
            return Some(());
        }
        if req.method == "GET" {
            let st = state.lock().ok()?;
            if let Some(m) = st.manifests.get(&key) {
                write_http_resp(
                    stream,
                    200,
                    "OK",
                    &[("Content-Type", MEDIA_TYPE_OCI_MANIFEST.to_owned())],
                    m,
                );
            } else {
                write_http_resp(stream, 404, "Not Found", &[], &[]);
            }
            return Some(());
        }
    }

    write_http_resp(stream, 404, "Not Found", &[], b"not found");
    Some(())
}

fn unique_tmp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane_oci_test_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&dir).expect("mkdir tmp");
    dir
}

#[test]
fn ustar_tar_is_deterministic_and_rejects_traversal_and_symlinks() {
    let mut files = BTreeMap::new();
    files.insert("_plate.trn.v.md".to_owned(), b"# demo\n".to_vec());
    files.insert(".trn/main.trn".to_owned(), b"(module demo/main)\n".to_vec());
    let t1 = encode_ustar(&files).expect("encode 1");
    let t2 = encode_ustar(&files).expect("encode 2");
    assert_eq!(t1, t2, "USTAR tar output must be bit-for-bit deterministic");

    let mut bad = BTreeMap::new();
    bad.insert("../escape.trn".to_owned(), b"evil".to_vec());
    assert!(encode_ustar(&bad).is_err());

    // Craft a tar archive containing a symlink entry (typeflag '2') and ensure unpack rejects it.
    let mut symlink_tar = t1.clone();
    symlink_tar[156] = b'2';
    // Recompute header checksum so only typeflag rejection triggers.
    symlink_tar[148..156].fill(b' ');
    let sum: u64 = symlink_tar[..512].iter().map(|&b| u64::from(b)).sum();
    let chk = format!("{sum:06o}");
    symlink_tar[148..154].copy_from_slice(chk.as_bytes());
    symlink_tar[154] = 0;
    symlink_tar[155] = b' ';
    let dst = unique_tmp_dir("symlink");
    let err = unpack_plate_tar(&symlink_tar, &dst).expect_err("must reject symlink tar entry");
    assert!(err.contains("unsafe tar entry"), "unexpected err: {err}");
    let _ = std::fs::remove_dir_all(&dst);
}

#[test]
fn oci_push_and_pull_roundtrip_with_bearer_auth_and_component_layer() {
    let reg = MockOciRegistry::start(true);
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let plates_root = repo_root.join("plates");
    let oci_ref = OciRef::parse(&reg.ref_str("acme/greeter", "0.1.0")).expect("parse oci ref");

    let pushed = push_plate_oci(
        "greeter",
        &plates_root,
        std::slice::from_ref(&plates_root),
        &oci_ref,
        true,
        None,
    )
    .expect("push greeter plate + component");
    assert!(pushed.component_bytes.unwrap_or(0) > 100);

    // Verify stored OCI manifest has both Plate tar and standard Component layers.
    let manifest_raw = reg
        .state
        .lock()
        .expect("lock")
        .manifests
        .get("acme/greeter:0.1.0")
        .expect("manifest stored")
        .clone();
    let manifest_json: serde_json::Value =
        serde_json::from_slice(&manifest_raw).expect("manifest json");
    assert_eq!(manifest_json["mediaType"], MEDIA_TYPE_OCI_MANIFEST);
    let layers = manifest_json["layers"].as_array().expect("layers");
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0]["mediaType"], MEDIA_TYPE_PLATE_TAR);
    assert_eq!(layers[1]["mediaType"], MEDIA_TYPE_WASM_COMPONENT);

    // Pull with explicit BLAKE3 pin into an isolated output directory.
    let out = unique_tmp_dir("pull_greeter");
    let pulled = pull_plate_oci(
        &oci_ref,
        Some(&format!("blake3:{}", pushed.merkle_blake3)),
        Some(&out),
        None,
    )
    .expect("pull greeter plate");
    assert_eq!(pulled.plate, "greeter");
    assert_eq!(pulled.merkle_blake3, pushed.merkle_blake3);
    assert_eq!(pulled.manifest_digest, pushed.manifest_digest);

    // Execute the pulled `.component.wasm` directly via Wasmtime Component runtime!
    let comp_path = pulled.component_path.expect("component layer installed");
    let comp_bytes = std::fs::read(&comp_path).expect("read pulled component");
    assert!(is_wasm_component(&comp_bytes));
    let run = run_component_typed(
        &comp_bytes,
        "main",
        &[TypedVal::Bytes(b"OCI".to_vec())],
        &RunConfig::default(),
    )
    .expect("run pulled greeter component");
    assert_eq!(run.stdout, "Hello, OCI!\n");

    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn oci_pull_rejects_wrong_blake3_pin_and_corrupt_blob() {
    let reg = MockOciRegistry::start(false);
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let plates_root = repo_root.join("plates");
    let oci_ref = OciRef::parse(&reg.ref_str("acme/greeter", "1.0.0")).expect("parse ref");
    let pushed = push_plate_oci(
        "greeter",
        &plates_root,
        std::slice::from_ref(&plates_root),
        &oci_ref,
        false,
        None,
    )
    .expect("push");

    // 1. Wrong BLAKE3 pin must be rejected before installing.
    let out_bad_pin = unique_tmp_dir("bad_pin");
    let err_pin = pull_plate_oci(
        &oci_ref,
        Some("blake3:0000000000000000000000000000000000000000000000000000000000000000"),
        Some(&out_bad_pin),
        None,
    )
    .expect_err("wrong blake3 pin must fail");
    assert!(
        err_pin.contains("BLAKE3 pin mismatch"),
        "unexpected pin error: {err_pin}"
    );
    assert!(!out_bad_pin.join("_plate.trn.v.md").exists());

    // 2. Corrupt blob bytes on the registry must fail SHA-256 verification.
    let tar_digest = {
        let st = reg.state.lock().expect("lock");
        let m: serde_json::Value =
            serde_json::from_slice(&st.manifests["acme/greeter:1.0.0"]).expect("json");
        m["layers"][0]["digest"]
            .as_str()
            .expect("digest")
            .to_owned()
    };
    reg.state.lock().expect("lock").corrupt_blob_digest = Some(tar_digest);
    let out_corrupt = unique_tmp_dir("corrupt");
    let err_corrupt = pull_plate_oci(
        &oci_ref,
        Some(&pushed.merkle_blake3),
        Some(&out_corrupt),
        None,
    )
    .expect_err("corrupt blob must fail sha256 check");
    assert!(
        err_corrupt.contains("SHA-256 mismatch"),
        "unexpected corrupt error: {err_corrupt}"
    );

    let _ = std::fs::remove_dir_all(&out_bad_pin);
    let _ = std::fs::remove_dir_all(&out_corrupt);
}

#[test]
fn oci_pulled_plate_resolves_in_dependencies_with_blake3_pin() {
    let reg = MockOciRegistry::start(false);
    let tmp = unique_tmp_dir("dep_resolve");
    let src_root = tmp.join("src_plates");
    let math_dir = src_root.join("acme").join("math");
    std::fs::create_dir_all(math_dir.join(".trn")).expect("mkdir math");
    std::fs::write(
        math_dir.join("_plate.trn.v.md"),
        "# acme/math\n\n## Permissions\n- Only: pure\n",
    )
    .expect("write manifest");
    std::fs::write(
        math_dir.join("ops.trn.v.md"),
        "# acme/math/ops\n\n## Permissions\n- Only: pure\n\n## Behavior\n\n### `triple(x: int) -> int`\n\n- Given `-1000 <= x <= 1000`\n- Returns `result == x * 3`\n\n| x | returns |\n| --- | --- |\n| 7 | 21 |\n",
    )
    .expect("write spec");
    std::fs::write(
        math_dir.join(".trn").join("ops.trn"),
        "(module acme/math/ops\n  (fn triple\n    (params (val x i64))\n    (eff)\n    (req (and (ge x -1000) (le x 1000)))\n    (ens (eq result (mul x 3)))\n    (ret i64)\n    (body (ret (mul x 3)))))\n",
    )
    .expect("write trn");

    let oci_ref = OciRef::parse(&reg.ref_str("acme/math", "0.1.0")).expect("parse ref");
    let pushed = push_plate_oci(
        "acme/math",
        &src_root,
        std::slice::from_ref(&src_root),
        &oci_ref,
        false,
        None,
    )
    .expect("push acme/math");

    let oci_cache_plates = tmp.join("oci_cache").join("plates");
    let installed_math = oci_cache_plates.join("acme").join("math");
    let pulled = pull_plate_oci(
        &oci_ref,
        Some(&pushed.merkle_blake3),
        Some(&installed_math),
        None,
    )
    .expect("pull acme/math");
    let plan = inspect_plate("acme/math", &oci_cache_plates).expect("inspect pulled plate");
    assert_eq!(plan.merkle_hash, pulled.merkle_blake3);

    // Consumer depends on `acme/math` pinned by exact BLAKE3 Merkle root from OCI cache!
    let consumer_spec = parse_spec(&format!(
        "# app/calc\n\n## Permissions\n- Only: pure\n\n## Dependencies\n- `acme/math` (`blake3:{}`, allow: `pure`)\n\n## Behavior\n\n### `six_x(x: int) -> int`\n\n- Given `-100 <= x <= 100`\n- Returns `result == x * 6`\n\n| x | returns |\n| --- | --- |\n| 5 | 30 |\n",
        pulled.merkle_blake3
    ))
    .expect("parse consumer spec");
    let consumer_mod = parse_module(
        "(module app/calc\n  (fn six_x\n    (params (val x i64))\n    (eff)\n    (req (and (ge x -100) (le x 100)))\n    (ens (eq result (mul x 6)))\n    (ret i64)\n    (body (ret (mul (call acme/math/ops::triple x) 2)))))\n",
    )
    .expect("parse consumer mod");

    let cfg = VerifyConfig {
        plate_search_roots: vec![oci_cache_plates],
        ..VerifyConfig::default()
    };
    let report = verify_module_against_spec(&consumer_spec, &consumer_mod, &cfg);
    assert!(
        report.passed,
        "consumer verifying against OCI-pulled plate failed: {report:#?}"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn cli_plate_push_and_pull_end_to_end() {
    let reg = MockOciRegistry::start(true);
    let bin = env!("CARGO_BIN_EXE_terrane");
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let tmp = unique_tmp_dir("cli_oci");
    let oci_cache = tmp.join("cache");
    let oci_url = reg.ref_str("cli/greeter", "0.2.0");

    let push_out = std::process::Command::new(bin)
        .current_dir(&repo_root)
        .env("TERRANE_OCI_CACHE", &oci_cache)
        .args([
            "plate",
            "push",
            "greeter",
            &oci_url,
            "--component",
            "--json",
        ])
        .output()
        .expect("run plate push");
    assert!(
        push_out.status.success(),
        "plate push failed: {}",
        String::from_utf8_lossy(&push_out.stderr)
    );
    let push_json: serde_json::Value =
        serde_json::from_slice(&push_out.stdout).expect("parse push json");
    let merkle = push_json["merkle_blake3"].as_str().expect("merkle");

    let pull_out = std::process::Command::new(bin)
        .current_dir(&repo_root)
        .env("TERRANE_OCI_CACHE", &oci_cache)
        .args([
            "plate",
            "pull",
            &oci_url,
            "--hash",
            &format!("blake3:{merkle}"),
            "--json",
        ])
        .output()
        .expect("run plate pull");
    assert!(
        pull_out.status.success(),
        "plate pull failed: {}",
        String::from_utf8_lossy(&pull_out.stderr)
    );
    let pull_json: serde_json::Value =
        serde_json::from_slice(&pull_out.stdout).expect("parse pull json");
    assert_eq!(pull_json["merkle_blake3"], merkle);
    assert!(oci_cache.join("plates/greeter/_plate.trn.v.md").is_file());
    assert!(
        oci_cache
            .join("plates/greeter/.trn/build/greeter.component.wasm")
            .is_file()
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn http_request_enforces_fail_closed_sandbox_and_offline_sim_http() {
    let src = "(module http_req_test
      (fn call_req (params (ref req bytes)) (eff alloc http) (ret bytes)
        (body (ret (host http.request req)))))";
    let wasm = terrane::wasm::emit_wasm(&parse_module(src).expect("parse")).expect("emit");

    let build_req = |method: &str, url: &str| {
        let mut w = terrane::wasm::tlv::TlvWriter::with_capacity(64);
        w.push_u8(1);
        w.push_u32_str(method);
        w.push_u32_str(url);
        w.push_u32(0);
        w.push_u8(0);
        w.push_u32(0);
        w.into_vec()
    };

    // 1. Default (`http_live == false`) routes deterministically through offline SimHttp.
    let mut cfg = RunConfig::default();
    cfg.http_routes.insert(
        "GET https://registry.test/v2/".to_owned(),
        terrane::wasm::SimHttpResponse::ok(b"ok-sim".to_vec()),
    );
    let r = terrane::wasm::run_wasm_args(
        &wasm,
        "call_req",
        &[terrane::wasm::WasmArg::Bytes(&build_req(
            "GET",
            "https://registry.test/v2/",
        ))],
        terrane::wasm::OutputKind::Bytes,
        &cfg,
    )
    .expect("sim http.request");
    let out = r.output_bytes.expect("bytes");
    assert_eq!(out[0], 0, "expected ok tag");
    assert_eq!(out[1], 0, "expected mode 0 structured SimHttp");
    assert_eq!(u16::from_le_bytes([out[2], out[3]]), 200);
    assert!(out.ends_with(b"ok-sim"));

    // 2. Host allowlist blocks unlisted hosts even in live mode.
    let mut allow_cfg = RunConfig {
        http_live: true,
        ..RunConfig::default()
    };
    allow_cfg
        .http_allowed_hosts
        .insert("allowed.example".to_owned());
    let denied = terrane::wasm::run_wasm_args(
        &wasm,
        "call_req",
        &[terrane::wasm::WasmArg::Bytes(&build_req(
            "GET",
            "http://127.0.0.1:9/v2/",
        ))],
        terrane::wasm::OutputKind::Bytes,
        &allow_cfg,
    )
    .expect("denied host");
    let denied_out = denied.output_bytes.expect("bytes");
    assert_eq!(denied_out[0], 1, "expected error tag for blocked host");
    assert!(String::from_utf8_lossy(&denied_out).contains("not allowed"));

    // 3. Read-only mode denies non-GET/HEAD methods.
    let ro_cfg = RunConfig {
        http_read_only: true,
        ..RunConfig::default()
    };
    let ro = terrane::wasm::run_wasm_args(
        &wasm,
        "call_req",
        &[terrane::wasm::WasmArg::Bytes(&build_req(
            "PUT",
            "https://registry.test/v2/x",
        ))],
        terrane::wasm::OutputKind::Bytes,
        &ro_cfg,
    )
    .expect("read-only");
    let ro_out = ro.output_bytes.expect("bytes");
    assert_eq!(ro_out[0], 1, "expected error tag for read-only PUT");
    assert!(String::from_utf8_lossy(&ro_out).contains("read-only"));
}
