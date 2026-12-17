//! Stage 3B self-hosting parity test: proves `compiler/plate_linker.trn` with Z3 (89/89),
//! verifies against `specs/compiler/plate_linker.trn.v.md`, chains `spec_parser.wasm` ->
//! `plate_linker.wasm` across the real `specs/std/` and `specs/compiler/` policy hierarchies,
//! verifies 100% parity with Stage-0 `terrane::spec::policy::apply_policy_ceiling`, and exercises
//! cycle detection, module capability checks, and transitive capability-attenuated tree-shaking.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::Effect;
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, apply_policy_ceiling, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    apply_policy_ceiling_with_wasm, check_module_caps_with_wasm, check_module_self_hosted,
    detect_plate_cycle_with_wasm, emit_wasm, generate_vcs_for_module,
    parse_markdown_spec_with_wasm, parse_module, precompile_aot, tree_shake_graph_with_wasm,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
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

fn assert_policy_parity(
    spec_parser_wasm: &[u8],
    plate_linker_wasm: &[u8],
    policy_md: &str,
    child_md: &str,
    label: &str,
) {
    let p_rust = parse_spec(policy_md).expect("stage0 policy");
    let c_rust = parse_spec(child_md).expect("stage0 child");
    let (eff_rust, viols_rust) = apply_policy_ceiling(&p_rust, label, &c_rust);

    let p_wasm = parse_markdown_spec_with_wasm(spec_parser_wasm, policy_md)
        .expect("wasm run policy")
        .expect("wasm parse policy");
    let c_wasm = parse_markdown_spec_with_wasm(spec_parser_wasm, child_md)
        .expect("wasm run child")
        .expect("wasm parse child");
    let res =
        apply_policy_ceiling_with_wasm(plate_linker_wasm, &p_wasm.raw_words, &c_wasm.raw_words)
            .expect("wasm policy ceiling");

    assert_eq!(
        res.violation_count,
        viols_rust.len(),
        "violation_count mismatch on {label}"
    );
    assert_eq!(
        res.effective_has_allowlist, eff_rust.capabilities.has_allowlist,
        "has_allowlist mismatch on {label}"
    );
    assert_eq!(
        res.effective_allow_mask,
        effects_to_mask(&eff_rust.capabilities.allow),
        "allow_mask mismatch on {label}"
    );
    assert_eq!(
        res.effective_deny_mask,
        effects_to_mask(&eff_rust.capabilities.deny),
        "deny_mask mismatch on {label}"
    );
    assert_eq!(res.effective_max_wasm_bytes, eff_rust.budget.max_wasm_bytes);
    assert_eq!(
        res.effective_max_arena_bytes,
        eff_rust.budget.max_arena_bytes
    );
    assert_eq!(res.effective_max_fuel, eff_rust.budget.max_fuel);
    assert_eq!(res.effective_max_fn_params, eff_rust.budget.max_fn_params);
    assert_eq!(
        res.effective_max_fn_branches,
        eff_rust.budget.max_fn_branches
    );
    assert_eq!(res.effective_max_loop_depth, eff_rust.budget.max_loop_depth);
    assert_eq!(res.effective_max_fn_lines, eff_rust.budget.max_fn_lines);
    assert_eq!(res.effective_max_file_lines, eff_rust.budget.max_file_lines);
}

