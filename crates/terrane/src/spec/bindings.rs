//! Thin Wasmtime host bridge over Terrane's whole-pipeline self-hosted compile-time DI
//! (`## Interface` + `## Bindings`) resolver and behavioral-subtyping verifier
//! (`cli.wasm::resolve_interface_bindings`, `plates/cli/verify/bindings.trn`).

use crate::smt::Z3Config;
use crate::spec::ast::Spec;
use crate::spec::plate::{PLATE_FILENAME, parse_plate_manifest};
use crate::spec::verify::VerifyFailure;
use crate::wasm::seed_override::{
    PASS_CHECKER, PASS_LEXER, PASS_PARSER, PASS_SPEC_VERIFY, PASS_VCGEN, active_seed,
};
use crate::wasm::self_host_orch::CLI_VERIFY_CAP_MASK;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, run_wasm_args};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Resolves all `## Interface` dependencies transitively reachable from `spec`, proves behavioral
/// subtyping (capabilities, signatures, Z3 contracts), and synthesizes read-only VFS overlays for
/// `cli.wasm::link_module` via a single self-hosted `cli.wasm::resolve_interface_bindings` call.
pub(crate) fn prepare_interface_overlays(
    spec: &Spec,
    consumer_src: &str,
    fs_host_root: Option<PathBuf>,
    fs_host_mounts: BTreeMap<String, PathBuf>,
    root_count: usize,
    z3: &Z3Config,
) -> Result<BTreeMap<String, Vec<u8>>, Vec<VerifyFailure>> {
    let mut w = TlvWriter::with_capacity(consumer_src.len() + 256);
    w.push_u32(root_count);
    w.push_u32_str(consumer_src);
    w.push_u32(spec.deps.len());
    for d in &spec.deps {
        w.push_u32_str(&d.plate);
    }
    w.push_u32(spec.bindings.len());
    for (iface, target) in &spec.bindings {
        w.push_u32_str(iface);
        w.push_u32_str(target);
    }

    let mut fs_files = BTreeMap::new();
    for (vfs_key, pass) in [
        ("seed/sexpr_lexer.wasm", PASS_LEXER),
        ("seed/sexpr_parser.wasm", PASS_PARSER),
        ("seed/ir_checker.wasm", PASS_CHECKER),
        ("seed/spec_verify.wasm", PASS_SPEC_VERIFY),
        ("seed/smt_vcgen.wasm", PASS_VCGEN),
    ] {
        fs_files.insert(vfs_key.to_owned(), active_seed(pass).into_owned());
    }

    let cfg = RunConfig {
        fuel_limit: 10_000_000_000,
        fs_files,
        fs_host_root,
        fs_host_mounts,
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(CLI_VERIFY_CAP_MASK),
        smt_z3_binary: z3.binary.clone(),
        smt_use_cache: z3.use_cache,
        smt_timeout_ms: z3.timeout_ms,
        smt_offline: false,
        ..RunConfig::default()
    };

    let raw = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "resolve_interface_bindings",
        &[WasmArg::Bytes(&w.into_vec())],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| {
        vec![VerifyFailure::new(
            "dependencies",
            format!("self-hosted cli.wasm::resolve_interface_bindings failed: {e}"),
        )]
    })?
    .output_bytes
    .ok_or_else(|| {
        vec![VerifyFailure::new(
            "dependencies",
            "cli.wasm::resolve_interface_bindings returned no bytes",
        )]
    })?;

    decode_binding_response(&raw)
}

fn decode_binding_response(raw: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, Vec<VerifyFailure>> {
    let mut r = TlvReader::new(raw, "resolve_interface_bindings");
    let map_e = |e| vec![VerifyFailure::new("dependencies", format!("{e}"))];
    let status = r.read_u8().map_err(map_e)?;
    if status == 0 {
        let cnt = r.read_u32().map_err(map_e)?;
        let mut overlays = BTreeMap::new();
        for _ in 0..cnt {
            let k = r.read_str().map_err(map_e)?;
            let v = r.read_bytes().map_err(map_e)?;
            overlays.insert(k, v);
        }
        return Ok(overlays);
    }
    let fcnt = r.read_u32().map_err(map_e)?;
    let mut failures = Vec::with_capacity(fcnt.min(64));
    for _ in 0..fcnt {
        let stage = r.read_str().map_err(map_e)?;
        let message = r.read_str().map_err(map_e)?;
        let wcnt = r.read_u32().map_err(map_e)?;
        let witness = if wcnt == 0 {
            None
        } else {
            let mut map = BTreeMap::new();
            for _ in 0..wcnt {
                let k = r.read_str().map_err(map_e)?;
                let v = r.read_str().map_err(map_e)?;
                map.insert(k, v);
            }
            Some(map)
        };
        failures.push(VerifyFailure {
            stage,
            message,
            witness,
        });
    }
    Err(failures)
}

/// Collects ancestor `_plate.trn.v.md` `## Bindings` (innermost first, without overwriting keys
/// already present in `out`).
pub(crate) fn collect_ancestor_bindings(spec_path: &Path, out: &mut BTreeMap<String, String>) {
    let Some(start_dir) = spec_path.parent() else {
        return;
    };
    let mut cur = Some(start_dir);
    while let Some(dir) = cur {
        let manifest_path = dir.join(PLATE_FILENAME);
        if manifest_path.is_file()
            && let Ok(raw) = fs::read_to_string(&manifest_path)
            && let Ok(m) = parse_plate_manifest(&raw)
        {
            for (k, v) in m.bindings {
                out.entry(k).or_insert(v);
            }
        }
        cur = dir.parent();
        if cur.is_some_and(|p| p.as_os_str().is_empty()) {
            break;
        }
    }
}
