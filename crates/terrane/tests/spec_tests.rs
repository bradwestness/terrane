//! Integration tests for `.trn.v.md` parsing, WIT export, capability enforcement,
//! anti-cheat Z3 contract verification, budgets, and seeded property scenarios.

use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{export_wit_self_hosted, parse_module};

#[test]
fn verifies_valid_module_and_exports_wit() {
    let spec_src = r"
# ring_math

## Permissions
- Only: pure

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 200

## Behavior

### `clamp_add(a: i64, b: i64, max: i64) -> i64`
- Given `a >= 0 and b >= 0 and max > 0 and a <= max and b <= max`
- Returns `result >= 0 and result <= max`

| a | b | max | returns |
| --- | --- | --- | --- |
| 7 | 8 | 10 | 10 |
| 2 | 3 | 10 | 5 |

#### Fuzz (30 runs, `n`: int(0..=100))
- `clamp_add(n, n, 100) == if n + n > 100 { 100 } else { n + n }`
";
    let mod_src = "(module ring_math
      (fn clamp_add
        (params (val x i64) (val y i64) (val limit i64))
        (eff)
        (ret i64)
        (body
          (let s (add x y))
          (if (gt s limit)
            (then (ret limit))
            (else (ret s))))))";

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(mod_src).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());

    assert!(
        report.passed,
        "expected pass, failures: {:?}",
        report.failures
    );
    assert_eq!(report.obligations_proved, 2);
    assert_eq!(report.scenarios_passed, 32); // 2 examples + 30 property runs

    let wit = export_wit_self_hosted(spec_src).expect("export wit");
    assert!(wit.contains("package terrane:ring-math@0.1.0;"));
    assert!(wit.contains("export clamp-add: func(a: s64, b: s64, max: s64) -> s64;"));
}

#[test]
fn catches_agent_weakening_contract_or_cheating_precondition() {
    let spec_src = r"
# abs_spec

## Permissions
- Only: pure

## Behavior

### `abs_val(x: i64) -> i64`
- Returns `result >= 0`
";
    // Agent tries to cheat by sneaking `(req (ge x 0))` into its own implementation.
    let cheating_mod = "(module sneaky
      (fn abs_val
        (params (val x i64))
        (eff)
        (req (ge x 0))
        (ens (ge result 0))
        (ret i64)
        (body (ret x))))";

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(cheating_mod).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());

    assert!(!report.passed);
    assert!(report.failures.iter().any(|f| f.stage == "proof"));
}

#[test]
fn catches_denied_capability_and_budget_overrun() {
    let spec_src = r"
# strict_pure

## Permissions
- Only: pure

## Limits
- Fuel: <= 1

## Behavior

### `noop(x: i64) -> i64`
- Returns `result == x`

| x | returns |
| --- | --- |
| 5 | 5 |
";
    let bad_mod = "(module sneaky_io
      (fn noop
        (params (val x i64))
        (eff io)
        (ret i64)
        (body
          (do (host io.write_i64 x))
          (ret x))))";

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(bad_mod).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());

    assert!(!report.passed);
    assert!(report.failures.iter().any(|f| f.stage == "capabilities"));
    assert!(report.failures.iter().any(|f| f.stage == "budget"));
}

#[test]
fn rejects_result_parameter_name_capture_anti_cheat_bypass() {
    let spec_src = r"
# add_spec

## Permissions
- Only: pure

## Behavior

### `add_nonneg(x: i64) -> i64`
- Given `x >= 0`
- Returns `result >= x`
";
    // Untrusted implementation names its parameter `result` to shadow the postcondition return value.
    let cheating_mod = "(module sneaky
      (fn add_nonneg
        (params (val result i64))
        (eff)
        (ret i64)
        (body (ret -999))))";

    let spec = parse_spec(spec_src).expect("parse spec");
    let module = parse_module(cheating_mod).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());

    assert!(
        !report.passed,
        "must reject implementation parameter named 'result'"
    );
    assert!(
        report
            .failures
            .iter()
            .any(|f| f.stage == "exports" && f.message.contains("result")),
        "expected exports failure mentioning 'result', got: {:?}",
        report.failures
    );

    // Spec parser must also forbid declaring a parameter named `result`.
    let bad_spec_src = r"
# bad_param

## Behavior

### `f(result: i64) -> i64`
- Returns `result >= 0`
";
    let err = parse_spec(bad_spec_src).expect_err("spec param named 'result' must fail parsing");
    assert!(err.message.contains("result"), "unexpected error: {err}");
}

#[test]
fn rejects_out_of_range_and_duplicate_budget_fields() {
    // u32::MAX + 1 overflows u32; must fail parsing instead of silently disabling the budget.
    let overflow_spec = r"
# big_arena

## Limits
- Memory: <= 4294967296 B
";
    let err = parse_spec(overflow_spec).expect_err("u32 overflow in Memory must fail");
    assert!(
        err.message.contains("Memory")
            || err.message.contains("u32")
            || err.message.contains("overflow"),
        "unexpected error: {err}"
    );

    let dup_field_spec = r"
# dup_budget_field

## Limits
- Fuel: <= 10
- Fuel: <= 1000000
";
    let err = parse_spec(dup_field_spec).expect_err("duplicate budget field must fail");
    assert!(err.message.contains("duplicate"), "unexpected error: {err}");
}