#[test]
fn self_hosted_plate_linker_proves_and_matches_stage0_policy_chains() {
    let root = repo_root();
    let linker_src = fs::read_to_string(root.join("plates/compiler/.trn/plate_linker.trn"))
        .expect("read plate_linker");
    let linker_spec_src = fs::read_to_string(root.join("plates/compiler/plate_linker.trn.v.md"))
        .expect("read plate_linker spec");
    let spec_parser_src = fs::read_to_string(root.join("plates/compiler/.trn/spec_parser.trn"))
        .expect("read spec_parser");

    let module = parse_module(&linker_src).expect("parse plate_linker");
    assert!(check_module_self_hosted(&module).expect("check").ok);
    let vcs = generate_vcs_for_module(&module).expect("vcgen");
    let proof = prove_smt_bundle(&module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "Z3 proof failed: {proof:?}");
    assert!(
        proof.proved >= 1510,
        "expected >= 1510 proofs, got {}",
        proof.proved
    );

    let plate_spec = parse_spec(
        &fs::read_to_string(root.join("plates/compiler/_plate.trn.v.md")).expect("read plate"),
    )
    .expect("parse plate");
    let (spec, viols) = apply_policy_ceiling(
        &plate_spec,
        "plates/compiler/_plate.trn.v.md",
        &parse_spec(&linker_spec_src).expect("parse spec"),
    );
    assert!(viols.is_empty(), "policy violations: {viols:?}");
    let verify = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let linker_wasm = emit_wasm(&module).expect("emit plate_linker");
    let aot = precompile_aot(&linker_wasm).expect("precompile aot");
    assert!(aot.len() > 64);
    let spec_parser_wasm =
        emit_wasm(&parse_module(&spec_parser_src).expect("parse")).expect("emit");

    // 1. Real policy -> child chains across `specs/compiler/` and `specs/std/`.
    for (policy_rel, child_rel) in [
        (
            "plates/compiler/_plate.trn.v.md",
            "plates/compiler/spec_parser.trn.v.md",
        ),
        (
            "plates/compiler/_plate.trn.v.md",
            "plates/compiler/plate_linker.trn.v.md",
        ),
        (
            "plates/compiler/_plate.trn.v.md",
            "plates/compiler/wasm_emit.trn.v.md",
        ),
        (
            "plates/std/_plate.trn.v.md",
            "plates/std/core/_plate.trn.v.md",
        ),
        (
            "plates/std/core/_plate.trn.v.md",
            "plates/std/core/parse.trn.v.md",
        ),
        (
            "plates/std/alloc/_plate.trn.v.md",
            "plates/std/alloc/heap.trn.v.md",
        ),
        (
            "plates/std/sim/_plate.trn.v.md",
            "plates/std/sim/world.trn.v.md",
        ),
    ] {
        let p_md = fs::read_to_string(root.join(policy_rel)).expect("read policy");
        let c_md = fs::read_to_string(root.join(child_rel)).expect("read child");
        assert_policy_parity(&spec_parser_wasm, &linker_wasm, &p_md, &c_md, child_rel);
    }

    // 2. Adversarial widening child attempting to exceed ancestor capabilities and all 3 budgets.
    let strict_policy = "# parent\n## Permissions\n- Only: `alloc`\n## Limits\n- Wasm size: <= 2 KB\n- Memory: <= 64 KB\n- Fuel: <= 5,000\n";
    let widening_child = "# child\n## Permissions\n- Only: `alloc, io, rng`\n## Limits\n- Wasm size: <= 8 KB\n- Memory: <= 128 KB\n- Fuel: <= 20,000\n";
    assert_policy_parity(
        &spec_parser_wasm,
        &linker_wasm,
        strict_policy,
        widening_child,
        "widening_child",
    );

    // 3. Direct module capability check chained from `spec_parser.wasm` header.
    let core_spec = parse_markdown_spec_with_wasm(
        &spec_parser_wasm,
        &fs::read_to_string(root.join("plates/std/core/_plate.trn.v.md")).expect("read"),
    )
    .expect("run")
    .expect("parse");
    assert_eq!(
        check_module_caps_with_wasm(&linker_wasm, core_spec.header_words[4], 0).expect("pure"),
        0
    );
    assert_eq!(
        check_module_caps_with_wasm(&linker_wasm, core_spec.header_words[4], 1).expect("alloc"),
        1
    );
}

