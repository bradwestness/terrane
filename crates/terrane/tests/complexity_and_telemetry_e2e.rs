//! End-to-end tests for Wave 4:
//! - Compiler-enforced structural complexity & proof-cost guards (`E0401`–`E0405`)
//! - Monotonic `_plate.trn.v.md` complexity ceiling composition & anti-cheat enforcement
//! - Multi-file `.trn/<module>/*.trn` per-fragment `max_file_lines` verification
//! - VerifiedMark Core vs Wasm profile linting of complexity limits
//! - Per-function Z3 proof & `smt_vcgen` string-pool telemetry (`ProofReport.telemetry` & `verify --json`)

use std::fmt::Write as _;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{
    VerifyConfig, apply_policy_ceiling, parse_spec, verify_directory, verify_module_against_spec,
};
use terrane::wasm::{
    SelfHostDiagCode, check_complexity_self_hosted, generate_vcs_for_source,
    lint_markdown_spec_self_hosted, parse_module,
};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn fresh_temp_dir(tag: &str) -> std::path::PathBuf {
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("terrane_wave4_{tag}_{}_{}", std::process::id(), n));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn complexity_guards_reject_e0401_through_e0405_and_accept_clean_modules() {
    // E0401: 9 parameters > default 8
    let too_many_params = "(module demo/p
      (fn f
        (params (val a i64) (val b i64) (val c i64) (val d i64)
                (val e i64) (val f i64) (val g i64) (val h i64) (val i i64))
        (eff)
        (ret i64)
        (body (ret a))))";
    let res = check_complexity_self_hosted(too_many_params, [0; 5]).expect("check");
    assert!(!res.ok);
    assert!(
        res.diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::EMaxFnParams && d.code.code_str() == "E0401"),
        "expected E0401, got: {:#?}",
        res.diagnostics
    );
    // Passes when limit is raised to 9
    assert!(
        check_complexity_self_hosted(too_many_params, [9, 0, 0, 0, 0])
            .expect("check")
            .ok
    );

    // E0402: 31 decision branches > default 30
    let mut br_src = String::from(
        "(module demo/b\n  (fn f\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body\n",
    );
    for k in 0..31 {
        let _ = writeln!(br_src, "      (if (eq x {k}) (then (ret {k})))");
    }
    br_src.push_str("      (ret 0))))\n");
    let res = check_complexity_self_hosted(&br_src, [0; 5]).expect("check");
    assert!(!res.ok);
    assert!(
        res.diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::EMaxFnBranches && d.code.code_str() == "E0402"),
        "expected E0402, got: {:#?}",
        res.diagnostics
    );

    // E0403: loop nesting depth 4 > default 3
    let deep_loop = "(module demo/l
      (fn f
        (params (val n i64))
        (eff)
        (ret i64)
        (body
          (let_mut a 0)
          (while (lt a n)
            (let_mut b 0)
            (while (lt b n)
              (let_mut c 0)
              (while (lt c n)
                (let_mut d 0)
                (while (lt d n)
                  (set d (add d 1)))
                (set c (add c 1)))
              (set b (add b 1)))
            (set a (add a 1)))
          (ret a))))";
    let res = check_complexity_self_hosted(deep_loop, [0; 5]).expect("check");
    assert!(!res.ok);
    assert!(
        res.diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::EMaxLoopDepth && d.code.code_str() == "E0403"),
        "expected E0403, got: {:#?}",
        res.diagnostics
    );

    // E0404: function spanning > 150 lines
    let mut long_fn = String::from(
        "(module demo/fl\n  (fn big\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body\n",
    );
    for _ in 0..155 {
        long_fn.push_str("      (let t x)\n");
    }
    long_fn.push_str("      (ret x))))\n");
    let res = check_complexity_self_hosted(&long_fn, [0; 5]).expect("check");
    assert!(!res.ok);
    assert!(
        res.diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::EMaxFnLines && d.code.code_str() == "E0404"),
        "expected E0404, got: {:#?}",
        res.diagnostics
    );

    // E0405: file spanning > 600 lines (many tiny 4-line functions)
    let mut long_file = String::from("(module demo/fil\n");
    for i in 0..160 {
        let _ = writeln!(
            long_file,
            "  (fn f{i}\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body (ret x)))"
        );
    }
    long_file.push_str(")\n");
    let res = check_complexity_self_hosted(&long_file, [0; 5]).expect("check");
    assert!(!res.ok);
    assert!(
        res.diagnostics
            .iter()
            .any(|d| d.code == SelfHostDiagCode::EMaxFileLines && d.code.code_str() == "E0405"),
        "expected E0405, got: {:#?}",
        res.diagnostics
    );
}