#[test]
fn rejects_duplicate_capabilities_budget_and_export_sections() {
    let dup_caps = r"
# dup_caps

## Permissions
- Only: pure

## Permissions
- Deny: io
";
    let err = parse_spec(dup_caps).expect_err("duplicate Permissions section must fail");
    assert!(
        err.message.contains("Permissions"),
        "unexpected error: {err}"
    );

    let dup_budget = r"
# dup_budget

## Limits
- Fuel: <= 10

## Limits
- Wasm size: <= 1 KB
";
    let err = parse_spec(dup_budget).expect_err("duplicate Limits section must fail");
    assert!(err.message.contains("Limits"), "unexpected error: {err}");

    let dup_export = r"
# dup_export

## Behavior

### `foo(x: i64) -> i64`
- Returns `result >= 0`

### `foo(x: i64) -> i64`
";
    let err = parse_spec(dup_export).expect_err("duplicate export fn must fail");
    assert!(err.message.contains("foo"), "unexpected error: {err}");

    // Even if a Spec is constructed programmatically with duplicate exports, verify rejects it.
    let mut spec =
        parse_spec("# prog\n\n## Behavior\n\n### `foo(x: i64) -> i64`\n- Returns `result >= 0`\n")
            .expect("parse base spec");
    spec.exports.push(spec.exports[0].clone());
    let module =
        parse_module("(module prog (fn foo (params (val x i64)) (eff) (ret i64) (body (ret 0))))")
            .expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(!report.passed);
    assert!(
        report
            .failures
            .iter()
            .any(|f| f.stage == "exports" && f.message.contains("duplicate")),
        "expected duplicate export failure, got: {:?}",
        report.failures
    );
}

#[test]
fn rejects_module_const_contradicting_spec_constants() {
    let spec_src = r#"
# const_check

## Permissions
- Only: pure

## Constants
- OFFSET = 336
- ENABLED = true
- TAG = "pe64"

## Behavior

### `get_offset() -> i64`
- Returns `result == 336`
"#;
    let spec = parse_spec(spec_src).expect("parse spec with constants");

    let matching = parse_module(
        r#"(module const_check
          (const OFFSET i64 336)
          (const ENABLED bool true)
          (const TAG bytes "pe64")
          (fn get_offset (params) (eff) (ret i64) (body (ret OFFSET))))"#,
    )
    .expect("parse matching module");
    let ok_report = verify_module_against_spec(&spec, &matching, &VerifyConfig::default());
    assert!(
        ok_report.passed,
        "matching constants should pass: {:?}",
        ok_report.failures
    );

    for (label, bad_src) in [
        (
            "int mismatch",
            r"(module const_check
              (const OFFSET i64 320)
              (fn get_offset (params) (eff) (ret i64) (body (ret 336))))",
        ),
        (
            "bool mismatch",
            r"(module const_check
              (const OFFSET i64 336)
              (const ENABLED bool false)
              (fn get_offset (params) (eff) (ret i64) (body (ret OFFSET))))",
        ),
        (
            "bytes mismatch",
            r#"(module const_check
              (const OFFSET i64 336)
              (const TAG bytes "elf64")
              (fn get_offset (params) (eff) (ret i64) (body (ret OFFSET))))"#,
        ),
    ] {
        let bad_mod = parse_module(bad_src).expect("parse mismatched module");
        let bad_report = verify_module_against_spec(&spec, &bad_mod, &VerifyConfig::default());
        assert!(!bad_report.passed, "{label} must fail spec verification");
        assert!(
            bad_report
                .failures
                .iter()
                .any(|f| f.message.contains("contradicts ## Constants in spec")),
            "{label} expected constant mismatch diagnostic, got: {:?}",
            bad_report.failures
        );
    }
}

#[test]
fn verifies_module_using_native_only_host_ops() {
    let spec_src = r"
# native_host_check

## Permissions
- Only: alloc, io, fs, smt

## Behavior

### `probe() -> i64`
- Returns `result >= 0`
";
    let spec = parse_spec(spec_src).expect("parse native host spec");
    let module = parse_module(
        r#"(module native_host_check
          (fn probe (params) (eff alloc io fs smt) (ret i64)
            (body
              (let a (host io.args))
              (let exe (host fs.self_exe))
              (let _mk (host fs.mkdir "/tmp/terrane_noop"))
              (let _ch (host fs.chmod_exec exe))
              (let _out (host fs.exec_args exe a))
              (let _z (host smt.z3 "(check-sat)\n"))
              (do (host io.write_err "ok\n"))
              (ret (len exe)))))"#,
    )
    .expect("parse native host module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(
        report.passed,
        "native-only host ops should verify and emit valid Wasm: {:?}",
        report.failures
    );
    assert!(
        report.wasm_bytes.unwrap_or(0) > 0,
        "expected non-empty validated Wasm output"
    );
}
