//! End-to-end tests verifying all `examples/*.trn` modules parse, type/effect check,
//! prove cleanly with Z3, emit valid Wasm + Cranelift AOT, and run deterministically.

use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::GraphStore;
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    RunConfig, check_module_self_hosted, emit_wasm, generate_vcs_for_module, parse_module,
    precompile_aot, run_wasm,
};

fn prove_mod(m: &terrane::ir::Module) -> terrane::smt::ProofReport {
    let vcs = generate_vcs_for_module(m).expect("vcgen");
    prove_smt_bundle(&m.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3")
}

fn example_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plates/examples/.trn")
        .join(name)
}

fn spec_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plates/examples")
        .join(name)
}

#[test]
fn ring_math_example_checks_proves_and_runs() {
    let src = fs::read_to_string(example_path("ring_math.trn")).expect("read example");
    let m = parse_module(&src).expect("parse");
    assert!(check_module_self_hosted(&m).expect("check").ok);

    let snap = GraphStore::from_module(&m).snapshot();
    assert_eq!(snap.nodes.len(), 3);

    let proof = prove_mod(&m);
    assert!(proof.all_proved);
    assert_eq!(proof.proved, 6);

    let wasm = emit_wasm(&m).expect("emit");
    let res = run_wasm(&wasm, "clamp_add", &[7, 8, 10], &RunConfig::default()).expect("run");
    assert_eq!(res.return_value.as_deref(), Some("10"));

    let abs_res = run_wasm(&wasm, "abs_i64", &[-42], &RunConfig::default()).expect("run");
    assert_eq!(abs_res.return_value.as_deref(), Some("42"));

    let div_res = run_wasm(&wasm, "safe_div", &[17, 5], &RunConfig::default()).expect("run");
    assert_eq!(div_res.return_value.as_deref(), Some("3"));
}

#[test]
fn arena_sum_example_proves_bounds_and_runs_aot() {
    let src = fs::read_to_string(example_path("arena_sum.trn")).expect("read example");
    let m = parse_module(&src).expect("parse");
    assert!(check_module_self_hosted(&m).expect("check").ok);

    let proof = prove_mod(&m);
    assert!(proof.all_proved);
    assert_eq!(proof.proved, 8);

    let wasm = emit_wasm(&m).expect("emit");
    let aot = precompile_aot(&wasm).expect("aot");
    assert!(aot.len() > 16);

    let res = run_wasm(&wasm, "fill_and_sum", &[10], &RunConfig::default()).expect("run");
    assert_eq!(res.return_value.as_deref(), Some("55"));
    assert_eq!(res.arena_bytes_used, 80);
}

#[test]
fn effect_logger_example_is_bit_deterministic_for_same_seed() {
    let src = fs::read_to_string(example_path("effect_logger.trn")).expect("read example");
    let m = parse_module(&src).expect("parse");
    assert!(check_module_self_hosted(&m).expect("check").ok);

    let proof = prove_mod(&m);
    assert!(proof.all_proved);

    let wasm = emit_wasm(&m).expect("emit");
    let cfg = RunConfig {
        seed: 42,
        ..RunConfig::default()
    };
    let r1 = run_wasm(&wasm, "emit_sample", &[3], &cfg).expect("run 1");
    let r2 = run_wasm(&wasm, "emit_sample", &[3], &cfg).expect("run 2");
    assert_eq!(r1, r2);
    assert_eq!(r1.return_value.as_deref(), Some("3"));
    assert_eq!(r1.clock_reads, 3);
    assert_eq!(r1.rng_draws, 3);
    assert_eq!(r1.io_log.len(), 6);
}

#[test]
fn hello_world_example_emits_utf8_stdout_and_verifies_spec() {
    let src = fs::read_to_string(example_path("hello_world.trn")).expect("read hello");
    let m = parse_module(&src).expect("parse hello");
    assert!(check_module_self_hosted(&m).expect("check").ok);

    let proof = prove_mod(&m);
    assert!(proof.all_proved);

    let wasm = emit_wasm(&m).expect("emit hello");
    let res = run_wasm(&wasm, "greet", &[2], &RunConfig::default()).expect("run hello");
    assert_eq!(res.return_value.as_deref(), Some("2"));
    assert_eq!(res.stdout, "Hello, Terrane!\nHello, Terrane!\n");
    assert_eq!(res.arena_bytes_used, 16);
}

