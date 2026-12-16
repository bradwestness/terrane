//! Cross-implementation `VerifiedMark` Core v0.1 & WebAssembly Profile (`verifiedmark-wasm/0.1`)
//! conformance test suite.
//!
//! Exercises:
//! 1. The standalone, zero-import portable `plates/compiler/.trn/bootstrap/spec_parser.wasm` linter
//!    (`lint_markdown_spec_self_hosted` in both strict Core and WebAssembly Profile modes),
//! 2. Full Stage-0 + self-hosted `terrane::spec::parse_spec` hydration (`spec_parser.wasm` +
//!    `spec_values.wasm` + `orchestrator.wasm` + `spec_verify.wasm`),
//! 3. End-to-end `terrane lint` CLI (`--profile core|wasm`, `--json`),
//! 4. Live Z3 + Wasm verification of a Core v0.1 conformance spec with struct-literal `#### Fuzz`.
//!
//! Runs against the canonical `bradwestness/verifiedmark` conformance corpus (`conformance/valid/`,
//! `conformance/invalid/`, and `conformance/profiles/wasm/`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    BOOTSTRAP_SPEC_PARSER_WASM, lint_markdown_spec_self_hosted, parse_markdown_spec_self_hosted,
    parse_module,
};

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn resolve_conformance_root() -> PathBuf {
    if let Ok(env_dir) = std::env::var("VERIFIEDMARK_CONFORMANCE_DIR") {
        let p = PathBuf::from(&env_dir);
        assert!(
            p.join("valid").is_dir() && p.join("invalid").is_dir(),
            "VERIFIEDMARK_CONFORMANCE_DIR='{env_dir}' does not contain valid/ and invalid/"
        );
        return p;
    }
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root");
    let sibling = repo_root.join("../verifiedmark/conformance");
    if sibling.join("valid").is_dir() && sibling.join("invalid").is_dir() {
        return sibling;
    }
    let vendored = repo_root.join("tests/conformance/verifiedmark");
    assert!(
        vendored.join("valid").is_dir() && vendored.join("invalid").is_dir(),
        "no VerifiedMark conformance corpus found (checked VERIFIEDMARK_CONFORMANCE_DIR, {}, and {})",
        sibling.display(),
        vendored.display()
    );
    vendored
}

fn collect_md(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("md"))
        .collect();
    files.sort();
    files
}

