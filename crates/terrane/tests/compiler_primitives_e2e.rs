//! Integration tests for byte buffers (`bytes`), bitwise ops, `break`/`continue`,
//! and the Rust ↔ Wasm linear-memory byte bridge.

use std::fs;
use std::path::PathBuf;
use terrane::smt::{Z3Config, prove_smt_bundle};
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{
    OutputKind, RunConfig, check_module_self_hosted, emit_wasm, generate_vcs_for_module,
    parse_module, run_wasm_with_bytes,
};

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn byte_scan_example_proves_with_z3_and_bridges_bytes_across_wasm() {
    let mod_src =
        fs::read_to_string(repo_file("plates/examples/.trn/byte_scan.trn")).expect("read trn");
    let spec_src = fs::read_to_string(repo_file("plates/examples/byte_scan.trn.v.md"))
        .expect("read .trn.v.md spec");

    let module = parse_module(&mod_src).expect("parse module");
    let check = check_module_self_hosted(&module).expect("check");
    assert!(check.ok, "check failed: {:?}", check.diagnostics);

    let vcs = generate_vcs_for_module(&module).expect("vcgen");
    let proof = prove_smt_bundle(&module.name, &vcs.smt_bundle, &Z3Config::default()).expect("z3");
    assert!(proof.all_proved, "proof failed: {proof:?}");

    let spec = parse_spec(&spec_src).expect("parse spec");
    let verify = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(verify.passed, "spec verify failed: {:?}", verify.failures);

    let wasm = emit_wasm(&module).expect("emit wasm");

    // 1. Test byte scanning + nested `while` + `break` + `continue` across the host byte bridge.
    let src = b"; ignored ((( comment\n(module a (fn f (ret 1))) ; trailing ((\n";
    let scan_res = run_wasm_with_bytes(
        &wasm,
        "count_parens",
        src,
        &[],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run count_parens");
    assert_eq!(scan_res.return_i64, 6);

    // 2. Test `bytes -> bytes` linear-memory round-trip with bitwise ASCII uppercasing.
    let upper_res = run_wasm_with_bytes(
        &wasm,
        "ascii_upper",
        b"terrane_v0.1!",
        &[],
        OutputKind::Bytes,
        &RunConfig::default(),
    )
    .expect("run ascii_upper");
    assert_eq!(
        upper_res.output_bytes.as_deref(),
        Some(b"TERRANE_V0.1!".as_slice())
    );
}

#[test]
fn checker_rejects_break_and_continue_outside_loops() {
    let bad = parse_module(
        "(module bad_loop
           (fn f (params) (eff) (ret i64)
             (body
               (break)
               (continue)
               (ret 0))))",
    )
    .expect("parse");
    let report = check_module_self_hosted(&bad).expect("check");
    assert!(!report.ok);
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.code.code_str() == "E0110")
            .count(),
        2
    );
}

#[test]
fn host_bridge_reads_i64_buf_output_from_wasm() {
    let m = parse_module(
        "(module pack_tokens
           (fn pack_bytes
             (params (ref src bytes))
             (eff alloc)
             (ret buf)
             (body
               (let n (len src))
               (let out (alloc n))
               (let_mut i 0)
               (while
                 (inv (and (ge i 0) (le i n)))
                 (lt i n)
                 (let b (load_u8 src i))
                 (store out i (bor (shl i 16) b))
                 (set i (add i 1)))
               (ret out))))",
    )
    .expect("parse");

    assert!(check_module_self_hosted(&m).expect("check").ok);
    let vcs = generate_vcs_for_module(&m).expect("vcgen");
    assert!(
        prove_smt_bundle(&m.name, &vcs.smt_bundle, &Z3Config::default())
            .expect("z3")
            .all_proved
    );

    let wasm = emit_wasm(&m).expect("emit");
    let res = run_wasm_with_bytes(
        &wasm,
        "pack_bytes",
        b"ABC",
        &[],
        OutputKind::I64Buf,
        &RunConfig::default(),
    )
    .expect("run pack_bytes");
    assert_eq!(
        res.output_i64s,
        Some(vec![0x41, (1 << 16) | 0x42, (2 << 16) | 0x43])
    );
}
