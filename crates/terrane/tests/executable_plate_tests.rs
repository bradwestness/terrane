//! Integration tests for Executable Plates & Convention Entrypoints
//! (`main.trn.v.md` / `## Entrypoint`, capability-confined runtime sandboxing, and budgets).

use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    build_executable_plate, inspect_plate, parse_plate_manifest, resolve_plate_target,
    run_executable_plate,
};
use terrane::wasm::{RunConfig, RuntimeError, TypedVal, emit_wasm, parse_module, run_wasm};

fn repo_plates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("plates")
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane_exec_plate_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn convention_greeter_plate_builds_and_runs_with_sandbox() {
    let plates_dir = repo_plates_dir();
    let plate = inspect_plate("greeter", &plates_dir).expect("load greeter plate");
    let ep = plate.entrypoint.as_ref().expect("convention entrypoint");
    assert_eq!(ep.module, "greeter/main");
    assert_eq!(ep.function, "main");
    assert_eq!(
        plate.summary().entrypoint.as_deref(),
        Some("greeter/main::main")
    );

    let built = build_executable_plate(
        "greeter",
        &plates_dir,
        std::slice::from_ref(&plates_dir),
        None,
    )
    .expect("build greeter");
    assert!(built.wasm_bytes.len() <= 4096);
    assert_eq!(built.allowed_effects_mask, Some(3)); // alloc (1) | io (2)

    let default_run = run_executable_plate(&built, &[], 42, None).expect("run default");
    assert_eq!(default_run.exit_code, 0);
    assert_eq!(default_run.stdout, "Hello, Terrane!\n");
    assert_eq!(default_run.return_value, TypedVal::I64(0));

    let arg_run =
        run_executable_plate(&built, &["Alice".to_owned()], 42, None).expect("run with arg");
    assert_eq!(arg_run.exit_code, 0);
    assert_eq!(arg_run.stdout, "Hello, Alice!\n");
}

#[test]
fn explicit_entrypoint_and_single_plate_root_repo_work() {
    let root = unique_temp_dir("explicit_ep");
    fs::create_dir_all(root.join(".trn")).expect("mkdir .trn");
    fs::write(
        root.join("_plate.trn.v.md"),
        "# calc\n\n## Permissions\n- Only: pure\n\n## Entrypoint\n- `calc/cli::run`\n\n## Limits\n- Fuel: <= 5,000\n",
    )
    .expect("write manifest");
    fs::write(
        root.join("cli.trn.v.md"),
        "# calc/cli\n\n## Permissions\n- Only: pure\n\n## Behavior\n\n### `run(a: int, b: int) -> int`\n- Returns `result == a + b`\n",
    )
    .expect("write spec");
    fs::write(
        root.join(".trn/cli.trn"),
        "(module calc/cli\n  (fn run\n    (params (val a i64) (val b i64))\n    (eff)\n    (ens (eq result (add a b)))\n    (ret i64)\n    (body (ret (add a b)))))\n",
    )
    .expect("write module");

    let (name, plates_root) =
        resolve_plate_target(Some(&root), Path::new("plates")).expect("resolve root plate");
    assert_eq!(name, "calc");
    assert_eq!(plates_root, root);

    let built =
        build_executable_plate(&name, &plates_root, &[], None).expect("build explicit entrypoint");
    assert_eq!(built.entrypoint.module, "calc/cli");
    assert_eq!(built.entrypoint.function, "run");
    assert_eq!(built.allowed_effects_mask, Some(0)); // Only: pure

    let zero =
        run_executable_plate(&built, &["-5".to_owned(), "5".to_owned()], 1, None).expect("run 0");
    assert_eq!(zero.exit_code, 0);
    assert_eq!(zero.return_value, TypedVal::I64(0));

    let nonzero =
        run_executable_plate(&built, &["3".to_owned(), "4".to_owned()], 1, None).expect("run 7");
    assert_eq!(nonzero.exit_code, 7);
    assert_eq!(nonzero.return_value, TypedVal::I64(7));

    fs::remove_dir_all(&root).ok();
}