#[test]
fn verifiedmark_core_valid_fixtures_pass_wasm_linter_and_full_parser() {
    let root = resolve_conformance_root();
    let files = collect_md(&root.join("valid"));
    assert!(
        files.len() >= 6,
        "expected >= 6 valid Core fixtures, got {}",
        files.len()
    );

    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(path).expect("read fixture");
        if let Err(e) = lint_markdown_spec_self_hosted(&text, true).expect("wasm runtime") {
            failures.push(format!(
                "spec_parser.wasm (core) rejected valid/{name}: {e:?}"
            ));
        }
        if let Err(e) = parse_markdown_spec_self_hosted(&text).expect("wasm runtime") {
            failures.push(format!(
                "spec_parser.wasm (wasm) rejected valid/{name}: {e:?}"
            ));
        }
        if let Err(e) = parse_spec(&text) {
            failures.push(format!("parse_spec rejected valid/{name}: {e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Valid Core conformance failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn verifiedmark_wasm_profile_fixtures_pass_wasm_and_reject_strict_core() {
    let root = resolve_conformance_root();
    let files = collect_md(&root.join("profiles/wasm"));
    assert!(
        !files.is_empty(),
        "expected >= 1 wasm profile conformance fixture"
    );

    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(path).expect("read fixture");
        if let Err(e) = lint_markdown_spec_self_hosted(&text, false).expect("wasm runtime") {
            failures.push(format!(
                "spec_parser.wasm (wasm) rejected profiles/wasm/{name}: {e:?}"
            ));
        }
        if lint_markdown_spec_self_hosted(&text, true)
            .expect("wasm runtime")
            .is_ok()
        {
            failures.push(format!(
                "spec_parser.wasm (strict core) unexpectedly accepted Wasm-profile fixture profiles/wasm/{name}"
            ));
        }
        if let Err(e) = parse_spec(&text) {
            failures.push(format!("parse_spec rejected profiles/wasm/{name}: {e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Wasm profile conformance failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn verifiedmark_core_invalid_fixtures_fail_wasm_linter_and_full_parser() {
    let root = resolve_conformance_root();
    let files = collect_md(&root.join("invalid"));
    assert!(
        files.len() >= 6,
        "expected >= 6 invalid Core fixtures, got {}",
        files.len()
    );

    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(path).expect("read fixture");
        if lint_markdown_spec_self_hosted(&text, true)
            .expect("wasm runtime")
            .is_ok()
        {
            failures.push(format!(
                "spec_parser.wasm (core) unexpectedly accepted invalid/{name}"
            ));
        }
        if parse_markdown_spec_self_hosted(&text)
            .expect("wasm runtime")
            .is_ok()
        {
            failures.push(format!(
                "spec_parser.wasm (wasm) unexpectedly accepted invalid/{name}"
            ));
        }
        if parse_spec(&text).is_ok() {
            failures.push(format!("parse_spec unexpectedly accepted invalid/{name}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Invalid Core conformance failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn portable_spec_parser_wasm_has_zero_host_imports() {
    // Parse raw Wasm sections and verify section ID 2 (Import) is absent so
    // `spec_parser.wasm` can be embedded directly into any Wasm host (browser,
    // Deno, Node, Python, .NET, Wasmtime) with an empty import object.
    let wasm = BOOTSTRAP_SPEC_PARSER_WASM;
    assert!(wasm.starts_with(b"\0asm"), "missing Wasm magic header");
    let mut i = 8usize;
    let mut saw_import_section = false;
    while i < wasm.len() {
        let sec_id = wasm[i];
        i += 1;
        let mut size = 0usize;
        let mut shift = 0u32;
        loop {
            let b = wasm[i];
            i += 1;
            size |= usize::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        if sec_id == 2 && size > 0 {
            saw_import_section = true;
        }
        i += size;
    }
    assert!(
        !saw_import_section,
        "portable spec_parser.wasm must have zero host imports"
    );
}

#[test]
fn terrane_lint_cli_checks_valid_wasm_and_invalid_verifiedmark_corpora() {
    let root = resolve_conformance_root();

    let ok_core = Command::new(terrane_bin())
        .args([
            "lint",
            root.join("valid").to_str().expect("utf8"),
            "--profile",
            "core",
            "--json",
        ])
        .output()
        .expect("run terrane lint valid core");
    assert!(
        ok_core.status.success(),
        "terrane lint valid core failed: {}",
        String::from_utf8_lossy(&ok_core.stderr)
    );
    let parsed_ok: serde_json::Value =
        serde_json::from_slice(&ok_core.stdout).expect("valid lint JSON");
    assert_eq!(parsed_ok["ok"], true);
    assert_eq!(parsed_ok["profile"], "core");
    assert!(parsed_ok["checked"].as_u64().unwrap_or(0) >= 6);

    let ok_wasm = Command::new(terrane_bin())
        .args([
            "lint",
            root.join("profiles/wasm").to_str().expect("utf8"),
            "--profile",
            "wasm",
            "--json",
        ])
        .output()
        .expect("run terrane lint wasm profile");
    assert!(
        ok_wasm.status.success(),
        "terrane lint wasm profile failed: {}",
        String::from_utf8_lossy(&ok_wasm.stderr)
    );

    let bad_core = Command::new(terrane_bin())
        .args([
            "lint",
            root.join("invalid").to_str().expect("utf8"),
            "--profile",
            "core",
            "--json",
        ])
        .output()
        .expect("run terrane lint invalid core");
    assert!(
        !bad_core.status.success(),
        "terrane lint invalid must exit non-zero"
    );
    let parsed_bad: serde_json::Value =
        serde_json::from_slice(&bad_core.stdout).expect("valid invalid lint JSON");
    assert_eq!(parsed_bad["ok"], false);
    assert!(parsed_bad["failed"].as_u64().unwrap_or(0) >= 6);
    assert_eq!(
        parsed_bad["failed"].as_u64(),
        parsed_bad["checked"].as_u64(),
        "every invalid fixture must fail: {parsed_bad}"
    );
}

fn read_conformance_fixture(root: &Path, stem: &str) -> String {
    let vmd = root.join(format!("{stem}.v.md"));
    if vmd.exists() {
        return fs::read_to_string(&vmd).unwrap_or_else(|e| panic!("read {}: {e}", vmd.display()));
    }
    let md = root.join(format!("{stem}.md"));
    fs::read_to_string(&md).unwrap_or_else(|e| panic!("read {}: {e}", md.display()))
}

#[test]
fn verifiedmark_core_fixtures_verify_end_to_end_with_z3_and_struct_fuzz() {
    let root = resolve_conformance_root();

    // 1. `01_pure_contracts.(v.)md` verified verbatim against a pure Terrane implementation.
    let refund_spec_text = read_conformance_fixture(&root, "valid/01_pure_contracts");
    let refund_spec = parse_spec(&refund_spec_text).expect("parse 01_pure_contracts");
    let refund_mod = parse_module(
        "(module Orders/RefundRules
           (fn can_refund
             (params (val amount_cents i64) (val captured_cents i64) (val refunded_cents i64))
             (eff)
             (ret bool)
             (body
               (ret (and (gt amount_cents 0) (le amount_cents (sub captured_cents refunded_cents)))))))",
    )
    .expect("parse Orders/RefundRules");
    let refund_rep =
        verify_module_against_spec(&refund_spec, &refund_mod, &VerifyConfig::default());
    assert!(
        refund_rep.passed,
        "Orders/RefundRules must satisfy 01_pure_contracts verbatim: {:?}",
        refund_rep.failures
    );
    assert_eq!(refund_rep.scenarios_passed, 3);

    // 2. `02_invariants_and_fuzz.v.md` verified VERBATIM with `- Only: pure` via Terrane's
    // zero-allocation WebAssembly 2.0 multi-value value-struct ABI (`0 B` arena memory):
    // proves `## Constants`, `## Invariants`, table cases, AND live struct-literal `#### Fuzz`
    // (`increment(Counter { value: v }, d).value >= v`).
    let counter_spec_text = read_conformance_fixture(&root, "valid/02_invariants_and_fuzz");
    let counter_spec = parse_spec(&counter_spec_text).expect("parse 02_invariants_and_fuzz");
    let counter_mod = parse_module(
        "(module Core/Counter
           (struct Counter (field value i64))
           (fn increment
             (params (val c Counter) (val delta i64))
             (eff)
             (ret Counter)
             (body
               (let cur (get c value))
               (if (gt delta (sub 1000 cur))
                 (then (ret (new Counter 1000)))
                 (else (ret (new Counter (add cur delta))))))))",
    )
    .expect("parse Core/Counter module");
    let counter_rep =
        verify_module_against_spec(&counter_spec, &counter_mod, &VerifyConfig::default());
    assert!(
        counter_rep.passed,
        "Core/Counter must satisfy 02_invariants_and_fuzz verbatim in pure mode: {:?}",
        counter_rep.failures
    );
    assert_eq!(
        counter_rep.peak_arena_bytes, 0,
        "pure value-struct Core/Counter must allocate 0 arena bytes"
    );
    assert!(
        counter_rep.scenarios_passed >= 27,
        "expected 2 table rows + 25 fuzz runs >= 27 scenarios, got {}",
        counter_rep.scenarios_passed
    );

    // 3. `07_bitwise_contracts.v.md` verified VERBATIM under default `Overflow: checked`
    // (bijective `int2bv(s64_of_bv(x)) -> x` and `(= (s64_of_bv x) (s64_of_bv y)) -> (= x y)`
    // cancellation proves `(1 << result) == v`, `(result & mask) == result`, and bitwise fuzz).
    let bit_spec_text = read_conformance_fixture(&root, "valid/07_bitwise_contracts");
    let bit_spec = parse_spec(&bit_spec_text).expect("parse 07_bitwise_contracts");
    let bit_mod = parse_module(
        "(module Core/BitMath
           (fn pow2_shift
             (params (val v i64))
             (eff)
             (ret i64)
             (body
               (if (le v 1) (then (ret -1)))
               (let_mut k 1)
               (while
                 (inv (and (ge k 1) (le k 63)))
                 (decreases (sub 63 k))
                 (le k 62)
                 (if (eq (shl 1 k) v) (then (ret k)))
                 (set k (add k 1)))
               (ret -1)))
           (fn align_down_pow2
             (params (val n i64) (val mask i64))
             (eff)
             (ret i64)
             (body (ret (band n mask)))))",
    )
    .expect("parse Core/BitMath");
    let bit_rep = verify_module_against_spec(&bit_spec, &bit_mod, &VerifyConfig::default());
    assert!(
        bit_rep.passed,
        "Core/BitMath must satisfy 07_bitwise_contracts verbatim: {:?}",
        bit_rep.failures
    );
    assert!(
        bit_rep.scenarios_passed >= 38,
        "expected 8 table rows + 30 bitwise fuzz runs >= 38 scenarios, got {}",
        bit_rep.scenarios_passed
    );
}
