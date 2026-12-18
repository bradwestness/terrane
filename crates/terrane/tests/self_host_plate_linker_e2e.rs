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
    BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, BOOTSTRAP_PLATE_LINKER_WASM, OutputKind,
    RunConfig, WasmArg, check_module_self_hosted, emit_wasm, generate_vcs_for_module, parse_module,
    parse_sexpr_summary_with_wasm, parse_spec_words_with_wasm, precompile_aot, run_wasm,
    run_wasm_args,
};

fn check_caps_wasm(linker: &[u8], cap_flags: i64, mask: u16) -> u16 {
    run_wasm(
        linker,
        "check_module_caps",
        &[cap_flags, i64::from(mask)],
        &RunConfig::default(),
    )
    .expect("check_module_caps")
    .return_value
    .as_deref()
    .and_then(|s| s.parse().ok())
    .expect("u16 return")
}

fn detect_cycle_wasm(linker: &[u8], node_count: usize, edges: &[(usize, usize)]) -> bool {
    let mut flat = Vec::with_capacity(edges.len() * 2);
    for &(u, v) in edges {
        flat.push(i64::try_from(u).unwrap());
        flat.push(i64::try_from(v).unwrap());
    }
    let run = run_wasm_args(
        linker,
        "detect_plate_cycle",
        &[
            WasmArg::Scalar(i64::try_from(node_count).unwrap()),
            WasmArg::I64Buf(&flat),
        ],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("detect_plate_cycle");
    run.return_i64 != 0
}

fn tree_shake_wasm(
    linker: &[u8],
    fn_count: usize,
    local_count: usize,
    eff_masks: &[u16],
    edges: &[(usize, usize, Option<u16>)],
) -> Vec<i64> {
    let effs: Vec<i64> = eff_masks.iter().map(|&m| i64::from(m)).collect();
    let mut flat = Vec::with_capacity(edges.len() * 3);
    for &(u, v, a) in edges {
        flat.push(i64::try_from(u).unwrap());
        flat.push(i64::try_from(v).unwrap());
        flat.push(a.map_or(-1, i64::from));
    }
    run_wasm_args(
        linker,
        "tree_shake_graph",
        &[
            WasmArg::Scalar(i64::try_from(fn_count).unwrap()),
            WasmArg::Scalar(i64::try_from(local_count).unwrap()),
            WasmArg::I64Buf(&effs),
            WasmArg::I64Buf(&flat),
        ],
        OutputKind::I64Buf,
        &RunConfig::default(),
    )
    .expect("tree_shake_graph")
    .output_i64s
    .expect("buf")
}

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

    let p_words = parse_spec_words_with_wasm(spec_parser_wasm, policy_md)
        .expect("wasm run policy")
        .expect("wasm parse policy");
    let c_words = parse_spec_words_with_wasm(spec_parser_wasm, child_md)
        .expect("wasm run child")
        .expect("wasm parse child");
    let words = run_wasm_args(
        plate_linker_wasm,
        "apply_policy_ceiling",
        &[WasmArg::I64Buf(&p_words), WasmArg::I64Buf(&c_words)],
        OutputKind::I64Buf,
        &RunConfig::default(),
    )
    .expect("wasm policy ceiling")
    .output_i64s
    .expect("words");
    let eff_u64 = u64::try_from(words[2]).unwrap_or(0);
    assert_eq!(
        usize::try_from(words[1]).unwrap_or(0),
        viols_rust.len(),
        "violation_count mismatch on {label}"
    );
    assert_eq!(
        (eff_u64 & 1) != 0,
        eff_rust.capabilities.has_allowlist,
        "has_allowlist mismatch on {label}"
    );
    assert_eq!(
        u16::try_from((eff_u64 >> 1) & 0xFFFF).unwrap_or(0),
        effects_to_mask(&eff_rust.capabilities.allow),
        "allow_mask mismatch on {label}"
    );
    assert_eq!(
        u16::try_from((eff_u64 >> 17) & 0xFFFF).unwrap_or(0),
        effects_to_mask(&eff_rust.capabilities.deny),
        "deny_mask mismatch on {label}"
    );
    assert_eq!(
        (words[3] >= 0).then(|| usize::try_from(words[3]).unwrap()),
        eff_rust.budget.max_wasm_bytes
    );
    assert_eq!(
        (words[4] >= 0).then(|| u32::try_from(words[4]).unwrap()),
        eff_rust.budget.max_arena_bytes
    );
    assert_eq!(
        (words[5] >= 0).then(|| u64::try_from(words[5]).unwrap()),
        eff_rust.budget.max_fuel
    );
    let opt_u32 = |i: usize| {
        words
            .get(i)
            .copied()
            .filter(|&w| w >= 0)
            .map(|w| u32::try_from(w).unwrap())
    };
    assert_eq!(opt_u32(8), eff_rust.budget.max_fn_params);
    assert_eq!(opt_u32(9), eff_rust.budget.max_fn_branches);
    assert_eq!(opt_u32(10), eff_rust.budget.max_loop_depth);
    assert_eq!(opt_u32(11), eff_rust.budget.max_fn_lines);
    assert_eq!(opt_u32(12), eff_rust.budget.max_file_lines);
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
    let core_words = parse_spec_words_with_wasm(
        &spec_parser_wasm,
        &fs::read_to_string(root.join("plates/std/core/_plate.trn.v.md")).expect("read"),
    )
    .expect("run")
    .expect("parse");
    assert_eq!(check_caps_wasm(&linker_wasm, core_words[4], 0), 0);
    assert_eq!(check_caps_wasm(&linker_wasm, core_words[4], 1), 1);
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
    assert!(!detect_cycle_wasm(&linker_wasm, 7, &std_edges));

    // Mutual include cycle `a -> b -> a` and 3-cycle `0 -> 1 -> 2 -> 0` are detected.
    assert!(detect_cycle_wasm(&linker_wasm, 2, &[(0, 1), (1, 0)]));
    assert!(detect_cycle_wasm(
        &linker_wasm,
        3,
        &[(0, 1), (1, 2), (2, 0)]
    ));

    // Tree-shaking + monotonic transitive attenuation:
    // fn 0 (local) --(allow: alloc=1)--> fn 1 (pure) --(unconstrained)--> fn 2 (alloc=1) [OK]
    // fn 3 (io=2) & fn 4 (rng=8) are unreachable and tree-shaken away.
    let ok_shake = tree_shake_wasm(
        &linker_wasm,
        5,
        1,
        &[1, 0, 1, 2, 8],
        &[(0, 1, Some(1)), (1, 2, None), (3, 4, None)],
    );
    assert_eq!(ok_shake[0], 0);
    assert_eq!(ok_shake[1], 2);
    assert_eq!(&ok_shake[4..9], &[1, 1, 1, 0, 0]);
    assert_eq!(ok_shake[2], -1);

    // Tightening edge `(0 -> 1)` to `allow: none (0)` must transitively catch `fn 2` using `alloc`!
    let bad_shake = tree_shake_wasm(
        &linker_wasm,
        5,
        1,
        &[0, 0, 1, 2, 8],
        &[(0, 1, Some(0)), (1, 2, None)],
    );
    assert_eq!(bad_shake[0], 1);
    assert_eq!(bad_shake[2], 2);
    assert_eq!(bad_shake[3], 1);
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

    let (_, ast_words) =
        parse_sexpr_summary_with_wasm(BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, src)
            .expect("wasm run")
            .expect("parse");
    let cfg = RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    };
    let callee_bytes = run_wasm_args(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "collect_module_callees",
        &[WasmArg::Bytes(src.as_bytes()), WasmArg::I64Buf(&ast_words)],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("collect_module_callees")
    .output_bytes
    .expect("bytes");
    let callees: Vec<(String, String)> = String::from_utf8(callee_bytes)
        .expect("utf8")
        .lines()
        .filter_map(|line| {
            let (f, c) = line.split_once('\t')?;
            Some((f.to_owned(), c.to_owned()))
        })
        .collect();
    assert_eq!(
        callees,
        vec![
            ("shadow_demo".to_owned(), "helper".to_owned()),
            ("shadow_demo".to_owned(), "other/mod::fallback".to_owned()),
        ]
    );

    let rw_bytes = run_wasm_args(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "rewrite_dep_module",
        &[
            WasmArg::Bytes(src.as_bytes()),
            WasmArg::I64Buf(&ast_words),
            WasmArg::Bytes(b"demo/dep"),
        ],
        OutputKind::Bytes,
        &cfg,
    )
    .expect("rewrite_dep_module")
    .output_bytes
    .expect("bytes");
    let rewritten = String::from_utf8(rw_bytes).expect("utf8");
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
