//! Capability-attenuated cross-plate linker & call-graph tree-shaker,
//! backed by Terrane's self-hosted `plates/cli/.trn/bootstrap/cli.wasm` (`cli/plate/linker`).
//!
//! Resolves `## Dependencies` plates (including transitive plate dependencies), verifies BLAKE3
//! Merkle hash pins on every direct and transitive edge, enforces visibility and monotonic
//! per-call-edge capability attenuation (`allow: ...`), blocks phantom direct calls to undeclared
//! transitive plates, overlays imported `.trn.v.md` contracts & `## Invariants`, and merges **only**
//! transitively reachable dependency functions, structs, and enums into a single linked `Module`.

use crate::ir::{Module, format_module};
use crate::smt::Z3Config;
use crate::spec::ast::Spec;
use crate::spec::bindings::prepare_interface_overlays;
use crate::spec::plate::PlateSummary;
use crate::spec::policy::{effects_to_mask, mask_to_effects};
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, WasmArg, parse_module, run_wasm_args,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

/// Output of linking a consumer module against its declared plate dependencies.
#[derive(Debug, Clone)]
pub struct LinkedProgram {
    /// Linked, tree-shaken `Module` ready for checking, modular Z3 proof, and Wasm emission.
    pub module: Module,
    /// Names of the consumer's own (local) functions.
    pub local_functions: BTreeSet<String>,
    /// Qualified names of imported dependency functions pulled in by tree-shaking.
    pub imported_functions: Vec<String>,
    /// Summaries (including BLAKE3 Merkle roots) of all resolved direct plates.
    pub resolved_plates: Vec<PlateSummary>,
    /// Mangled struct invariants `(Dep_<ns>__<Struct>, lowered_sexpr)` inherited from linked dependencies.
    pub inherited_invariants: Vec<(String, String)>,
}

/// Resolves all plates declared in `spec.deps`, enforces BLAKE3 pins, interface `## Bindings`
/// behavioral subtyping, and capability attenuation, and tree-shakes reachable dependency
/// functions & structs into `module` via self-hosted `cli.wasm::link_module`.
pub fn resolve_and_link(
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    resolve_and_link_with_z3(spec, module, search_roots, &Z3Config::default())
}

/// Same as [`resolve_and_link`], using an explicit [`Z3Config`] for behavioral subtyping proofs
/// on any bound `## Interface` dependencies.
pub fn resolve_and_link_with_z3(
    spec: &Spec,
    module: &Module,
    search_roots: &[PathBuf],
    z3: &Z3Config,
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    let local_functions: BTreeSet<String> =
        module.functions.iter().map(|f| f.name.clone()).collect();
    if spec.deps.is_empty() && spec.bindings.is_empty() {
        return Ok(LinkedProgram {
            module: module.clone(),
            local_functions,
            imported_functions: Vec::new(),
            resolved_plates: Vec::new(),
            inherited_invariants: Vec::new(),
        });
    }

    let mod_src = format_module(module);
    let (_unique_roots, fs_host_root, fs_host_mounts, root_count) =
        prepare_search_mounts(search_roots);
    let overlays = prepare_interface_overlays(
        spec,
        &mod_src,
        fs_host_root.clone(),
        fs_host_mounts.clone(),
        root_count,
        z3,
    )?;
    if spec.deps.is_empty() {
        return Ok(LinkedProgram {
            module: module.clone(),
            local_functions,
            imported_functions: Vec::new(),
            resolved_plates: Vec::new(),
            inherited_invariants: Vec::new(),
        });
    }
    let mut w = TlvWriter::with_capacity(mod_src.len() + 256);
    w.push_u32(root_count);
    w.push_u32_str(&mod_src);
    w.push_u32(spec.deps.len());
    for dep in &spec.deps {
        w.push_u32_str(&dep.plate);
        w.push_u32_str(dep.hash.as_deref().unwrap_or(""));
        let allow_mask = dep
            .allow
            .as_ref()
            .map_or(-1i64, |set| i64::from(effects_to_mask(set)));
        w.push_i64(allow_mask);
    }

    let cfg = RunConfig {
        fuel_limit: 10_000_000_000,
        fs_files: overlays,
        fs_host_root,
        fs_host_mounts,
        fs_read_only: true,
        fs_max_file_bytes: 4 * 1024 * 1024,
        ..RunConfig::default()
    };
    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "link_module",
        &[WasmArg::Bytes(&w.into_vec())],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| {
        vec![dep_fail(format!(
            "self-hosted cli.wasm::link_module failed: {e}"
        ))]
    })?;

    let raw = run.output_bytes.ok_or_else(|| {
        vec![dep_fail(
            "cli.wasm::link_module returned no bytes".to_owned(),
        )]
    })?;
    decode_link_response(&raw, local_functions)
}

fn prepare_search_mounts(
    search_roots: &[PathBuf],
) -> (
    Vec<PathBuf>,
    Option<PathBuf>,
    BTreeMap<String, PathBuf>,
    usize,
) {
    let mut unique: Vec<PathBuf> = Vec::new();
    for root in search_roots {
        let Ok(canon) = fs::canonicalize(root) else {
            continue;
        };
        if !unique.contains(&canon) {
            unique.push(canon);
        }
    }
    match unique.as_slice() {
        [] => (unique, None, BTreeMap::new(), 0),
        [single] => {
            let root = single.clone();
            (unique, Some(root), BTreeMap::new(), 0)
        }
        many => {
            let mut mounts = BTreeMap::new();
            for (idx, dir) in many.iter().enumerate() {
                mounts.insert(format!("r{idx}"), dir.clone());
            }
            let len = many.len();
            (unique, None, mounts, len)
        }
    }
}