#[test]
fn multifile_private_parts_pass_file_line_limit_while_single_file_fails() {
    let spec_md = "# split_demo\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `f0(x: int) -> int`\n- Returns `result == x`\n";

    // Build 150 small 5-line functions (~752 lines total -> exceeds default 600)
    let make_funcs = |range: std::ops::Range<usize>| {
        let mut s = String::from("(module split_demo\n");
        for i in range {
            let _ = writeln!(
                s,
                "  (fn f{i}\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body (ret x)))"
            );
        }
        s.push_str(")\n");
        s
    };
    let part_a = make_funcs(0..75);
    let part_b = make_funcs(75..150);
    let combined = make_funcs(0..150);

    // 1. Single 752-line file fails E0405
    let dir_single = fresh_temp_dir("single");
    fs::create_dir_all(dir_single.join(".trn")).unwrap();
    fs::write(dir_single.join("split_demo.trn.v.md"), spec_md).unwrap();
    fs::write(dir_single.join(".trn/split_demo.trn"), &combined).unwrap();
    let rep_single = verify_directory(&dir_single, &dir_single, &VerifyConfig::default())
        .expect("verify single");
    assert!(!rep_single.passed, "752-line single file must fail E0405");
    assert!(
        rep_single.results[0]
            .report
            .failures
            .iter()
            .any(|f| f.stage == "check" && f.message.contains("E0405")),
        "expected E0405 failure, got: {:#?}",
        rep_single.results[0].report.failures
    );

    // 2. Multi-file `.trn/split_demo/{a,b}.trn` (~377 lines each) passes E0405!
    let dir_split = fresh_temp_dir("split");
    fs::create_dir_all(dir_split.join(".trn/split_demo")).unwrap();
    fs::write(dir_split.join("split_demo.trn.v.md"), spec_md).unwrap();
    fs::write(dir_split.join(".trn/split_demo/a.trn"), &part_a).unwrap();
    fs::write(dir_split.join(".trn/split_demo/b.trn"), &part_b).unwrap();
    let rep_split =
        verify_directory(&dir_split, &dir_split, &VerifyConfig::default()).expect("verify split");
    assert!(
        rep_split.passed,
        "split 377-line fragments must pass default 600-line ceiling: {:#?}",
        rep_split.results[0].report.failures
    );

    let _ = fs::remove_dir_all(&dir_single);
    let _ = fs::remove_dir_all(&dir_split);
}