#[test]
fn self_hosted_plate_linker_detects_cycles_and_tree_shakes_with_attenuation() {
    let root = repo_root();
    let linker_src = fs::read_to_string(root.join("plates/compiler/.trn/plate_linker.trn"))
        .expect("read plate_linker");
    let linker_wasm = emit_wasm(&parse_module(&linker_src).expect("parse")).expect("emit");

    // Real `std` meta-plate include graph (std -> core, alloc, io, time, rand, sim) is acyclic.
    let std_edges = [
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (0, 5),
        (0, 6),
        (3, 1),
        (6, 2),
        (6, 5),
    ];
    assert!(!detect_plate_cycle_with_wasm(&linker_wasm, 7, &std_edges).expect("std dag"));

    // Mutual include cycle `a -> b -> a` and 3-cycle `0 -> 1 -> 2 -> 0` are detected.
    assert!(detect_plate_cycle_with_wasm(&linker_wasm, 2, &[(0, 1), (1, 0)]).expect("2-cycle"));
    assert!(
        detect_plate_cycle_with_wasm(&linker_wasm, 3, &[(0, 1), (1, 2), (2, 0)]).expect("3-cycle")
    );

    // Tree-shaking + monotonic transitive attenuation:
    // fn 0 (local) --(allow: alloc=1)--> fn 1 (pure) --(unconstrained)--> fn 2 (alloc=1) [OK]
    // fn 3 (io=2) & fn 4 (rng=8) are unreachable and tree-shaken away.
    let ok_shake = tree_shake_graph_with_wasm(
        &linker_wasm,
        5,
        1,
        &[1, 0, 1, 2, 8],
        &[(0, 1, Some(1)), (1, 2, None), (3, 4, None)],
    )
    .expect("ok shake");
    assert_eq!(ok_shake.status, 0);
    assert_eq!(ok_shake.reachable_dep_count, 2);
    assert_eq!(ok_shake.reachable, vec![true, true, true, false, false]);
    assert_eq!(ok_shake.violating_fn, None);

    // Tightening edge `(0 -> 1)` to `allow: none (0)` must transitively catch `fn 2` using `alloc`!
    let bad_shake = tree_shake_graph_with_wasm(
        &linker_wasm,
        5,
        1,
        &[0, 0, 1, 2, 8],
        &[(0, 1, Some(0)), (1, 2, None)],
    )
    .expect("bad shake");
    assert_eq!(bad_shake.status, 1);
    assert_eq!(bad_shake.violating_fn, Some(2));
    assert_eq!(bad_shake.disallowed_cap_mask, 1);
}

#[test]
fn self_hosted_plate_linker_collects_callees_and_rewrites_consts_types_with_shadowing() {
    let src = "(module demo/dep
      (struct Box (field val i64))
      (enum Opt (variant None) (variant Some Box))
      (const K i64 42)
      (const k i64 99)
      (fn helper (params (val x i64)) (eff) (ret i64) (body (ret (add x K))))
      (fn shadow_demo
        (params (val K i64) (ref xs buf))
        (eff alloc)
        (req (forall k 0 (len xs) (ge (load xs k) 0)))
        (ens (ge result 0))
        (ret i64)
        (body
          (let b (new Box K))
          (let o (make Opt Some b))
          (match o
            (case (Some k) (ret (call helper (get k val))))
            (case None (ret (call other/mod::fallback k)))))))";

    let callees = terrane::wasm::collect_module_callees_self_hosted(src).expect("callees");
    assert_eq!(
        callees,
        vec![
            ("shadow_demo".to_owned(), "helper".to_owned()),
            ("shadow_demo".to_owned(), "other/mod::fallback".to_owned()),
        ]
    );

    let rewritten =
        terrane::wasm::rewrite_dep_module_self_hosted(src, "demo/dep").expect("rewrite");
    assert!(rewritten.contains("(struct Dep_demo_dep__Box"));
    assert!(
        rewritten
            .contains("(enum Dep_demo_dep__Opt (variant None) (variant Some Dep_demo_dep__Box))")
    );
    assert!(!rewritten.contains("(const "));
    // `helper` inlines `K -> 42`; `shadow_demo` preserves shadowed param `K`, forall `k`, and match binding `k`,
    // while inlining unshadowed `k -> 99` in the `None` arm and qualifying intra-module `helper`!
    assert!(rewritten.contains("(ret (add x 42))"));
    assert!(rewritten.contains("(let b (new Dep_demo_dep__Box K))"));
    assert!(rewritten.contains("(forall k 0 (len xs) (ge (load xs k) 0))"));
    assert!(rewritten.contains("(call demo/dep::helper (get k val))"));
    assert!(rewritten.contains("(call other/mod::fallback 99)"));
    terrane::wasm::parse_module(&rewritten).expect("rewritten module must parse cleanly");
}
