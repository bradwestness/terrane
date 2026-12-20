//! Integration tests for capability-confined `(host smt.solve ...)` (`Effect::Smt`),
//! `(host wasm.exec ...)` (`Effect::Wasm`), monotonic capability attenuation, nesting depth
//! guards, and self-hosted `cli.wasm::run_bootstrap`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use terrane::smt::{ObligationStatus, Z3Config};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PASSES, CompileVerifyOutcome,
    CompileVerifyRequest, OutputKind, RunConfig, RuntimeError, SmtMode, WasmArg,
    check_source_self_hosted, emit_wasm, parse_module, run_compile_verify_self_hosted, run_wasm,
    run_wasm_args, run_wasm_with_bytes,
};

fn build_smt_req_tlv(targets: &[&str], bundle: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(1u8); // protocol v1
    out.extend_from_slice(&u32::try_from(targets.len()).unwrap().to_le_bytes());
    for t in targets {
        out.extend_from_slice(&u32::try_from(t.len()).unwrap().to_le_bytes());
        out.extend_from_slice(t.as_bytes());
    }
    out.extend_from_slice(&u32::try_from(bundle.len()).unwrap().to_le_bytes());
    out.extend_from_slice(bundle.as_bytes());
    out
}

fn build_wasm_exec_req_tlv(
    fn_name: &str,
    out_kind: u8,
    flags: u8,
    fuel_limit: i64,
    requested_mask: i64,
    args: &[ExecArg<'_>],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(1u8); // protocol v1
    out.extend_from_slice(&u32::try_from(fn_name.len()).unwrap().to_le_bytes());
    out.extend_from_slice(fn_name.as_bytes());
    out.push(out_kind);
    out.push(flags);
    out.extend_from_slice(&fuel_limit.to_le_bytes());
    out.extend_from_slice(&requested_mask.to_le_bytes());
    out.extend_from_slice(&u32::try_from(args.len()).unwrap().to_le_bytes());
    for arg in args {
        match arg {
            ExecArg::I64(v) => {
                out.push(0);
                out.extend_from_slice(&v.to_le_bytes());
            }
            ExecArg::Bytes(b) => {
                out.push(1);
                out.extend_from_slice(&u32::try_from(b.len()).unwrap().to_le_bytes());
                out.extend_from_slice(b);
            }
        }
    }
    out
}

enum ExecArg<'a> {
    I64(i64),
    Bytes(&'a [u8]),
}

fn read_u32_le(buf: &[u8], off: usize) -> usize {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]) as usize
}

fn read_i64_le(buf: &[u8], off: usize) -> i64 {
    i64::from_le_bytes([
        buf[off],
        buf[off + 1],
        buf[off + 2],
        buf[off + 3],
        buf[off + 4],
        buf[off + 5],
        buf[off + 6],
        buf[off + 7],
    ])
}

