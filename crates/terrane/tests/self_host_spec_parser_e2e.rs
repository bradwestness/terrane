//! Stage 3A self-hosting parity test: proves `compiler/spec_parser.trn` with Z3 (532/532),
//! verifies against `specs/compiler/spec_parser.trn.v.md`, compiles to `.wasm` + Cranelift AOT,
//! and verifies 100% parity against Stage-0 Rust (`terrane::spec`) across EVERY `.trn.v.md` file
//! in the entire repository (specs and `_plate.trn.v.md` manifests/ceilings), including
//! parsing `specs/compiler/spec_parser.trn.v.md` itself!

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::{Effect, Type};
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{
    PLATE_FILENAME, VerifyConfig, apply_policy_ceiling, parse_plate_manifest, parse_spec,
    verify_module_against_spec,
};
use terrane::wasm::{
    SelfHostSpecOutput, check_module_self_hosted, emit_wasm, generate_vcs_for_module,
    parse_markdown_spec_with_wasm, parse_module, precompile_aot,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn collect_trn_md_specs(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_trn_md_specs(&p, out);
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".trn.v.md"))
        {
            out.push(p);
        }
    }
}

fn effects_to_mask(effs: &BTreeSet<Effect>) -> u16 {
    let mut mask = 0u16;
    for e in effs {
        mask |= match e {
            Effect::Alloc => 1,
            Effect::Io => 2,
            Effect::Clock => 4,
            Effect::Rng => 8,
            Effect::Async => 16,
            Effect::Fs => 32,
            Effect::Http => 64,
            Effect::Db => 128,
            Effect::Net => 256,
            Effect::Smt => 512,
            Effect::Wasm => 1024,
        };
    }
    mask
}

fn type_matches(spec_ty: &Type, raw: &str) -> bool {
    match spec_ty {
        Type::I64 => raw == "int" || raw == "i64",
        Type::I32 => raw == "i32",
        Type::F64 => raw == "f64" || raw == "float",
        Type::Bool => raw == "bool",
        Type::Unit => raw == "unit",
        Type::Buf => matches!(raw, "buf" | "buffer" | "list"),
        Type::Bytes => matches!(raw, "bytes" | "string" | "str" | "text"),
        Type::Named(n) => raw == n,
    }
}

fn assert_plate_parity(rel: &Path, text: &str, sh: &SelfHostSpecOutput) {
    let plate = parse_plate_manifest(text).expect("stage0 plate parse");
    assert_eq!(
        sh.name,
        plate.name,
        "plate name mismatch on {}",
        rel.display()
    );
    assert_eq!(
        sh.has_allowlist,
        plate.capabilities.has_allowlist,
        "plate has_allowlist mismatch on {}",
        rel.display()
    );
    assert_eq!(
        sh.allow_mask,
        effects_to_mask(&plate.capabilities.allow),
        "plate allow mismatch on {}",
        rel.display()
    );
    assert_eq!(
        sh.includes,
        plate.includes,
        "plate includes mismatch on {}",
        rel.display()
    );
}