#[test]
fn async_hedged_fetch_verifies_clock_cancellation_and_determinism() {
    let src = fs::read_to_string(example_path("async_hedged_fetch.trn")).expect("read async");
    let m = parse_module(&src).expect("parse async");
    assert!(check_module_self_hosted(&m).expect("check").ok);

    let proof = prove_mod(&m);
    assert!(proof.all_proved, "async Z3 proof failed: {proof:#?}");
    assert!(proof.proved >= 10);

    let wasm = emit_wasm(&m).expect("emit async");
    let cfg = RunConfig {
        seed: 500,
        start_clock: 1_000,
        clock_step: 0,
        fuel_limit: 1_000_000,
        ..RunConfig::default()
    };

    // fetch_with_timeout: fast worker wins and cancels timeout branch (only payload in io_log)
    let ok_fetch = run_wasm(&wasm, "fetch_with_timeout", &[20, 100, 42], &cfg).expect("ok fetch");
    assert_eq!(ok_fetch.return_value.as_deref(), Some("42"));
    assert_eq!(ok_fetch.io_log, vec![42]);
    assert_eq!(ok_fetch.async_cancellations, 1);
    assert_eq!(ok_fetch.arena_bytes_used, 0);

    // fetch_with_timeout: timeout wins and cancels slow worker branch (only -1 in io_log)
    let timed_out = run_wasm(&wasm, "fetch_with_timeout", &[150, 50, 42], &cfg).expect("timeout");
    assert_eq!(timed_out.return_value.as_deref(), Some("-1"));
    assert_eq!(timed_out.io_log, vec![-1]);
    assert_eq!(timed_out.async_cancellations, 1);

    // parallel_fanout: virtual clock advances by max(30, 80) == 80, logs completion order
    let fanout = run_wasm(&wasm, "parallel_fanout", &[30, 80, 10, 32], &cfg).expect("fanout");
    assert_eq!(fanout.return_value.as_deref(), Some("42"));
    assert_eq!(fanout.io_log, vec![10, 32, 80]);
    assert_eq!(fanout.async_cancellations, 0);

    // hedged_request: nested race cancels 2 losing branches and is bit-exact deterministic
    let h1 = run_wasm(&wasm, "hedged_request", &[20, 40, 15, 250], &cfg).expect("h1");
    let h2 = run_wasm(&wasm, "hedged_request", &[20, 40, 15, 250], &cfg).expect("h2");
    assert_eq!(h1, h2);
    assert_eq!(h1.async_cancellations, 2);
    assert!(matches!(h1.return_value.as_deref(), Some("101" | "202")));
}

#[test]
fn trn_md_specs_verify_matching_examples() {
    for (spec_file, example_file) in [
        ("ring_math.trn.v.md", "ring_math.trn"),
        ("arena_sum.trn.v.md", "arena_sum.trn"),
        ("hello_world.trn.v.md", "hello_world.trn"),
        ("geometry.trn.v.md", "geometry.trn"),
        ("std_demo.trn.v.md", "std_demo.trn"),
        ("telemetry_sim.trn.v.md", "telemetry_sim.trn"),
        ("order_fsm.trn.v.md", "order_fsm.trn"),
        ("retry_broker.trn.v.md", "retry_broker.trn"),
        ("async_hedged_fetch.trn.v.md", "async_hedged_fetch.trn"),
    ] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates")
            .parent()
            .expect("repo");
        let cfg = VerifyConfig {
            plate_search_roots: vec![root.join("plates")],
            ..VerifyConfig::default()
        };
        let spec_src = fs::read_to_string(spec_path(spec_file)).expect("read spec");
        let mod_src = fs::read_to_string(example_path(example_file)).expect("read example");
        let spec = parse_spec(&spec_src).expect("parse spec");
        let module = parse_module(&mod_src).expect("parse module");
        let report = verify_module_against_spec(&spec, &module, &cfg);
        assert!(
            report.passed,
            "{spec_file} failed against {example_file}: {:?}",
            report.failures
        );
    }
}