#[test]
fn host_smt_solve_proves_filters_and_reports_counterexamples() {
    let src = "
(module test/smt_host_demo
  (fn run_solve
    (params (ref req bytes))
    (eff alloc smt)
    (ret bytes)
    (body
      (ret (host smt.solve req)))))
";
    let chk = check_source_self_hosted(src).expect("check");
    assert!(chk.ok, "unexpected checker errors: {:?}", chk.diagnostics);
    assert!(chk.effects.contains(&"smt".to_owned()));

    let m = parse_module(src).expect("parse");
    let wasm = emit_wasm(&m).expect("emit");

    let bundle = "\
;@@QUERY good_fn|postcondition|1:1|x=x_0
(set-logic ALL)
(declare-const x_0 Int)
(assert (>= x_0 0))
(assert (not (>= (+ x_0 1) 1)))
(check-sat)
;@@QUERY bad_fn|postcondition|5:1|x=x_0
(set-logic ALL)
(declare-const x_0 Int)
(assert (not (>= x_0 10)))
(check-sat)
";

    // 1. Solve entire bundle: 1 proved, 1 counterexample with witness for `x`
    let req_all = build_smt_req_tlv(&[], bundle);
    let cfg = RunConfig {
        allowed_effects_mask: Some(1 | 512), // alloc | smt
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(&wasm, "run_solve", &req_all, &[], OutputKind::Bytes, &cfg)
        .expect("run smt.solve");
    let raw = run.output_bytes.expect("output bytes");
    assert_eq!(raw[0], 0, "expected status OK");
    assert_eq!(read_u32_le(&raw, 1), 1, "proved");
    assert_eq!(read_u32_le(&raw, 5), 2, "total");
    assert_eq!(read_u32_le(&raw, 9), 1, "failed");
    assert_eq!(read_u32_le(&raw, 13), 2, "obligation count");

    // 2. Modular target filter: prove only `good_fn`
    let req_sub = build_smt_req_tlv(&["good_fn"], bundle);
    let run_sub = run_wasm_with_bytes(&wasm, "run_solve", &req_sub, &[], OutputKind::Bytes, &cfg)
        .expect("run smt.solve subset");
    let sub = run_sub.output_bytes.expect("subset output");
    assert_eq!(sub[0], 0);
    assert_eq!(read_u32_le(&sub, 1), 1, "proved");
    assert_eq!(read_u32_le(&sub, 5), 1, "total");
    assert_eq!(read_u32_le(&sub, 9), 0, "failed");

    // 3. DST offline mode fails deterministically without spawning Z3
    let offline_cfg = RunConfig {
        smt_offline: true,
        allowed_effects_mask: Some(1 | 512),
        ..RunConfig::default()
    };
    let off = run_wasm_with_bytes(
        &wasm,
        "run_solve",
        &req_all,
        &[],
        OutputKind::Bytes,
        &offline_cfg,
    )
    .expect("offline smt.solve");
    let off_raw = off.output_bytes.expect("offline bytes");
    assert_eq!(off_raw[0], 1, "expected offline error status");
    let elen = read_u32_le(&off_raw, 1);
    let emsg = std::str::from_utf8(&off_raw[5..5 + elen]).expect("utf8");
    assert!(emsg.contains("offline"), "unexpected message: {emsg}");
}

fn compile_wasm_exec_parent() -> Vec<u8> {
    let parent_src = "
(module test/wasm_exec_parent
  (fn exec_child
    (params (ref child bytes) (ref req bytes))
    (eff alloc wasm)
    (ret bytes)
    (body
      (ret (host wasm.exec child req)))))
";
    let parent_chk = check_source_self_hosted(parent_src).expect("check parent");
    assert!(parent_chk.ok, "{:?}", parent_chk.diagnostics);
    assert!(parent_chk.effects.contains(&"wasm".to_owned()));
    emit_wasm(&parse_module(parent_src).expect("parse")).expect("emit")
}

#[test]
fn host_wasm_exec_runs_arithmetic_and_lexer_children() {
    let parent_wasm = compile_wasm_exec_parent();
    let add_child_src = "
(module test/add_child
  (fn add_two
    (params (val a i64) (val b i64))
    (eff)
    (ret i64)
    (body (ret (add a b)))))
";
    let add_child_wasm = emit_wasm(&parse_module(add_child_src).expect("parse")).expect("emit");
    let req_add = build_wasm_exec_req_tlv(
        "add_two",
        0, // OUT_SCALAR
        0,
        0,
        0, // pure child
        &[ExecArg::I64(19), ExecArg::I64(23)],
    );
    let cfg = RunConfig {
        allowed_effects_mask: Some(1 | 1024), // alloc | wasm (NO io!)
        ..RunConfig::default()
    };
    let run = run_wasm_args(
        &parent_wasm,
        "exec_child",
        &[WasmArg::Bytes(&add_child_wasm), WasmArg::Bytes(&req_add)],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("run parent");
    let resp = run.output_bytes.expect("resp");
    assert_eq!(resp[0], 0, "expected child success");
    assert!(read_i64_le(&resp, 1) > 0, "fuel consumed must be > 0");
    assert_eq!(read_i64_le(&resp, 13), 42, "19 + 23 == 42");

    // Execute `sexpr_lexer.wasm::tokenize` returning OUT_I64_BUF
    let req_lex = build_wasm_exec_req_tlv(
        "tokenize",
        2, // OUT_I64_BUF
        0,
        0,
        1, // alloc only
        &[ExecArg::Bytes(b"(module hi)")],
    );
    let run_lex = run_wasm_args(
        &parent_wasm,
        "exec_child",
        &[
            WasmArg::Bytes(BOOTSTRAP_LEXER_WASM),
            WasmArg::Bytes(&req_lex),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("run lexer child");
    let lex_resp = run_lex.output_bytes.expect("lex resp");
    assert_eq!(lex_resp[0], 0);
    let out_len = read_u32_le(&lex_resp, 21);
    assert!(out_len >= 8);
    assert_eq!(read_i64_le(&lex_resp, 25), 4, "4 tokens in `(module hi)`");
}

#[test]
fn host_wasm_exec_enforces_monotonic_attenuation_and_depth_cap() {
    let parent_wasm = compile_wasm_exec_parent();
    let cfg = RunConfig {
        allowed_effects_mask: Some(1 | 1024), // alloc | wasm (NO io!)
        ..RunConfig::default()
    };

    // 1. Monotonic capability attenuation: parent without `io` CANNOT grant `io` to child
    let io_child_src = "
(module test/io_child
  (fn loud
    (params)
    (eff io)
    (ret i64)
    (body
      (do (host io.write_i64 7))
      (ret 7))))
";
    let io_child_wasm = emit_wasm(&parse_module(io_child_src).expect("parse")).expect("emit");
    let req_escalate = build_wasm_exec_req_tlv("loud", 0, 0, 0, 2047, &[]);
    let esc_run = run_wasm_args(
        &parent_wasm,
        "exec_child",
        &[
            WasmArg::Bytes(&io_child_wasm),
            WasmArg::Bytes(&req_escalate),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("run escalation attempt");
    let esc_resp = esc_run.output_bytes.expect("esc resp");
    assert_eq!(esc_resp[0], 1, "escalation must be denied");
    let elen = read_u32_le(&esc_resp, 1);
    let emsg = std::str::from_utf8(&esc_resp[5..5 + elen]).expect("utf8");
    assert!(
        emsg.contains("sandbox denied capability 'io'"),
        "expected io denial, got: {emsg}"
    );

    // 2. Default requested_mask (-1) strips meta capabilities (`smt`, `wasm`) from child
    let req_default_meta = build_wasm_exec_req_tlv(
        "exec_child",
        1,
        0,
        0,
        -1,
        &[
            ExecArg::Bytes(&io_child_wasm),
            ExecArg::Bytes(&req_escalate),
        ],
    );
    let meta_run = run_wasm_args(
        &parent_wasm,
        "exec_child",
        &[
            WasmArg::Bytes(&parent_wasm),
            WasmArg::Bytes(&req_default_meta),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("run default meta strip");
    let meta_resp = meta_run.output_bytes.expect("meta resp");
    assert_eq!(meta_resp[0], 1, "default mask must strip wasm capability");
    let mlen = read_u32_le(&meta_resp, 1);
    let mmsg = std::str::from_utf8(&meta_resp[5..5 + mlen]).expect("utf8");
    assert!(
        mmsg.contains("sandbox denied capability 'wasm'"),
        "expected wasm denial, got: {mmsg}"
    );

    // 3. Nesting depth cap stops recursive `wasm.exec` at MAX_NESTING_DEPTH = 4
    let deep_cfg = RunConfig {
        allowed_effects_mask: Some(1 | 1024),
        wasm_exec_depth: 4,
        ..RunConfig::default()
    };
    let deep_run = run_wasm_args(
        &parent_wasm,
        "exec_child",
        &[
            WasmArg::Bytes(&io_child_wasm),
            WasmArg::Bytes(&req_escalate),
        ],
        OutputKind::Bytes,
        &deep_cfg,
    )
    .expect("run at max depth");
    let deep_resp = deep_run.output_bytes.expect("deep resp");
    assert_eq!(deep_resp[0], 1);
    let dlen = read_u32_le(&deep_resp, 1);
    let dmsg = std::str::from_utf8(&deep_resp[5..5 + dlen]).expect("utf8");
    assert!(
        dmsg.contains("nesting depth limit exceeded"),
        "expected depth limit error, got: {dmsg}"
    );
}

#[test]
fn smt_and_wasm_capabilities_are_confined_statically_and_at_runtime() {
    // 1. Static checker rejects undeclared `smt` / `wasm` effects
    let missing_smt = "(module bad/smt (fn f (params (ref b bytes)) (eff alloc) (ret bytes) (body (ret (host smt.solve b)))))";
    assert!(!check_source_self_hosted(missing_smt).expect("check").ok);

    let missing_wasm = "(module bad/wasm (fn f (params (ref w bytes) (ref r bytes)) (eff alloc) (ret bytes) (body (ret (host wasm.exec w r)))))";
    assert!(!check_source_self_hosted(missing_wasm).expect("check").ok);

    // 2. Spec with `Only: alloc, io, fs` rejects both `smt` and `wasm`
    let spec = parse_spec(
        "# bad/confined\n\n## Permissions\n- Only: `alloc, io, fs`\n\n## Behavior\n\n### `f(b: bytes) -> bytes`\n",
    )
    .expect("parse spec");
    let smt_mod = parse_module(
        "(module bad/confined (fn f (params (ref b bytes)) (eff alloc smt) (ret bytes) (body (ret (host smt.solve b)))))",
    )
    .expect("parse smt mod");
    let rep = verify_module_against_spec(&spec, &smt_mod, &VerifyConfig::default());
    assert!(!rep.passed);
    assert!(
        rep.failures
            .iter()
            .any(|f| f.stage == "capabilities" && f.message.contains("'smt'")),
        "expected capability failure for smt, got: {:?}",
        rep.failures
    );

    // 3. Wasmtime instantiation rejects `smt.solve` and `wasm.exec` under standard mask (0..=511)
    let smt_wasm = emit_wasm(&smt_mod).expect("emit smt");
    let std_cfg = RunConfig {
        allowed_effects_mask: Some(511),
        ..RunConfig::default()
    };
    let smt_err = run_wasm_with_bytes(&smt_wasm, "f", b"", &[], OutputKind::Bytes, &std_cfg)
        .expect_err("runtime must deny smt");
    assert!(
        matches!(
            smt_err,
            RuntimeError::CapabilityDenied { ref capability, .. } if capability == "smt"
        ),
        "expected CapabilityDenied(smt), got: {smt_err:?}"
    );

    let wasm_mod = parse_module(
        "(module bad/w (fn f (params (ref w bytes) (ref r bytes)) (eff alloc wasm) (ret bytes) (body (ret (host wasm.exec w r)))))",
    )
    .expect("parse wasm mod");
    let wasm_bin = emit_wasm(&wasm_mod).expect("emit wasm");
    let wasm_err = run_wasm_args(
        &wasm_bin,
        "f",
        &[WasmArg::Bytes(b""), WasmArg::Bytes(b"")],
        OutputKind::Bytes,
        &std_cfg,
    )
    .expect_err("runtime must deny wasm");
    assert!(
        matches!(
            wasm_err,
            RuntimeError::CapabilityDenied { ref capability, .. } if capability == "wasm"
        ),
        "expected CapabilityDenied(wasm), got: {wasm_err:?}"
    );
}

#[test]
fn self_hosted_cli_wasm_run_bootstrap_check_passes_bit_exact() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let plates_dir = repo_root.join("plates");
    let compiler_dir = plates_dir.join("compiler/.trn");

    let mut fs_host_mounts = BTreeMap::new();
    fs_host_mounts.insert("compiler".to_owned(), compiler_dir);
    fs_host_mounts.insert("r0".to_owned(), plates_dir);

    let mut fs_files = BTreeMap::new();
    for (name, bytes) in BOOTSTRAP_PASSES {
        fs_files.insert(format!("seed/{name}.wasm"), bytes.to_vec());
    }
    fs_files.insert("seed/cli.wasm".to_owned(), BOOTSTRAP_CLI_WASM.to_vec());

    let cfg = RunConfig {
        fuel_limit: 50_000_000_000,
        fs_files,
        fs_host_mounts,
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(1 | 2 | 32 | 64 | 512 | 1024),
        smt_offline: true,
        ..RunConfig::default()
    };

    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "run_bootstrap",
        &[
            WasmArg::Scalar(1),
            WasmArg::Scalar(1),
            WasmArg::Scalar(1),
            WasmArg::Bytes(b"plates/compiler/.trn/bootstrap"),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("run cli.wasm::run_bootstrap");
    let raw = run.output_bytes.expect("output bytes");
    let (&status, msg_bytes) = raw.split_first().expect("non-empty response");
    let msg = std::str::from_utf8(msg_bytes).expect("utf8");
    assert_eq!(status, 0, "self-hosted bootstrap check failed: {msg}");
    assert!(
        msg.contains("bootstrap check ok: all 12 passes match embedded seeds bit-for-bit"),
        "unexpected summary: {msg}"
    );
    assert!(
        run.arena_bytes_used < 16 * 1024 * 1024,
        "arena_scope must keep self-hosted bootstrap final arena well under 16 MB, got {} B",
        run.arena_bytes_used
    );
}

#[test]
fn self_hosted_cli_wasm_run_compile_verify_covers_check_prove_and_emit() {
    let mod_src = "
(module test/verify_driver
  (fn helper
    (params (val x i64))
    (eff)
    (ens (ge result 0))
    (ret i64)
    (body (ret (select (ge x 0) x (neg x)))))
  (fn bad_fn
    (params (val x i64))
    (eff)
    (ens (ge result 0))
    (ret i64)
    (body (ret x))))
";
    let z3 = Z3Config::default();

    // 1. Modular proof filtering: prove only `helper` -> all proved!
    let mut only_helper = BTreeSet::new();
    only_helper.insert("helper".to_owned());
    let ok_prove = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: "test/verify_driver",
        mod_src,
        do_overlay: false,
        do_prove: true,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        consts_tlv: None,
        filter_exports: Some(&only_helper),
        smt_mode: SmtMode::Int,
        proof_targets: Some(&only_helper),
        z3: Some(&z3),
    })
    .expect("run_compile_verify modular prove+emit");
    assert_eq!(ok_prove.outcome, CompileVerifyOutcome::Ok);
    assert!(ok_prove.check.ok);
    let rep = ok_prove.smt_report.expect("smt report").expect("z3 ok");
    assert!(rep.all_proved && rep.proved == 1 && rep.total == 1);
    assert!(ok_prove.wasm_bytes.len() >= 8);

    // Export filter kept `helper` and stripped `bad_fn`.
    let helper_run = run_wasm(
        &ok_prove.wasm_bytes,
        "helper",
        &[-42],
        &RunConfig::default(),
    )
    .expect("run helper");
    assert_eq!(helper_run.return_value.as_deref(), Some("42"));
    assert!(
        run_wasm(&ok_prove.wasm_bytes, "bad_fn", &[1], &RunConfig::default()).is_err(),
        "bad_fn should be stripped by export filter"
    );

    // 2. Full proof without filter catches `bad_fn` with concrete counterexample witness.
    let fail_prove = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: "test/verify_driver",
        mod_src,
        do_overlay: false,
        do_prove: true,
        do_emit: false,
        invs_tlv: None,
        exports_tlv: None,
        consts_tlv: None,
        filter_exports: None,
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: Some(&z3),
    })
    .expect("run_compile_verify full prove");
    let fail_rep = fail_prove.smt_report.expect("smt report").expect("z3 ok");
    assert!(!fail_rep.all_proved);
    assert!(fail_rep.obligations.iter().any(|ob| {
        ob.function == "bad_fn"
            && ob.status == ObligationStatus::Counterexample
            && ob
                .counterexample
                .as_ref()
                .is_some_and(|w| w.contains_key("x"))
    }));

    // 3. Static check failure short-circuits before proving/emitting.
    let bad_src = "(module test/bad (fn f (params (val x i64)) (eff) (ret i64) (body (ret y))))";
    let bad_out = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: "test/bad",
        mod_src: bad_src,
        do_overlay: false,
        do_prove: true,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        consts_tlv: None,
        filter_exports: None,
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: Some(&z3),
    })
    .expect("run_compile_verify check fail");
    assert_eq!(bad_out.outcome, CompileVerifyOutcome::CheckFailed);
    assert!(!bad_out.check.ok);
    assert!(bad_out.smt_report.is_none());
    assert_eq!(bad_out.wasm_bytes, Vec::<u8>::new());
}
