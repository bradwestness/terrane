//! Tests for hierarchical namespaces (`a/b/c`), qualified callees (`a/b::fn`),
//! WIT namespace mapping, monotonic `_plate.trn.v.md` ceilings, and recursive
//! convention-over-configuration directory verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use terrane::ir::Effect;
use terrane::spec::{VerifyConfig, apply_policy_ceiling, parse_spec, verify_directory};
use terrane::wasm::export_wit_self_hosted;
use terrane::wasm::parse_module;

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "terrane_ws_test_{prefix}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn write(&self, rel: &str, contents: &str) -> PathBuf {
        let full = self.path.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&full, contents).expect("write file");
        full
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn parses_hierarchical_namespaces_and_qualified_callees_across_dialects() {
    // IR module namespace + qualified call syntax.
    let ir = r"
(module compiler/sexpr/lexer
  (fn helper
    (params (val x i64))
    (eff)
    (ret i64)
    (body (ret (add x 1))))
  (fn caller
    (params (val x i64))
    (eff)
    (ret i64)
    (body (ret (call compiler/sexpr/lexer::helper x)))))
";
    let module = parse_module(ir).expect("parse namespaced module");
    assert_eq!(module.name, "compiler/sexpr/lexer");

    // VerifiedMark namespace + WIT mapping.
    let md_raw = r"# compiler/sexpr/lexer

## Permissions
- Only: `alloc`

## Behavior

### `tokenize(x: int) -> int`
";
    let md_spec = parse_spec(md_raw).expect("parse namespaced markdown spec");
    assert_eq!(md_spec.name, "compiler/sexpr/lexer");
    let wit = export_wit_self_hosted(md_raw).expect("export wit");
    assert!(
        wit.contains("package compiler:sexpr-lexer@0.1.0;"),
        "unexpected WIT header:\n{wit}"
    );
    assert!(
        wit.contains("world sexpr-lexer {"),
        "unexpected world:\n{wit}"
    );

    // Multi-segment namespace + WIT mapping.
    let billing_raw = "# billing/ledger/vat\n\n## Permissions\n- Only: pure\n\n## Behavior\n\n### `calc(a: i64) -> i64`\n";
    let billing_spec = parse_spec(billing_raw).expect("parse namespaced .trn.v.md");
    assert_eq!(billing_spec.name, "billing/ledger/vat");
    let billing_wit = export_wit_self_hosted(billing_raw).expect("export wit");
    assert!(billing_wit.contains("package billing:ledger-vat@0.1.0;"));

    // Backward-compatible single-segment WIT mapping.
    let flat_raw = "# arena_sum\n\n## Behavior\n\n### `sum(n: int) -> int`\n";
    let _flat_spec = parse_spec(flat_raw).expect("flat spec");
    assert!(
        export_wit_self_hosted(flat_raw)
            .expect("export wit")
            .contains("package terrane:arena-sum@0.1.0;")
    );
}

#[test]
fn rejects_invalid_namespaces_and_malformed_callees() {
    for bad_ns in [
        "/leading",
        "trailing/",
        "double//slash",
        "a/../b",
        "1bad/seg",
    ] {
        let ir = format!("(module {bad_ns})");
        assert!(
            parse_module(&ir).is_err(),
            "IR should reject invalid namespace '{bad_ns}'"
        );
        let md = format!("# {bad_ns}\n");
        assert!(
            parse_spec(&md).is_err(),
            "Markdown spec should reject invalid namespace '{bad_ns}'"
        );
    }

    for bad_callee in ["a/b::", "::foo", "a//b::foo", "a::b::c"] {
        let ir =
            format!("(module ok (fn f (params) (eff) (ret i64) (body (ret (call {bad_callee})))))");
        assert!(
            parse_module(&ir).is_err(),
            "IR should reject malformed callee '{bad_callee}'"
        );
    }
}

