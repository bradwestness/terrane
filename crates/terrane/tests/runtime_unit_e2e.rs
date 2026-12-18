//! Public-API runtime, bridge, and companion-path tests extracted from `crates/terrane/src/`.

use std::path::Path;
use terrane::spec::resolve_spec_module_path;
use terrane::wasm::{
    OutputKind, RunConfig, SimHttpResponse, WasmArg, emit_wasm, parse_module, precompile_aot,
    run_wasm, run_wasm_args,
};

#[test]
fn emits_valid_wasm_and_runs_with_fuel_and_arena() {
    let m = parse_module(
        "(module arena_demo
           (fn sum_three
             (params (val a i64) (val b i64) (val c i64))
             (eff alloc io)
             (ret i64)
             (body
               (let buf (alloc 3))
               (store buf 0 a)
               (store buf 1 b)
               (store buf 2 c)
               (let total (add (add (load buf 0) (load buf 1)) (load buf 2)))
               (do (host io.write_i64 total))
               (ret total))))",
    )
    .expect("parse");

    let wasm = emit_wasm(&m).expect("emit wasm");
    let aot = precompile_aot(&wasm).expect("precompile aot");
    assert!(aot.len() > 16);

    let res = run_wasm(&wasm, "sum_three", &[10, 20, 12], &RunConfig::default()).expect("run");
    assert_eq!(res.return_value.as_deref(), Some("42"));
    assert_eq!(res.io_log, vec![42]);
    assert_eq!(res.arena_bytes_used, 24);
    assert!(res.fuel_consumed > 0);
}

#[test]
fn emits_and_executes_unit_and_payload_enums_with_match_and_break() {
    let unit_mod = parse_module(
        "(module unit_enum_demo
           (enum Phase (variant Init) (variant Run) (variant Done))
           (fn step_until_done
             (params (val start Phase))
             (eff)
             (ret i64)
             (body
               (let_mut cur start)
               (let_mut steps 0)
               (while (not (is cur Done))
                 (match cur
                   (case (Init) (set cur (make Phase Run)))
                   (case (Run) (set cur (make Phase Done)))
                   (case (Done) (break)))
                 (set steps (add steps 1)))
               (ret (add (mul steps 10) (tag cur))))))",
    )
    .expect("parse unit_enum_demo");
    let unit_wasm = emit_wasm(&unit_mod).expect("emit unit enum wasm");
    let r0 = run_wasm(&unit_wasm, "step_until_done", &[0], &RunConfig::default()).expect("run");
    assert_eq!(r0.return_value.as_deref(), Some("22"));
    assert_eq!(r0.arena_bytes_used, 0);

    let pay_mod = parse_module(
        "(module shape_demo
           (enum Shape
             (variant Circle i64)
             (variant Rect i64 i64)
             (variant Empty))
           (fn area_score
             (params (val kind i64) (val a i64) (val b i64))
             (eff alloc)
             (ret i64)
             (body
               (let_mut s (make Shape Empty))
               (if (eq kind 1) (then (set s (make Shape Circle a))))
               (if (eq kind 2) (then (set s (make Shape Rect a b))))
               (match s
                 (case (Circle r) (ret (mul 3 (mul r r))))
                 (case (Rect w h) (ret (mul w h)))
                 (case (Empty) (ret 0))))))",
    )
    .expect("parse shape_demo");
    let pay_wasm = emit_wasm(&pay_mod).expect("emit shape wasm");
    let rc = run_wasm(&pay_wasm, "area_score", &[1, 4, 0], &RunConfig::default()).expect("c");
    assert_eq!(rc.return_value.as_deref(), Some("48"));
    let rr = run_wasm(&pay_wasm, "area_score", &[2, 6, 7], &RunConfig::default()).expect("r");
    assert_eq!(rr.return_value.as_deref(), Some("42"));
    let re = run_wasm(&pay_wasm, "area_score", &[0, 9, 9], &RunConfig::default()).expect("e");
    assert_eq!(re.return_value.as_deref(), Some("0"));
}