fn decode_link_response(
    raw: &[u8],
    local_functions: BTreeSet<String>,
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    let mut r = TlvReader::new(raw, "cli.wasm::link_module");
    let status = r.read_u8().map_err(|e| vec![dep_fail(e.to_string())])?;
    if status != 0 {
        let err_cnt = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
        let mut errs = Vec::with_capacity(err_cnt);
        for _ in 0..err_cnt {
            let msg = r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?;
            errs.push(dep_fail(msg));
        }
        return Err(errs);
    }

    let linked_src = r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?;
    let module = parse_module(&linked_src)
        .map_err(|e| vec![dep_fail(format!("failed to parse linked module: {e}"))])?;

    let imp_cnt = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
    let mut imported_functions = Vec::with_capacity(imp_cnt);
    for _ in 0..imp_cnt {
        imported_functions.push(r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?);
    }

    let plate_cnt = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
    let mut resolved_plates = Vec::with_capacity(plate_cnt);
    for _ in 0..plate_cnt {
        let name = r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?;
        let merkle_hash = r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?;
        let has_allowlist = r.read_u8().map_err(|e| vec![dep_fail(e.to_string())])? != 0;
        let allow_raw = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
        let allow_mask = u16::try_from(allow_raw & 0xFFFF).unwrap_or(0);
        let allowed_effects = has_allowlist.then(|| {
            mask_to_effects(allow_mask)
                .into_iter()
                .map(|e| e.to_string())
                .collect()
        });
        let has_ep = r.read_u8().map_err(|e| vec![dep_fail(e.to_string())])? != 0;
        let entrypoint = if has_ep {
            Some(r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?)
        } else {
            None
        };
        let inc_cnt = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
        let mut includes = Vec::with_capacity(inc_cnt);
        for _ in 0..inc_cnt {
            includes.push(r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?);
        }
        let mem_cnt = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
        let mut members = Vec::with_capacity(mem_cnt);
        for _ in 0..mem_cnt {
            members.push(r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?);
        }
        resolved_plates.push(PlateSummary {
            name,
            merkle_hash,
            includes,
            entrypoint,
            members,
            allowed_effects,
        });
    }

    let mut inherited_invariants = Vec::new();
    if r.remaining() >= 4 {
        let inv_cnt = r.read_u32().map_err(|e| vec![dep_fail(e.to_string())])?;
        inherited_invariants.reserve(inv_cnt);
        for _ in 0..inv_cnt {
            let ty = r
                .read_u16_str()
                .map_err(|e| vec![dep_fail(e.to_string())])?;
            let expr = r.read_str().map_err(|e| vec![dep_fail(e.to_string())])?;
            inherited_invariants.push((ty, expr));
        }
    }

    Ok(LinkedProgram {
        module,
        local_functions,
        imported_functions,
        resolved_plates,
        inherited_invariants,
    })
}

fn dep_fail(message: String) -> VerifyFailure {
    VerifyFailure::new("dependencies", message)
}

/// Reads a `.trn` module file and, when it lives inside a Plate's `.trn/` folder alongside a
/// sibling `<name>.trn.v.md` spec declaring `## Dependencies`, resolves and tree-shakes those Plate
/// dependencies into a self-contained formatted Terrane module source string.
pub fn resolve_linked_trn_source(trn_path: &std::path::Path) -> Result<String, String> {
    let raw = crate::spec::read_module_source(trn_path)?;
    let (Some(trn_dir), Some(stem)) = (
        trn_path.parent(),
        trn_path.file_stem().and_then(|s| s.to_str()),
    ) else {
        return Ok(raw);
    };
    if trn_dir.file_name().and_then(|n| n.to_str()) != Some(crate::spec::TRN_DIR_NAME) {
        return Ok(raw);
    }
    let Some(spec_path) = trn_dir.parent().map(|d| d.join(format!("{stem}.trn.v.md"))) else {
        return Ok(raw);
    };
    if !spec_path.is_file() {
        return Ok(raw);
    }
    let spec_src = std::fs::read_to_string(&spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mut spec = crate::spec::parse_spec(&spec_src)
        .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;
    crate::spec::bindings::collect_ancestor_bindings(&spec_path, &mut spec.bindings);
    if spec.deps.is_empty() {
        return Ok(raw);
    }
    let mut roots = crate::spec::test_runner::infer_plate_search_roots(&spec_path, &[]);
    if roots.is_empty() {
        roots.push(PathBuf::from("plates"));
    }
    let module = crate::wasm::parse_module(&raw)
        .map_err(|e| format!("failed to parse '{}': {e}", trn_path.display()))?;
    let linked = resolve_and_link(&spec, &module, &roots).map_err(|fails| {
        let msgs: Vec<String> = fails.into_iter().map(|f| f.message).collect();
        format!(
            "dependency linking failed for '{}': {}",
            trn_path.display(),
            msgs.join("; ")
        )
    })?;
    Ok(format_module(&linked.module))
}