#[test]
fn policy_ceiling_tightens_monotonically_and_rejects_widening() {
    let policy = parse_spec(
        r"# compiler

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 64 KB
- Fuel: <= 5,000
",
    )
    .expect("parse policy");

    // 1. Child with omitted sections inherits policy allowlist and budgets.
    let sparse_child =
        parse_spec("# compiler/leaf\n\n## Behavior\n\n### `f(x: int) -> int`\n").expect("sparse");
    let (eff, violations) = apply_policy_ceiling(&policy, "_plate.trn.v.md", &sparse_child);
    assert!(
        violations.is_empty(),
        "unexpected violations: {violations:?}"
    );
    assert!(eff.capabilities.has_allowlist);
    assert!(eff.capabilities.allow.contains(&Effect::Alloc));
    assert_eq!(eff.budget.max_wasm_bytes, Some(2048));
    assert_eq!(eff.budget.max_arena_bytes, Some(65_536));
    assert_eq!(eff.budget.max_fuel, Some(5_000));

    // 1b. Explicit Deny policy propagates and rejects child allowing denied capability.
    let deny_policy =
        parse_spec("# root\n\n## Permissions\n- Deny: `io`, `clock`\n").expect("deny policy");
    let io_child = parse_spec("# root/log\n\n## Permissions\n- Allow: `io`\n").expect("io child");
    let (eff_deny, deny_violations) =
        apply_policy_ceiling(&deny_policy, "root/_plate.trn.v.md", &io_child);
    assert_eq!(deny_violations.len(), 1);
    assert_eq!(deny_violations[0].stage, "policy");
    assert!(eff_deny.capabilities.deny.contains(&Effect::Io));
    assert!(!eff_deny.capabilities.allow.contains(&Effect::Io));

    // 2. Child that tightens further is allowed and keeps stricter values.
    let tighter_child = parse_spec(
        r"# compiler/strict

## Permissions
- Only: pure

## Limits
- Wasm size: <= 1 KB
- Memory: <= 16 KB
- Fuel: <= 1,000

## Behavior

### `f(x: int) -> int`
",
    )
    .expect("tighter");
    let (eff, violations) = apply_policy_ceiling(&policy, "_plate.trn.v.md", &tighter_child);
    assert!(
        violations.is_empty(),
        "unexpected violations: {violations:?}"
    );
    assert!(eff.capabilities.allow.is_empty());
    assert_eq!(eff.budget.max_wasm_bytes, Some(1024));
    assert_eq!(eff.budget.max_arena_bytes, Some(16_384));
    assert_eq!(eff.budget.max_fuel, Some(1_000));

    // 3. Child trying to widen capabilities and budgets is rejected AND clamped.
    let rogue_child = parse_spec(
        r"# compiler/rogue

## Permissions
- Only: `alloc`, `io`, `rng`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 256 KB
- Fuel: <= 20,000

## Behavior

### `f(x: int) -> int`
",
    )
    .expect("rogue");
    let (eff, violations) = apply_policy_ceiling(&policy, "_plate.trn.v.md", &rogue_child);
    assert_eq!(
        violations.len(),
        5,
        "expected 2 cap + 3 budget violations: {violations:?}"
    );
    assert!(violations.iter().all(|v| v.stage == "policy"));
    assert!(eff.capabilities.allow.contains(&Effect::Alloc));
    assert!(!eff.capabilities.allow.contains(&Effect::Io));
    assert!(!eff.capabilities.allow.contains(&Effect::Rng));
    assert_eq!(eff.budget.max_wasm_bytes, Some(2048));
    assert_eq!(eff.budget.max_arena_bytes, Some(65_536));
    assert_eq!(eff.budget.max_fuel, Some(5_000));
}

#[test]
fn verify_directory_enforces_nested_policies_and_catches_violations() {
    let tmp = TempDir::new("nested");

    // Root policy: pure or alloc, <= 2 KB wasm.
    tmp.write(
        "specs/_plate.trn.v.md",
        "# root\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Wasm size: <= 2 KB\n",
    );
    // Subdir policy tightens to pure (Only: pure), <= 1 KB wasm.
    tmp.write(
        "specs/math/_plate.trn.v.md",
        "# math\n\n## Permissions\n- Only: pure\n\n## Limits\n- Wasm size: <= 1 KB\n",
    );
    // Valid pure spec that omits Permissions/Limits -> inherits math/_plate.trn.v.md!
    tmp.write(
        "specs/math/inc.trn.v.md",
        "# math/inc\n\n## Behavior\n\n### `inc(x: int) -> int`\n- Given `0 <= x <= 100`\n- Returns `result == x + 1`\n\n| x | returns |\n| --- | --- |\n| 5 | 6 |\n",
    );
    tmp.write(
        "src/math/inc.trn",
        "(module math/inc (fn inc (params (val x i64)) (eff) (ret i64) (req (and (ge x 0) (le x 100))) (ens (eq result (add x 1))) (body (ret (add x 1)))))",
    );

    let report = verify_directory(
        &tmp.path().join("specs"),
        &tmp.path().join("src"),
        &VerifyConfig::default(),
    )
    .expect("verify_directory");
    assert!(report.passed, "expected pass: {report:#?}");
    assert_eq!(report.specs_checked, 1);
    assert_eq!(report.policies_loaded, 2);
    assert_eq!(report.results[0].applied_policies.len(), 2);

    // Now add a rogue module under math/ that uses `alloc` (forbidden by inherited math/_policy).
    tmp.write(
        "specs/math/leaky.trn.v.md",
        "# math/leaky\n\n## Behavior\n\n### `mk(n: int) -> int`\n",
    );
    tmp.write(
        "src/math/leaky.trn",
        "(module math/leaky (fn mk (params (val n i64)) (eff alloc) (ret i64) (body (ret 0))))",
    );

    let report_fail = verify_directory(
        &tmp.path().join("specs"),
        &tmp.path().join("src"),
        &VerifyConfig::default(),
    )
    .expect("verify_directory");
    assert!(!report_fail.passed);
    let leaky = report_fail
        .results
        .iter()
        .find(|r| r.report.spec == "math/leaky")
        .expect("leaky entry");
    assert!(!leaky.report.passed);
    assert!(
        leaky
            .report
            .failures
            .iter()
            .any(|f| f.stage == "capabilities"),
        "expected inherited capability failure, got {:?}",
        leaky.report.failures
    );
}