#[test]
fn structured_async_join_max_time_and_race_min_time_with_cancellation() {
    let m = parse_module(
        "(module async_rt_demo
           (fn work
             (params (val id i64) (val ms i64))
             (eff async io)
             (ret i64)
             (body
               (do (host async.sleep_ms ms))
               (do (host async.yield))
               (do (host io.write_i64 id))
               (ret id)))
           (fn run_join
             (params (val t1 i64) (val t2 i64))
             (eff async io clock)
             (ret i64)
             (body
               (let start (host clock.now))
               (scope
                 (join
                   (let a (call work 101 t1))
                   (let b (call work 202 t2)))
                 (let end (host clock.now))
                 (do (host io.write_i64 (add a b)))
                 (ret (sub end start)))))
           (fn run_race
             (params (val t1 i64) (val t2 i64))
             (eff async io clock)
             (ret i64)
             (body
               (let start (host clock.now))
               (let winner (race (call work 11 t1) (call work 22 t2)))
               (let end (host clock.now))
               (do (host io.write_i64 (sub end start)))
               (ret winner))))",
    )
    .expect("parse async_rt_demo");

    let wasm = emit_wasm(&m).expect("emit async_rt_demo");
    let cfg = RunConfig {
        seed: 42,
        start_clock: 1_000,
        clock_step: 0,
        fuel_limit: 1_000_000,
        ..RunConfig::default()
    };

    let j = run_wasm(&wasm, "run_join", &[30, 80], &cfg).expect("run_join");
    assert_eq!(j.return_value.as_deref(), Some("80"));
    assert_eq!(j.io_log, vec![101, 202, 303]);
    assert_eq!(j.async_cancellations, 0);

    let r = run_wasm(&wasm, "run_race", &[90, 15], &cfg).expect("run_race");
    assert_eq!(r.return_value.as_deref(), Some("22"));
    assert_eq!(r.io_log, vec![22, 15]);
    assert_eq!(r.async_cancellations, 1);

    let t_a = run_wasm(&wasm, "run_race", &[25, 25], &cfg).expect("tie a");
    let t_b = run_wasm(&wasm, "run_race", &[25, 25], &cfg).expect("tie b");
    assert_eq!(t_a, t_b);
    assert_eq!(t_a.async_cancellations, 1);

    let shadow_mod = parse_module(
        "(module scope_shadow_rt
           (fn keep_outer
             (params)
             (eff async)
             (ret i64)
             (body
               (let x 10)
               (scope
                 (let x 99)
                 (do (host async.yield)))
               (ret x))))",
    )
    .expect("parse scope_shadow_rt");
    let shadow_wasm = emit_wasm(&shadow_mod).expect("emit scope_shadow_rt");
    let sh = run_wasm(&shadow_wasm, "keep_outer", &[], &cfg).expect("run keep_outer");
    assert_eq!(sh.return_value.as_deref(), Some("10"));
}

