//! Integration tests for `.trnspec` parsing, WIT export, capability enforcement,
//! anti-cheat Z3 contract verification, budgets, and seeded property scenarios.

use terrane_ir::parse_module;
use terrane_spec::{VerifyConfig, export_wit, parse_spec, verify_module_against_spec};

#[test]
fn verifies_valid_module_and_exports_wit() {
    let spec_src = r"
spec ring_math v1 {
  capabilities {
    allow: []
    deny: [io, clock, rng, alloc]
  }

  export fn clamp_add(a: i64, b: i64, max: i64) -> i64
    requires a >= 0 && b >= 0 && max > 0 && a <= max && b <= max
    ensures result >= 0 && result <= max

  budget {
    max_wasm_bytes: 1024
    max_arena_bytes: 0
    max_fuel: 200
  }

  scenarios {
    assert clamp_add(7, 8, 10) == 10
    assert clamp_add(2, 3, 10) == 5
    property(seeds: 30) forall n in 0..=100 {
      clamp_add(n, n, 100) == if n + n > 100 { 100 } else { n + n }
    }
  }
}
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
    assert_eq!(report.scenarios_passed, 34); // 2 asserts + 2 endpoints + 30 seeds

    let wit = export_wit(&spec);
    assert!(wit.contains("package terrane:ring-math@0.1.0;"));
    assert!(wit.contains("export clamp-add: func(a: s64, b: s64, max: s64) -> s64;"));
}

#[test]
fn catches_agent_weakening_contract_or_cheating_precondition() {
    let spec_src = r"
spec abs_spec v1 {
  capabilities { allow: [] }
  export fn abs_val(x: i64) -> i64
    ensures result >= 0
}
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
spec strict_pure v1 {
  capabilities {
    allow: []
    deny: [io]
  }
  export fn noop(x: i64) -> i64
    ensures result == x
  budget {
    max_fuel: 1
  }
  scenarios {
    assert noop(5) == 5
  }
}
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
spec add_spec v1 {
  capabilities { allow: [] }
  export fn add_nonneg(x: i64) -> i64
    requires x >= 0
    ensures result >= x
}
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
spec bad_param v1 {
  export fn f(result: i64) -> i64
    ensures result >= 0
}
";
    let err = parse_spec(bad_spec_src).expect_err("spec param named 'result' must fail parsing");
    assert!(err.message.contains("result"), "unexpected error: {err}");
}

#[test]
fn rejects_out_of_range_and_duplicate_budget_fields() {
    // u32::MAX + 1 fits in i64 but overflows u32; must fail parsing instead of disabling the budget.
    let overflow_spec = r"
spec big_arena v1 {
  budget {
    max_arena_bytes: 4294967296
  }
}
";
    let err = parse_spec(overflow_spec).expect_err("u32 overflow in max_arena_bytes must fail");
    assert!(
        err.message.contains("max_arena_bytes"),
        "unexpected error: {err}"
    );

    let dup_field_spec = r"
spec dup_budget_field v1 {
  budget {
    max_fuel: 10
    max_fuel: 1000000
  }
}
";
    let err = parse_spec(dup_field_spec).expect_err("duplicate budget field must fail");
    assert!(err.message.contains("duplicate"), "unexpected error: {err}");
}

#[test]
fn rejects_duplicate_capabilities_budget_and_export_sections() {
    let dup_caps = r"
spec dup_caps v1 {
  capabilities { allow: [] }
  capabilities { deny: [io] }
}
";
    let err = parse_spec(dup_caps).expect_err("duplicate capabilities block must fail");
    assert!(
        err.message.contains("capabilities"),
        "unexpected error: {err}"
    );

    let dup_budget = r"
spec dup_budget v1 {
  budget { max_fuel: 10 }
  budget { max_wasm_bytes: 1024 }
}
";
    let err = parse_spec(dup_budget).expect_err("duplicate budget block must fail");
    assert!(err.message.contains("budget"), "unexpected error: {err}");

    let dup_export = r"
spec dup_export v1 {
  export fn foo(x: i64) -> i64 ensures result >= 0
  export fn foo(x: i64) -> i64
}
";
    let err = parse_spec(dup_export).expect_err("duplicate export fn must fail");
    assert!(err.message.contains("foo"), "unexpected error: {err}");

    // Even if a Spec is constructed programmatically with duplicate exports, verify rejects it.
    let mut spec = parse_spec("spec prog v1 { export fn foo(x: i64) -> i64 ensures result >= 0 }")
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
