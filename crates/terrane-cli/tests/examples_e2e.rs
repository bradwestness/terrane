//! End-to-end tests verifying all `examples/*.trn` modules parse, type/effect check,
//! prove cleanly with Z3, emit valid Wasm + Cranelift AOT, and run deterministically.

use std::fs;
use std::path::{Path, PathBuf};
use terrane_check::check_module;
use terrane_ir::{GraphStore, parse_module};
use terrane_smt::{Z3Config, prove_module};
use terrane_spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane_wasm::{RunConfig, emit_wasm, precompile_aot, run_wasm};

fn example_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn spec_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs")
        .join(name)
}

#[test]
fn ring_math_example_checks_proves_and_runs() {
    let src = fs::read_to_string(example_path("ring_math.trn")).expect("read example");
    let m = parse_module(&src).expect("parse");
    assert!(check_module(&m).ok);

    let snap = GraphStore::from_module(&m).snapshot();
    assert_eq!(snap.nodes.len(), 3);

    let proof = prove_module(&m, &Z3Config::default()).expect("z3");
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
    assert!(check_module(&m).ok);

    let proof = prove_module(&m, &Z3Config::default()).expect("z3");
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
    assert!(check_module(&m).ok);

    let proof = prove_module(&m, &Z3Config::default()).expect("z3");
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
    assert!(check_module(&m).ok);

    let proof = prove_module(&m, &Z3Config::default()).expect("z3 hello");
    assert!(proof.all_proved);

    let wasm = emit_wasm(&m).expect("emit hello");
    let res = run_wasm(&wasm, "greet", &[2], &RunConfig::default()).expect("run hello");
    assert_eq!(res.return_value.as_deref(), Some("2"));
    assert_eq!(res.stdout, "Hello, Terrane!\nHello, Terrane!\n");
    assert_eq!(res.arena_bytes_used, 16);
}

#[test]
fn trnspec_files_verify_matching_examples() {
    for (spec_file, example_file) in [
        ("ring_math.trnspec", "ring_math.trn"),
        ("ring_math.trnspec.md", "ring_math.trn"),
        ("arena_sum.trnspec", "arena_sum.trn"),
        ("arena_sum.trnspec.md", "arena_sum.trn"),
        ("hello_world.trnspec.md", "hello_world.trn"),
        ("geometry.trnspec.md", "geometry.trn"),
        ("std_demo.trnspec.md", "std_demo.trn"),
        ("telemetry_sim.trnspec.md", "telemetry_sim.trn"),
        ("order_fsm.trnspec.md", "order_fsm.trn"),
        ("retry_broker.trnspec.md", "retry_broker.trn"),
    ] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates")
            .parent()
            .expect("repo");
        let cfg = VerifyConfig {
            plate_search_roots: vec![(root.join("specs"), root.to_path_buf())],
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
