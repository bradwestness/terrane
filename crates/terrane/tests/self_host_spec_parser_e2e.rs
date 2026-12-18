//! Stage 3A self-hosting parity test: proves `compiler/spec_parser.trn` with Z3 (532/532+),
//! verifies against `plates/compiler/spec_parser.trn.v.md`, compiles to `.wasm` + Cranelift AOT,
//! and verifies bit-identical fixed-point parity and header/contract/scenario agreement across
//! EVERY `.trn.v.md` file in the entire repository (specs and `_plate.trn.v.md` manifests),
//! plus malformed-spec error-code checks and `sequenceDiagram` hydration/execution.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::Effect;
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{
    PLATE_FILENAME, VerifyConfig, apply_policy_ceiling, parse_plate_manifest, parse_spec,
    verify_module_against_spec,
};
use terrane::wasm::{
    BOOTSTRAP_SPEC_PARSER_WASM, check_module_self_hosted, emit_wasm, generate_vcs_for_module,
    parse_module, parse_spec_words_with_wasm, precompile_aot,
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

fn slice_word_span(src: &str, s: i64, e: i64) -> &str {
    let s = usize::try_from(s).unwrap_or(0);
    let e = usize::try_from(e).unwrap_or(0);
    &src[s..e]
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
        let words = parse_spec_words_with_wasm(&wasm, &text)
            .expect("wasm host run")
            .unwrap_or_else(|e| {
                panic!("self-hosted spec_parser failed on {}: {e:?}", rel.display())
            });
        let seed_words = parse_spec_words_with_wasm(BOOTSTRAP_SPEC_PARSER_WASM, &text)
            .expect("seed host run")
            .expect("seed parse");
        assert_eq!(words, seed_words, "seed drift on {}", rel.display());

        let name = slice_word_span(&text, words[2], words[3]);
        let cap_flags = u64::try_from(words[4]).unwrap_or(0);
        let has_allowlist = (cap_flags & 1) != 0;
        let allow_mask = u16::try_from((cap_flags >> 1) & 0xFFFF).unwrap_or(0);
        let deny_mask = u16::try_from((cap_flags >> 17) & 0xFFFF).unwrap_or(0);

        let is_plate = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == PLATE_FILENAME);
        if is_plate {
            let plate = parse_plate_manifest(&text).expect("plate parse");
            assert_eq!(name, plate.name, "plate name mismatch on {}", rel.display());
            assert_eq!(has_allowlist, plate.capabilities.has_allowlist);
            assert_eq!(allow_mask, effects_to_mask(&plate.capabilities.allow));
        } else {
            let hydrated = parse_spec(&text).expect("hydrated spec parse");
            assert_eq!(name, hydrated.name, "name mismatch on {}", rel.display());
            assert_eq!(has_allowlist, hydrated.capabilities.has_allowlist);
            assert_eq!(allow_mask, effects_to_mask(&hydrated.capabilities.allow));
            assert_eq!(deny_mask, effects_to_mask(&hydrated.capabilities.deny));
            assert_eq!(
                usize::try_from(words[9]).unwrap_or(0),
                hydrated.exports.len(),
                "exports count mismatch on {}",
                rel.display()
            );
            assert_eq!(
                usize::try_from(words[12]).unwrap_or(0),
                hydrated.scenario_count,
                "scenario count mismatch on {}",
                rel.display()
            );
        }
        // Count Mermaid transition records (REC_MERMAID_EDGE = 11)
        let rec_count = usize::try_from(words[8]).unwrap_or(0);
        for rec in words[16..].as_chunks::<6>().0.iter().take(rec_count) {
            if rec[0] == 11 {
                total_mermaid_edges += 1;
            }
        }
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
        let err = parse_spec_words_with_wasm(&wasm, bad)
            .expect("wasm host run")
            .expect_err(&format!("self-hosted spec_parser should reject {label}"));
        assert_eq!(
            err.code, expected_code,
            "wrong error code for {label}: {err:?}"
        );
    }

    // Verify self-hosted sequenceDiagram parsing + execution (label with parens, seed, blank-line resilience, wildcard, stdout).
    let seq_md = format!(
        "# seq_decode\n{}\n## Permissions\n- Only: io\n## Behavior\n### `f(x: int) -> int`\n## Sequence: full trace (happy path)\n- Seed: 99\n```mermaid\nsequenceDiagram\n  participant C\n  participant S\n  C->>S: f(10)\n  S-->>C: 20\n  Note right of S: stdout \"ok\"\n  C->>S: f(0)\n  S-->>C: _\n```\n",
        "\n".repeat(40)
    );
    let words = parse_spec_words_with_wasm(&wasm, &seq_md)
        .expect("wasm run")
        .expect("valid sequence spec");
    assert_eq!(words[12], 1, "expected 1 sequence scenario");
    let seq_spec = parse_spec(&seq_md).expect("hydrate sequence spec");
    assert_eq!(seq_spec.scenario_count, 1);
    let seq_module = parse_module(
        "(module seq_decode (fn f (params (val x i64)) (eff io) (ret i64) (body (if (eq x 10) (then (do (host io.write_bytes \"ok\")))) (ret (mul x 2)))))",
    )
    .expect("parse seq_module");
    let rep = verify_module_against_spec(&seq_spec, &seq_module, &VerifyConfig::default());
    assert!(rep.passed, "sequence verify failed: {:?}", rep.failures);
    assert_eq!(rep.scenarios_passed, 2);
}