#[test]
fn http_race_preserves_winning_last_status_across_seeds() {
    let m = parse_module(
        "(module race_http_status
           (fn race_status
             (params)
             (eff async http)
             (ret i64)
             (body
               (let _body (race
                 (host http.get \"https://fast.test/ok\")
                 (host http.get \"https://slow.test/err\")))
               (ret (host http.last_status)))))",
    )
    .expect("parse race_http_status");
    let wasm = emit_wasm(&m).expect("emit");
    let mut cfg = RunConfig::default();
    cfg.http_routes.insert(
        "GET https://fast.test/ok".to_owned(),
        SimHttpResponse::ok(b"ok".to_vec()).with_latency(10),
    );
    cfg.http_routes.insert(
        "GET https://slow.test/err".to_owned(),
        SimHttpResponse::with_status(503, Vec::new()).with_latency(100),
    );
    for seed in 1u64..=10 {
        let run = run_wasm(
            &wasm,
            "race_status",
            &[],
            &RunConfig {
                seed,
                ..cfg.clone()
            },
        )
        .expect("run");
        assert_eq!(run.return_value.as_deref(), Some("200"), "seed={seed}");
        assert_eq!(run.async_cancellations, 1);
    }
}

#[test]
fn run_wasm_args_supports_arbitrary_interleaved_argument_order() {
    let src = r"(module demo/interleaved
      (fn mix
        (params (val a i64) (ref b1 bytes) (val c i64) (ref nums buf) (ref b2 bytes))
        (eff)
        (req (and (ge (len b1) 1) (ge (len nums) 2) (ge (len b2) 1)))
        (ret i64)
        (body
          (ret (add a (add (load_u8 b1 0) (add c (add (load nums 1) (load_u8 b2 0)))))))))";
    let m = parse_module(src).expect("parse");
    let wasm = emit_wasm(&m).expect("emit");
    let res = run_wasm_args(
        &wasm,
        "mix",
        &[
            WasmArg::Scalar(10),
            WasmArg::Bytes(b"A"),
            WasmArg::Scalar(5),
            WasmArg::I64Buf(&[100, 200]),
            WasmArg::Bytes(b"\x07"),
        ],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run");
    assert_eq!(res.return_i64, 10 + 65 + 5 + 200 + 7);
}

#[test]
fn resolve_trn_companion_maps_standalone_plates() {
    assert_eq!(
        resolve_spec_module_path(Path::new("plates")),
        Path::new("plates")
    );
    assert_eq!(
        resolve_spec_module_path(Path::new("plates/std")),
        Path::new("plates/std")
    );
    assert_eq!(
        resolve_spec_module_path(Path::new("plates/examples/arena_sum.trn.v.md")),
        Path::new("plates/examples/.trn/arena_sum.trn")
    );
    assert_eq!(
        resolve_spec_module_path(Path::new("/repo/plates/compiler/ir_checker.trn.v.md")),
        Path::new("/repo/plates/compiler/.trn/ir_checker.trn")
    );
    assert_eq!(
        resolve_spec_module_path(Path::new("custom/foo.trn.v.md")),
        Path::new("custom/.trn/foo.trn")
    );
}

#[test]
fn sanitize_http_url_validates_host_ipv6_and_ports() {
    use terrane::wasm::sanitize_http_url;
    assert_eq!(
        sanitize_http_url("https://API.Example.COM:8443/v1?q=1"),
        Some((
            "api.example.com".to_owned(),
            "https://API.Example.COM:8443/v1?q=1".to_owned(),
        ))
    );
    assert_eq!(
        sanitize_http_url("http://[::1]:8080/health"),
        Some(("::1".to_owned(), "http://[::1]:8080/health".to_owned()))
    );
    assert_eq!(sanitize_http_url("https://api.example.com:0/x"), None);
    assert_eq!(sanitize_http_url("https://api.example.com:99999/x"), None);
    assert_eq!(sanitize_http_url("https://api.example.com:bad/x"), None);
    assert_eq!(sanitize_http_url("https://[::1]evil/x"), None);
    assert_eq!(sanitize_http_url("https://user@api.example.com/x"), None);
    assert_eq!(sanitize_http_url("file:///etc/passwd"), None);
}

#[test]
fn sanitize_db_key_rejects_traversal_and_control_chars() {
    use terrane::wasm::sanitize_db_key;
    assert_eq!(
        sanitize_db_key("tenant_a:orders/2026"),
        Some("tenant_a:orders/2026".to_owned())
    );
    assert_eq!(sanitize_db_key(""), None);
    assert_eq!(sanitize_db_key(":leading"), None);
    assert_eq!(sanitize_db_key("trailing:"), None);
    assert_eq!(sanitize_db_key("../escape"), None);
    assert_eq!(sanitize_db_key("has space"), None);
    assert_eq!(sanitize_db_key("bad\\slash"), None);
}

#[test]
fn sanitize_net_addr_validates_host_ipv6_and_ports() {
    use terrane::wasm::sanitize_net_addr;
    assert_eq!(
        sanitize_net_addr("SVC.Internal:5432"),
        Some((
            "svc.internal".to_owned(),
            5432,
            "svc.internal:5432".to_owned()
        ))
    );
    assert_eq!(
        sanitize_net_addr("[::1]:9000"),
        Some(("::1".to_owned(), 9000, "[::1]:9000".to_owned()))
    );
    assert_eq!(sanitize_net_addr("svc.internal"), None);
    assert_eq!(sanitize_net_addr("svc.internal:0"), None);
    assert_eq!(sanitize_net_addr("svc.internal:70000"), None);
    assert_eq!(sanitize_net_addr("https://svc.internal:80"), None);
    assert_eq!(sanitize_net_addr("bad host:80"), None);
}

#[test]
fn proof_cache_key_is_deterministic_and_version_scoped() {
    use terrane::smt::proof_cache_key;
    let a = proof_cache_key("Z3 version 4.13.0", "(assert false)\n(check-sat)");
    let b = proof_cache_key("Z3 version 4.13.0", "(assert false)\n(check-sat)");
    let c = proof_cache_key("Z3 version 4.14.0", "(assert false)\n(check-sat)");
    let d = proof_cache_key("Z3 version 4.13.0", "(assert true)\n(check-sat)");
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_ne!(a, d);
}

#[test]
fn pooled_parallel_z3_proves_sat_unsat_and_recovers_after_error() {
    use terrane::smt::{ObligationStatus, SmtError, Z3Config, prove_smt_bundle};
    let cfg = Z3Config {
        use_cache: false,
        ..Z3Config::default()
    };
    let bundle = "\
;@@QUERY f|postcondition|1:1|x=x\n(declare-const x Int)\n(assert (not (= (+ x 0) x)))\n(check-sat)\n\
;@@QUERY f|postcondition|1:1|x=x\n(declare-const x Int)\n(assert (not (>= x 0)))\n(check-sat)\n\
;@@QUERY f|postcondition|1:1|x=x\n(declare-const x Int)\n(assert (not (>= (* x x) 0)))\n(check-sat)\n";
    let rep = prove_smt_bundle("pool_test", bundle, &cfg).expect("parallel prove");
    assert_eq!(rep.obligations.len(), 3);
    assert_eq!(rep.obligations[0].status, ObligationStatus::Proved);
    assert_eq!(rep.obligations[1].status, ObligationStatus::Counterexample);
    let x_val: i64 = rep.obligations[1]
        .counterexample
        .as_ref()
        .and_then(|m| m.get("x"))
        .expect("x witness")
        .parse()
        .expect("i64 witness");
    assert!(x_val < 0, "expected negative witness, got {x_val}");
    assert_eq!(rep.obligations[2].status, ObligationStatus::Proved);

    let bad = ";@@QUERY f|postcondition|1:1|x=x\n(declare-const x Int)\n(assert (no_such_fn x))\n(check-sat)\n";
    assert!(matches!(
        prove_smt_bundle("pool_test", bad, &cfg),
        Err(SmtError::SolverProtocol(_))
    ));
    let after = prove_smt_bundle(
        "pool_test",
        ";@@QUERY f|postcondition|1:1|x=x\n(declare-const x Int)\n(assert (not (= (+ x 0) x)))\n(check-sat)\n",
        &cfg,
    )
    .expect("worker recovers cleanly");
    assert_eq!(after.obligations[0].status, ObligationStatus::Proved);
}

#[cfg(unix)]
#[test]
fn hard_timeout_watchdog_kills_hung_solver_and_returns_unknown() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};
    use terrane::smt::{ObligationStatus, Z3Config, prove_smt_bundle};

    let dir = std::env::temp_dir().join(format!("terrane_z3_hang_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let script_path = dir.join("hang_z3.sh");
    std::fs::write(&script_path, "#!/bin/sh\nsleep 30\n").expect("write hang script");
    let mut perms = std::fs::metadata(&script_path).expect("meta").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script_path, perms).expect("chmod");

    let cfg = Z3Config {
        binary: script_path.to_string_lossy().into_owned(),
        timeout_ms: 50,
        use_cache: false,
    };
    let _ = terrane::smt::parse_smt_bundle("");
    let start = Instant::now();
    let rep = prove_smt_bundle("hang", ";@@QUERY f|postcondition|1:1|\n(check-sat)\n", &cfg)
        .expect("watchdog returns Unknown");
    let elapsed = start.elapsed();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rep.obligations[0].status, ObligationStatus::Unknown);
    assert!(
        elapsed < Duration::from_secs(5),
        "watchdog took too long: {elapsed:?}"
    );
}

fn fs_test_wasm() -> Vec<u8> {
    let src = r"(module test/fs_rt
      (fn w (params (ref p bytes) (ref d bytes)) (eff alloc fs) (ret i64) (body (ret (select (host fs.write_bytes p d) 1 0))))
      (fn e (params (ref p bytes)) (eff alloc fs) (ret i64) (body (ret (select (host fs.exists p) 1 0))))
      (fn r (params (ref p bytes)) (eff alloc fs) (ret bytes) (body (ret (host fs.read_bytes p))))
      (fn l (params (ref p bytes)) (eff alloc fs) (ret bytes) (body (ret (host fs.list p))))
      (fn d (params (ref p bytes)) (eff alloc fs) (ret i64) (body (ret (select (host fs.delete p) 1 0)))))";
    terrane::wasm::emit_wasm(&terrane::wasm::parse_module(src).expect("parse")).expect("emit")
}