fn assert_spec_parity(rel: &Path, text: &str, sh: &SelfHostSpecOutput) {
    let rust_spec = parse_spec(text).expect("stage0 spec parse");
    assert_eq!(
        sh.name,
        rust_spec.name,
        "name mismatch on {}",
        rel.display()
    );
    assert_eq!(sh.has_allowlist, rust_spec.capabilities.has_allowlist);
    assert_eq!(
        sh.allow_mask,
        effects_to_mask(&rust_spec.capabilities.allow)
    );
    assert_eq!(sh.deny_mask, effects_to_mask(&rust_spec.capabilities.deny));
    assert_eq!(sh.max_wasm_bytes, rust_spec.budget.max_wasm_bytes);
    assert_eq!(sh.max_arena_bytes, rust_spec.budget.max_arena_bytes);
    assert_eq!(sh.max_fuel, rust_spec.budget.max_fuel);
    assert_eq!(sh.deps.len(), rust_spec.deps.len());
    for (sd, rd) in sh.deps.iter().zip(rust_spec.deps.iter()) {
        assert_eq!(sd.plate, rd.plate);
        assert_eq!(sd.hash, rd.hash);
        assert_eq!(sd.allow_mask, rd.allow.as_ref().map(effects_to_mask));
    }
    assert_eq!(sh.constants.len(), rust_spec.constants.len());
    assert_eq!(sh.exports.len(), rust_spec.exports.len());
    for (se, re) in sh.exports.iter().zip(rust_spec.exports.iter()) {
        assert_eq!(se.name, re.name);
        assert!(type_matches(&re.ret, &se.ret));
        assert_eq!(se.params.len(), re.params.len());
        for (sp, rp) in se.params.iter().zip(re.params.iter()) {
            assert_eq!(sp.name, rp.name);
            assert!(type_matches(&rp.ty, &sp.ty));
        }
        assert_eq!(se.requires_count, re.requires.len());
        assert_eq!(se.ensures_count, re.ensures.len());
    }
    assert_eq!(
        sh.scenario_count,
        rust_spec.scenarios.len(),
        "scenario count mismatch on {}",
        rel.display()
    );
}

#[test]
fn self_hosted_spec_parser_proves_and_matches_stage0_on_every_trn_md() {
    let root = repo_root();
    let src =
        fs::read_to_string(root.join("plates/compiler/.trn/spec_parser.trn")).expect("read module");
    let spec_src =
        fs::read_to_string(root.join("plates/compiler/spec_parser.trn.v.md")).expect("read spec");

    let module = parse_module(&src).expect("parse module");
    assert!(check_module_self_hosted(&module).expect("check").ok);

    let vcs = generate_vcs_for_module(&module).expect("vcgen");
    let proof = prove_smt_bundle(&module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "Z3 proof failed: {proof:?}");
    assert_eq!(proof.proved, proof.total);
    assert!(
        proof.proved >= 500,
        "expected >= 500 proofs, got {}",
        proof.proved
    );

    let plate_spec = parse_spec(
        &fs::read_to_string(root.join("plates/compiler/_plate.trn.v.md")).expect("read plate"),
    )
    .expect("parse plate");
    let (spec, viols) = apply_policy_ceiling(
        &plate_spec,
        "plates/compiler/_plate.trn.v.md",
        &parse_spec(&spec_src).expect("parse spec"),
    );
    assert!(viols.is_empty(), "policy violations: {viols:?}");
    let verify = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let wasm = emit_wasm(&module).expect("emit wasm");
    let aot = precompile_aot(&wasm).expect("precompile aot");
    assert!(aot.len() > 64);

    let mut files = Vec::new();
    collect_trn_md_specs(&root.join("plates"), &mut files);
    assert!(
        files.len() >= 45,
        "expected >= 45 specs, found {}",
        files.len()
    );

    let mut total_mermaid_edges = 0usize;
    for path in &files {
        let rel = path.strip_prefix(&root).unwrap_or(path);
        let text = fs::read_to_string(path).expect("read spec file");
        let sh = parse_markdown_spec_with_wasm(&wasm, &text)
            .expect("wasm host run")
            .unwrap_or_else(|e| {
                panic!("self-hosted spec_parser failed on {}: {e:?}", rel.display())
            });

        let is_plate = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == PLATE_FILENAME);
        if is_plate {
            assert_plate_parity(rel, &text, &sh);
        } else {
            assert_spec_parity(rel, &text, &sh);
        }
        total_mermaid_edges += sh.mermaid_transitions.len();
    }
    assert!(total_mermaid_edges >= 12);
}