#[test]
fn monotonic_complexity_policy_blocks_child_widening_and_enforces_tightening() {
    let default_plate =
        parse_spec("# app\n\n## Permissions\n- Only: `pure`\n").expect("parse plate");
    let cheating_child = parse_spec(
        "# app/cheat\n\n## Limits\n- Max file lines: <= 2000\n\n## Behavior\n\n### `id(x: int) -> int`\n",
    )
    .expect("parse child");

    let (eff, viols) = apply_policy_ceiling(&default_plate, "app/_plate.trn.v.md", &cheating_child);
    assert!(
        viols
            .iter()
            .any(|v| v.stage == "policy" && v.message.contains("max_file_lines")),
        "child spec widening past omitted parent default (600) must produce policy violation: {viols:#?}"
    );
    assert_eq!(eff.budget.max_file_lines, Some(600));

    let ratcheted_plate = parse_spec(
        "# legacy\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Max fn params: <= 12\n",
    )
    .expect("parse ratcheted");
    let widen_past_ratchet = parse_spec(
        "# legacy/too_wide\n\n## Limits\n- Max fn params: <= 16\n\n## Behavior\n\n### `id(x: int) -> int`\n",
    )
    .expect("parse wide");
    let (_, viols2) = apply_policy_ceiling(
        &ratcheted_plate,
        "legacy/_plate.trn.v.md",
        &widen_past_ratchet,
    );
    assert!(
        viols2
            .iter()
            .any(|v| v.stage == "policy" && v.message.contains("max_fn_params")),
        "child widening past explicit parent ratchet (12) must fail: {viols2:#?}"
    );

    // Tightening below default succeeds and is enforced during verify_module_against_spec
    let tight_child = parse_spec(
        "# app/tight\n\n## Limits\n- Max fn params: <= 2\n\n## Behavior\n\n### `sum3(a: int, b: int, c: int) -> int`\n- Returns `result == a + b + c`\n",
    )
    .expect("parse tight");
    let (eff_tight, viols3) =
        apply_policy_ceiling(&default_plate, "app/_plate.trn.v.md", &tight_child);
    assert!(viols3.is_empty(), "tightening must be allowed: {viols3:#?}");
    assert_eq!(eff_tight.budget.max_fn_params, Some(2));
    let m = parse_module(
        "(module app/tight
           (fn sum3
             (params (val a i64) (val b i64) (val c i64))
             (eff)
             (ret i64)
             (body (ret (add (add a b) c)))))",
    )
    .expect("parse module");
    let rep = verify_module_against_spec(&eff_tight, &m, &VerifyConfig::default());
    assert!(!rep.passed);
    assert!(
        rep.failures
            .iter()
            .any(|f| f.stage == "check" && f.message.contains("E0401")),
        "tightened max_fn_params <= 2 must reject 3-param function: {:#?}",
        rep.failures
    );

    // VerifiedMark Core linter rejects Wasm-profile complexity limits; Wasm profile accepts them
    let spec_txt =
        "# demo\n## Limits\n- Max file lines: <= 600\n## Behavior\n### `f(x: int) -> int`\n";
    assert!(
        lint_markdown_spec_self_hosted(spec_txt, true)
            .expect("wasm")
            .is_err(),
        "VerifiedMark Core mode must reject Wasm-profile complexity directives"
    );
    assert!(
        lint_markdown_spec_self_hosted(spec_txt, false)
            .expect("wasm")
            .is_ok(),
        "VerifiedMark Wasm profile must accept complexity directives"
    );
}

#[test]
fn proof_telemetry_reports_pool_usage_and_per_function_breakdown() {
    let src = "(module tel_demo
      (fn inc
        (params (val x i64))
        (eff)
        (ens (eq result (add x 1)))
        (ret i64)
        (body (ret (add x 1))))
      (fn safe_div
        (params (val a i64) (val b i64))
        (eff)
        (req (gt b 0))
        (ens (ge result (div a b)))
        (ret i64)
        (body (ret (div a b)))))";

    let vc = generate_vcs_for_source(src).expect("generate vcs");
    assert!(
        vc.smt_bundle.contains(";@@STATS pool_used="),
        "smt_vcgen must emit ;@@STATS footer: {}",
        vc.smt_bundle
    );
    let report = prove_smt_bundle("tel_demo", &vc.smt_bundle, &Z3Config::default()).expect("prove");
    assert!(report.all_proved);
    let tel = report
        .telemetry
        .as_ref()
        .expect("ProofReport must carry ProofTelemetry");
    assert!(tel.pool_used > 0, "expected non-zero pool_used: {tel:#?}");
    assert!(
        tel.pool_cap >= 262_144,
        "expected pool_cap >= 256 KB: {tel:#?}"
    );
    assert!(tel.pool_pct <= 100);
    assert_eq!(tel.per_fn.len(), 2);
    let names: Vec<&str> = tel.per_fn.iter().map(|f| f.function.as_str()).collect();
    assert!(names.contains(&"inc") && names.contains(&"safe_div"));
    assert_eq!(
        tel.per_fn.iter().map(|f| f.obligations).sum::<usize>(),
        report.total
    );

    // Also verify `terrane verify --json` exposes `extensions.proof_telemetry`
    let bin = env!("CARGO_BIN_EXE_terrane");
    let out = Command::new(bin)
        .args([
            "verify",
            "plates/examples/arena_sum.trn.v.md",
            "plates/examples/.trn/arena_sum.trn",
            "--json",
        ])
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .expect("run terrane verify --json");
    assert!(
        out.status.success(),
        "terrane verify --json failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid verifiedmark JSON");
    let pt = &v["extensions"]["proof_telemetry"];
    assert!(pt.is_object(), "expected extensions.proof_telemetry in {v}");
    assert!(pt["pool_used"].as_u64().unwrap_or(0) > 0);
    assert!(pt["pool_cap"].as_u64().unwrap_or(0) >= 262_144);
    assert_ne!(pt["per_fn"].as_array().unwrap().len(), 0);
}