fn fs_call_i64(wasm: &[u8], cfg: &terrane::wasm::RunConfig, f: &str, args: &[&[u8]]) -> i64 {
    let wargs: Vec<_> = args
        .iter()
        .map(|b| terrane::wasm::WasmArg::Bytes(b))
        .collect();
    terrane::wasm::run_wasm_args(wasm, f, &wargs, terrane::wasm::OutputKind::Scalar, cfg)
        .expect(f)
        .return_i64
}

fn fs_call_bytes(wasm: &[u8], cfg: &terrane::wasm::RunConfig, f: &str, p: &str) -> Vec<u8> {
    terrane::wasm::run_wasm_args(
        wasm,
        f,
        &[terrane::wasm::WasmArg::Bytes(p.as_bytes())],
        terrane::wasm::OutputKind::Bytes,
        cfg,
    )
    .expect(f)
    .output_bytes
    .unwrap_or_default()
}

#[test]
fn confined_host_fs_supports_crud_read_only_size_cap_and_rejects_symlinks() {
    use std::collections::BTreeMap;
    use terrane::wasm::RunConfig;

    let wasm = fs_test_wasm();
    let root = std::env::temp_dir().join(format!(
        "terrane_host_fs_e2e_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let outside = root.with_extension("outside");
    std::fs::create_dir_all(&root).expect("create root");
    std::fs::write(&outside, b"secret").expect("write outside");

    let cfg = RunConfig {
        fs_host_root: Some(root.clone()),
        fs_max_file_bytes: 16,
        ..RunConfig::default()
    };
    assert_eq!(
        fs_call_i64(&wasm, &cfg, "w", &[b"sub/hello.txt", b"terrane"]),
        1
    );
    assert_eq!(fs_call_i64(&wasm, &cfg, "e", &[b"sub/hello.txt"]), 1);
    assert_eq!(fs_call_bytes(&wasm, &cfg, "r", "sub/hello.txt"), b"terrane");
    assert_eq!(fs_call_bytes(&wasm, &cfg, "l", ""), b"sub/hello.txt");
    assert_eq!(fs_call_bytes(&wasm, &cfg, "l", "sub"), b"sub/hello.txt");
    assert_eq!(fs_call_bytes(&wasm, &cfg, "l", "sub/"), b"sub/hello.txt");
    assert_eq!(fs_call_bytes(&wasm, &cfg, "l", "/"), b"");
    assert_eq!(fs_call_bytes(&wasm, &cfg, "l", "sub//"), b"");
    assert_eq!(fs_call_bytes(&wasm, &cfg, "l", "../escape"), b"");
    assert_eq!(fs_call_i64(&wasm, &cfg, "w", &[b"big.txt", &[b'x'; 32]]), 0);

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, root.join("escape_link")).expect("symlink");
        assert_eq!(fs_call_i64(&wasm, &cfg, "e", &[b"escape_link"]), 0);
        assert_eq!(fs_call_bytes(&wasm, &cfg, "r", "escape_link"), b"");
        assert_eq!(fs_call_bytes(&wasm, &cfg, "l", ""), b"sub/hello.txt");
        assert_eq!(fs_call_i64(&wasm, &cfg, "w", &[b"escape_link", b"x"]), 0);
        assert_eq!(fs_call_i64(&wasm, &cfg, "d", &[b"escape_link"]), 0);
    }

    let mut mounts = BTreeMap::new();
    mounts.insert("r0".to_owned(), root.clone());
    let mounted = RunConfig {
        fs_host_mounts: mounts,
        fs_read_only: true,
        ..RunConfig::default()
    };
    assert_eq!(fs_call_i64(&wasm, &mounted, "e", &[b"r0/sub/hello.txt"]), 1);
    assert_eq!(
        fs_call_bytes(&wasm, &mounted, "r", "r0/sub/hello.txt"),
        b"terrane"
    );
    assert_eq!(fs_call_i64(&wasm, &mounted, "e", &[b"r1/sub/hello.txt"]), 0);
    assert_eq!(
        fs_call_bytes(&wasm, &mounted, "l", "r0"),
        b"r0/sub/hello.txt"
    );
    assert_eq!(
        fs_call_bytes(&wasm, &mounted, "l", "r0/"),
        b"r0/sub/hello.txt"
    );
    assert_eq!(
        fs_call_bytes(&wasm, &mounted, "l", "r0/sub/"),
        b"r0/sub/hello.txt"
    );
    assert_eq!(fs_call_i64(&wasm, &mounted, "w", &[b"r0/ro.txt", b"no"]), 0);

    let ro = RunConfig {
        fs_host_root: Some(root.clone()),
        fs_read_only: true,
        ..RunConfig::default()
    };
    assert_eq!(fs_call_i64(&wasm, &ro, "w", &[b"ro.txt", b"no"]), 0);
    assert_eq!(fs_call_i64(&wasm, &ro, "d", &[b"sub/hello.txt"]), 0);
    assert_eq!(fs_call_i64(&wasm, &cfg, "d", &[b"sub/hello.txt"]), 1);
    assert_eq!(fs_call_i64(&wasm, &cfg, "e", &[b"sub/hello.txt"]), 0);

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_file(&outside);
}