#[test]
fn verify_directory_catches_child_policy_widening_parent_policy() {
    let tmp = TempDir::new("widen_pol");
    tmp.write(
        "specs/_plate.trn.v.md",
        "# root\n\n## Permissions\n- Only: pure\n\n## Limits\n- Wasm size: <= 1 KB\n",
    );
    // Child policy attempts to widen root policy!
    tmp.write(
        "specs/sub/_plate.trn.v.md",
        "# sub\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Wasm size: <= 4 KB\n",
    );
    // Leaf spec omits sections completely.
    tmp.write(
        "specs/sub/id.trn.v.md",
        "# sub/id\n\n## Behavior\n\n### `id(x: int) -> int`\n",
    );
    tmp.write(
        "src/sub/id.trn",
        "(module sub/id (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    );

    let report = verify_directory(
        &tmp.path().join("specs"),
        &tmp.path().join("src"),
        &VerifyConfig::default(),
    )
    .expect("verify_directory");
    assert!(!report.passed);
    let failures = &report.results[0].report.failures;
    assert!(
        failures.iter().filter(|f| f.stage == "policy").count() == 2,
        "expected 2 policy widening failures, got {failures:?}"
    );
}

#[test]
fn verify_directory_rejects_bad_policies_empty_dirs_and_ambiguity() {
    // 1. Empty specs dir.
    let empty = TempDir::new("empty");
    fs::create_dir_all(empty.path().join("specs")).expect("mkdir");
    fs::create_dir_all(empty.path().join("src")).expect("mkdir");
    assert!(
        verify_directory(
            &empty.path().join("specs"),
            &empty.path().join("src"),
            &VerifyConfig::default()
        )
        .is_err()
    );

    // 2. Policy file containing exports is rejected.
    let bad_pol = TempDir::new("bad_pol");
    bad_pol.write(
        "specs/_plate.trn.v.md",
        "# root\n\n## Behavior\n\n### `oops(x: int) -> int`\n",
    );
    bad_pol.write(
        "specs/a.trn.v.md",
        "# a\n\n## Behavior\n\n### `f(x: int) -> int`\n",
    );
    bad_pol.write(
        "src/a.trn",
        "(module a (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    );
    let err = verify_directory(
        &bad_pol.path().join("specs"),
        &bad_pol.path().join("src"),
        &VerifyConfig::default(),
    )
    .expect_err("policy with exports should error");
    assert!(err.contains("may only define"), "got: {err}");

    // 4. Ambiguous duplicate module names fail cleanly.
    let ambig = TempDir::new("ambig");
    ambig.write(
        "specs/dup.trn.v.md",
        "# dup\n\n## Behavior\n\n### `f(x: int) -> int`\n",
    );
    ambig.write(
        "src/one/dup.trn",
        "(module dup (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    );
    ambig.write(
        "src/two/dup.trn",
        "(module dup (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    );
    let report = verify_directory(
        &ambig.path().join("specs"),
        &ambig.path().join("src"),
        &VerifyConfig::default(),
    )
    .expect("ambig report");
    assert!(!report.passed);
    assert!(
        report.results[0]
            .report
            .failures
            .iter()
            .any(|f| f.stage == "workspace" && f.message.contains("ambiguous")),
        "got: {:?}",
        report.results[0].report.failures
    );
}

#[test]
fn verify_directory_verifies_real_compiler_tree_under_policy() {
    let root = repo_root();
    let report = verify_directory(
        &root.join("plates/compiler"),
        &root.join("plates/compiler"),
        &VerifyConfig::default(),
    )
    .expect("verify plates/compiler standalone plate");
    assert!(
        report.passed,
        "expected compiler specs to pass: {report:#?}"
    );
    assert_eq!(report.specs_checked, 13);
    assert_eq!(report.policies_loaded, 2);
}