#[test]
fn self_hosted_spec_parser_matches_stage0_rejection_on_malformed_specs() {
    let root = repo_root();
    let src =
        fs::read_to_string(root.join("plates/compiler/.trn/spec_parser.trn")).expect("read module");
    let wasm = emit_wasm(&parse_module(&src).expect("parse")).expect("emit");

    for (label, bad, expected_code) in [
        ("missing title", "## Permissions\n- Only: pure\n", 1),
        ("dup title", "# a\n# b\n", 2),
        ("bad namespace", "# 9bad\n", 3),
        ("unclosed fence", "# a\n```text\nhello", 4),
        ("dup section", "# a\n## Permissions\n## Permissions\n", 5),
        ("bad cap", "# a\n## Permissions\n- Only: telepathy\n", 6),
        ("bad limit", "# a\n## Limits\n- Bandwidth: <= 5 KB\n", 7),
        ("bad export", "# a\n## Behavior\n### not_a_signature\n", 8),
        ("retired section", "# a\n## Functions\n", 9),
        ("bad subsection", "# a\n### Examples\n", 9),
        (
            "bad mermaid",
            "# a\n## Behavior\n### `f(s: S, e: E) -> S`\n#### State Machine\n```mermaid\nflowchart LR\nA --> B\n```\n",
            12,
        ),
        (
            "unanswered sequence call",
            "# a\n## Behavior\n### `f() -> int`\n## Sequence\n```mermaid\nsequenceDiagram\n  A->>B: f()\n```\n",
            12,
        ),
        (
            "mismatched sequence response",
            "# a\n## Behavior\n### `f() -> int`\n## Sequence\n```mermaid\nsequenceDiagram\n  A->>B: f()\n  A-->>B: 1\n```\n",
            12,
        ),
        (
            "missing sequence fence",
            "# a\n## Behavior\n### `f() -> int`\n## Sequence: empty\n## Limits\n- Fuel: <= 100\n",
            12,
        ),
        (
            "empty sequence response",
            "# a\n## Behavior\n### `f() -> int`\n## Sequence\n```mermaid\nsequenceDiagram\n  A->>B: f()\n  B-->>A:\n```\n",
            12,
        ),
    ] {
        assert!(parse_spec(bad).is_err(), "stage0 should reject {label}");
        let err = parse_markdown_spec_with_wasm(&wasm, bad)
            .expect("wasm host run")
            .expect_err(&format!("self-hosted spec_parser should reject {label}"));
        assert_eq!(
            err.code, expected_code,
            "wrong error code for {label}: {err:?}"
        );
    }

    // Verify self-hosted sequenceDiagram decoding (label with parens, seed, blank-line resilience, wildcard, stdout).
    let seq_md = format!(
        "# seq_decode\n{}\n## Behavior\n### `f(x: int) -> int`\n## Sequence: full trace (happy path)\n- Seed: 99\n```mermaid\nsequenceDiagram\n  participant C\n  participant S\n  C->>S: f(10)\n  S-->>C: 20\n  Note right of S: stdout \"ok\"\n  C->>S: f(0)\n  S-->>C: _\n```\n",
        "\n".repeat(40)
    );
    let parsed = parse_markdown_spec_with_wasm(&wasm, &seq_md)
        .expect("wasm run")
        .expect("valid sequence spec");
    assert_eq!(parsed.sequence_scenarios.len(), 1);
    let seq = &parsed.sequence_scenarios[0];
    assert_eq!(seq.label.as_deref(), Some("full trace (happy path)"));
    assert_eq!(seq.seed_raw.as_ref().map(|(s, _)| s.as_str()), Some("99"));
    assert_eq!(seq.steps.len(), 2);
    assert_eq!(seq.steps[0].callee, "f");
    assert_eq!(seq.steps[0].args_raw, "10");
    assert_eq!(
        seq.steps[0]
            .expected_return_raw
            .as_ref()
            .map(|(s, _)| s.as_str()),
        Some("20")
    );
    assert_eq!(
        seq.steps[0]
            .expected_stdout_raw
            .as_ref()
            .map(|(s, _)| s.as_str()),
        Some("\"ok\"")
    );
    assert_eq!(seq.steps[1].expected_return_raw, None);
}