#[test]
fn plate_manifest_entrypoint_validation_and_non_executable_errors() {
    let parsed = parse_plate_manifest("# app\n\n## Entrypoint\n- `runner`\n").expect("shorthand");
    let ep = parsed.entrypoint.expect("entrypoint present");
    assert_eq!(ep.module, "runner");
    assert_eq!(ep.function, "main");

    assert!(parse_plate_manifest("# app\n\n## Entrypoint\n").is_err());
    assert!(parse_plate_manifest("# app\n\n## Entrypoint\n- `a`\n- `b`\n").is_err());
    assert!(parse_plate_manifest("# app\n\n## Entrypoint\n- `a::1bad`\n").is_err());

    let plates_dir = repo_plates_dir();
    let err = build_executable_plate(
        "std/core",
        &plates_dir,
        std::slice::from_ref(&plates_dir),
        None,
    )
    .expect_err("std/core is a library plate, not executable");
    assert!(err.contains("is not executable"), "unexpected err: {err}");
}

#[test]
fn runtime_capability_sandbox_blocks_disallowed_wasm_imports() {
    let m = parse_module(
        "(module io_probe
           (fn ping
             (params (val x i64))
             (eff io)
             (ret i64)
             (body
               (do (host io.write_i64 x))
               (ret x))))",
    )
    .expect("parse");
    let wasm = emit_wasm(&m).expect("emit");

    let denied_cfg = RunConfig {
        allowed_effects_mask: Some(1), // only alloc, no io
        ..RunConfig::default()
    };
    let err = run_wasm(&wasm, "ping", &[42], &denied_cfg).expect_err("io must be denied");
    assert!(
        matches!(err, RuntimeError::CapabilityDenied { ref capability, .. } if capability == "io"),
        "expected CapabilityDenied(io), got {err:?}"
    );

    let allowed_cfg = RunConfig {
        allowed_effects_mask: Some(3), // alloc | io
        ..RunConfig::default()
    };
    let ok = run_wasm(&wasm, "ping", &[42], &allowed_cfg).expect("io allowed");
    assert_eq!(ok.io_log, vec![42]);
}

#[test]
fn human_ergonomic_spec_syntax_verifies_with_z3_and_profiles() {
    use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
    use terrane::wasm::SmtMode;

    let spec_md = r"# clamp_demo

Human-friendly behavior spec with named profile, English contracts, and inline table.

## Permissions
- Only: `pure`

## Limits
- Profile: `standard`
- Overflow: `bv`

## Behavior

### `clamp_add(a: int, b: int, max: int) -> int`
Adds `a` and `b`, clamping at `max`.
- Given `a between 0 and max and b between 0 and max and max > 0`
- Returns `result between 0 and max`

| a | b | max | returns |
| - | - | --- | ------- |
| 3 | 4 | 10  | 7       |
| 8 | 7 | 10  | 10      |
";
    let spec = parse_spec(spec_md).expect("parse ergonomic spec");
    assert_eq!(spec.budget.max_wasm_bytes, Some(65_536));
    assert_eq!(spec.budget.max_arena_bytes, Some(1_048_576));
    assert_eq!(spec.budget.max_fuel, Some(1_000_000));
    assert_eq!(spec.budget.smt_mode, Some(SmtMode::Bv64));
    assert_eq!(spec.exports.len(), 1);
    assert_eq!(spec.scenario_count, 2);

    let module_src = "(module clamp_demo
      (fn clamp_add
        (params (val a i64) (val b i64) (val max i64))
        (eff)
        (req (and (le 0 a) (le a max) (le 0 b) (le b max) (gt max 0)))
        (ens (and (le 0 result) (le result max)))
        (ret i64)
        (body
          (if (gt a (sub max b))
            (then (ret max))
            (else (ret (add a b)))))))";
    let module = parse_module(module_src).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(report.passed, "failures: {:?}", report.failures);
    assert_eq!(report.scenarios_passed, 2);
}
