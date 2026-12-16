//! Executable Plates & convention entrypoints (`main.trn.md` / `## Entrypoint`).
//!
//! Promotes standalone Plates from library bundles to capability-confined runnable
//! WebAssembly & Cranelift AOT executables whose runtime sandbox is derived directly
//! from `_plate.trn.md` `## Permissions` and `## Limits`.

use crate::ir::{Module, Type};
use crate::spec::ast::{Budget, CapabilityPolicy};
use crate::spec::linker::resolve_and_link;
use crate::spec::plate::{
    MAIN_FUNCTION_NAME, MAIN_SPEC_FILENAME, PLATE_FILENAME, PlateEntrypoint, TRN_DIR_NAME,
    load_plate,
};
use crate::spec::policy::{effects_to_mask, mask_to_effects, pack_cap_flags};
use crate::wasm::{
    RunConfig, TypedVal, check_module_caps_self_hosted, check_module_self_hosted,
    emit_wasm_with_exports, run_wasm_typed,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const ALL_CORE_CAPS_MASK: u16 = 511;
const DEFAULT_RUN_FUEL: u64 = 1_000_000;

/// Compiled, linked, capability-checked executable Plate ready to write or run.
#[derive(Debug, Clone)]
pub struct PlateBuildResult {
    /// Plate namespace (e.g. `greeter`).
    pub plate: String,
    /// Plate root directory on disk.
    pub plate_dir: PathBuf,
    /// Resolved executable entrypoint (`<module>::<function>`).
    pub entrypoint: PlateEntrypoint,
    /// Deterministic BLAKE3 Merkle root of the Plate.
    pub merkle_hash: String,
    /// Human-readable allowed capabilities (`None` if unconstrained).
    pub allowed_effects: Option<Vec<String>>,
    /// Runtime capability allowlist bitmask enforced by Wasmtime (`None` if unconstrained).
    pub allowed_effects_mask: Option<u16>,
    /// Effective resource budget ceiling (tightened by `_plate.trn.md`).
    pub budget: Budget,
    /// Linked, tree-shaken IR module for typed execution marshalling.
    pub module: Module,
    /// Validated, export-filtered `.wasm` binary bytes.
    pub wasm_bytes: Vec<u8>,
}

/// Execution result returned by [`run_executable_plate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateExecResult {
    /// Executed Plate namespace.
    pub plate: String,
    /// Executed entrypoint (`<module>::<function>`).
    pub entrypoint: String,
    /// Plate BLAKE3 Merkle root.
    pub merkle_hash: String,
    /// Effective runtime sandbox capabilities (`None` if unconstrained).
    pub allowed_effects: Option<Vec<String>>,
    /// Compiled `.wasm` binary size in bytes.
    pub wasm_bytes: usize,
    /// Typed return value decoded from the entrypoint.
    pub return_value: TypedVal,
    /// Process-style exit code (`0` on success, non-zero on non-zero int or `false`).
    pub exit_code: i32,
    /// Captured `io.write_bytes` stdout stream.
    pub stdout: String,
    /// UTF-8 lossy text when the entrypoint returns `bytes`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_text: Option<String>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
    /// Guest linear-memory arena bytes allocated.
    pub arena_bytes_used: u32,
    /// Captured `io.write_i64` outputs.
    pub io_log: Vec<i64>,
}

/// Computes the default output path for `terrane build` inside `<plate_dir>/.trn/build/`.
#[must_use]
pub fn default_build_output_path(built: &PlateBuildResult, aot: bool) -> PathBuf {
    let leaf = built
        .plate
        .rsplit('/')
        .next()
        .unwrap_or(built.plate.as_str());
    let ext = if aot { "cwasm" } else { "wasm" };
    built
        .plate_dir
        .join(TRN_DIR_NAME)
        .join("build")
        .join(format!("{leaf}.{ext}"))
}

/// Builds, links, capability-checks, and emits a validated `.wasm` binary for an executable Plate.
pub fn build_executable_plate(
    plate_name: &str,
    plates_root: &Path,
    search_roots: &[PathBuf],
    fn_override: Option<&str>,
) -> Result<PlateBuildResult, String> {
    let plate = load_plate(plate_name, plates_root)?;
    let mut entrypoint = plate.entrypoint.clone().ok_or_else(|| {
        format!(
            "plate '{}' is not executable: add '{}' exporting '{}' or declare '## Entrypoint' in '{}'",
            plate.name, MAIN_SPEC_FILENAME, MAIN_FUNCTION_NAME, PLATE_FILENAME
        )
    })?;
    if let Some(fn_name) = fn_override {
        fn_name.clone_into(&mut entrypoint.function);
    }

    let member = plate.members.get(&entrypoint.module).ok_or_else(|| {
        format!(
            "plate '{}' missing entrypoint module '{}'",
            plate.name, entrypoint.module
        )
    })?;
    if !member
        .spec
        .exports
        .iter()
        .any(|e| e.name == entrypoint.function)
    {
        return Err(format!(
            "entrypoint function '{}' is not exported by '{}'",
            entrypoint.function,
            member.spec_path.display()
        ));
    }

    let mut effective_roots = Vec::with_capacity(search_roots.len() + 1);
    effective_roots.push(plates_root.to_path_buf());
    for r in search_roots {
        if !effective_roots.contains(r) {
            effective_roots.push(r.clone());
        }
    }

    let linked_module = if member.spec.deps.is_empty() {
        member.module.clone()
    } else {
        resolve_and_link(&member.spec, &member.module, &effective_roots)
            .map_err(|errs| {
                let msgs: Vec<String> = errs.into_iter().map(|e| e.message).collect();
                format!("dependency linking failed:\n  {}", msgs.join("\n  "))
            })?
            .module
    };

    enforce_effective_caps(&member.spec.capabilities, &linked_module)?;

    let check = check_module_self_hosted(&linked_module)
        .map_err(|e| format!("self-hosted ir_checker.wasm failed: {e}"))?;
    if !check.ok {
        let msgs: Vec<String> = check
            .diagnostics
            .iter()
            .map(|d| format!("{:?}: {}", d.code, d.message))
            .collect();
        return Err(format!(
            "static check failed for executable plate '{}':\n  {}",
            plate.name,
            msgs.join("\n  ")
        ));
    }

    let public_exports: BTreeSet<String> =
        member.spec.exports.iter().map(|e| e.name.clone()).collect();
    let wasm_bytes = emit_wasm_with_exports(&linked_module, Some(&public_exports))
        .map_err(|e| format!("Wasm emission failed: {e}"))?;

    if let Some(max_wasm) = member.spec.budget.max_wasm_bytes
        && wasm_bytes.len() > max_wasm
    {
        return Err(format!(
            "compiled Wasm size ({} B) exceeds Plate/spec limit ({max_wasm} B)",
            wasm_bytes.len()
        ));
    }

    let (allowed_effects, allowed_effects_mask) =
        compute_runtime_sandbox(&member.spec.capabilities);

    Ok(PlateBuildResult {
        plate: plate.name,
        plate_dir: plate.plate_dir,
        entrypoint,
        merkle_hash: plate.merkle_hash,
        allowed_effects,
        allowed_effects_mask,
        budget: member.spec.budget.clone(),
        module: linked_module,
        wasm_bytes,
    })
}

/// Executes a built executable Plate inside its `_plate.trn.md`-derived Wasmtime sandbox.
pub fn run_executable_plate(
    built: &PlateBuildResult,
    raw_args: &[String],
    seed: u64,
    fuel_override: Option<u64>,
) -> Result<PlateExecResult, String> {
    let base_cfg = RunConfig {
        seed,
        fuel_limit: fuel_override.unwrap_or(DEFAULT_RUN_FUEL),
        ..RunConfig::default()
    };
    run_executable_plate_with_config(built, raw_args, &base_cfg)
}

/// Executes a built executable Plate using caller-supplied host capability configuration
/// (such as confined `fs_host_root` / `fs_read_only`), still bounded strictly by the Plate's
/// `_plate.trn.md` permissions, fuel, and arena ceilings.
pub fn run_executable_plate_with_config(
    built: &PlateBuildResult,
    raw_args: &[String],
    base_cfg: &RunConfig,
) -> Result<PlateExecResult, String> {
    let ir_fn = built
        .module
        .functions
        .iter()
        .find(|f| f.name == built.entrypoint.function)
        .ok_or_else(|| {
            format!(
                "entrypoint function '{}' missing from compiled module",
                built.entrypoint.function
            )
        })?;
    let typed_args = parse_entrypoint_args(&ir_fn.params, raw_args)?;

    let fuel_limit = built
        .budget
        .max_fuel
        .map_or(base_cfg.fuel_limit, |cap| base_cfg.fuel_limit.min(cap));

    let run_cfg = RunConfig {
        fuel_limit,
        allowed_effects_mask: built.allowed_effects_mask,
        ..base_cfg.clone()
    };

    let res = run_wasm_typed(
        &built.wasm_bytes,
        &built.module,
        &built.entrypoint.function,
        &typed_args,
        &run_cfg,
    )
    .map_err(|e| format!("execution failed: {e}"))?;

    if let Some(max_arena) = built.budget.max_arena_bytes
        && res.arena_bytes_used > max_arena
    {
        return Err(format!(
            "runtime arena usage ({} B) exceeded Plate/spec limit ({max_arena} B)",
            res.arena_bytes_used
        ));
    }

    let (exit_code, output_text) = interpret_return_val(&res.return_val);
    Ok(PlateExecResult {
        plate: built.plate.clone(),
        entrypoint: built.entrypoint.to_string(),
        merkle_hash: built.merkle_hash.clone(),
        allowed_effects: built.allowed_effects.clone(),
        wasm_bytes: built.wasm_bytes.len(),
        return_value: res.return_val,
        exit_code,
        stdout: res.stdout,
        output_text,
        fuel_consumed: res.fuel_consumed,
        arena_bytes_used: res.arena_bytes_used,
        io_log: res.io_log,
    })
}

fn enforce_effective_caps(policy: &CapabilityPolicy, module: &Module) -> Result<(), String> {
    let cap_flags = pack_cap_flags(policy);
    for func in &module.functions {
        let fn_mask = effects_to_mask(&func.effects);
        if fn_mask == 0 {
            continue;
        }
        let bad = check_module_caps_self_hosted(cap_flags, fn_mask)
            .map_err(|e| format!("self-hosted plate_linker.wasm cap check failed: {e}"))?;
        if let Some(eff) = mask_to_effects(bad).into_iter().next() {
            return Err(format!(
                "plate permissions deny capability '{eff}' used by '{}'",
                func.name
            ));
        }
    }
    Ok(())
}

fn compute_runtime_sandbox(policy: &CapabilityPolicy) -> (Option<Vec<String>>, Option<u16>) {
    let deny_mask = effects_to_mask(&policy.deny);
    if policy.has_allowlist {
        let mask = effects_to_mask(&policy.allow) & !deny_mask;
        let names = mask_to_effects(mask)
            .into_iter()
            .map(|e| e.to_string())
            .collect();
        (Some(names), Some(mask))
    } else if deny_mask != 0 {
        let mask = ALL_CORE_CAPS_MASK & !deny_mask;
        let names = mask_to_effects(mask)
            .into_iter()
            .map(|e| e.to_string())
            .collect();
        (Some(names), Some(mask))
    } else {
        (None, None)
    }
}

fn parse_entrypoint_args(
    params: &[crate::ir::Param],
    raw_args: &[String],
) -> Result<Vec<TypedVal>, String> {
    if params.is_empty() {
        if !raw_args.is_empty() {
            return Err(format!(
                "entrypoint takes 0 arguments, but {} argument(s) were supplied",
                raw_args.len()
            ));
        }
        return Ok(Vec::new());
    }
    if params.len() == 1 && params[0].ty == Type::Bytes {
        let joined = raw_args.join("\n");
        return Ok(vec![TypedVal::Bytes(joined.into_bytes())]);
    }
    if params.len() != raw_args.len() {
        return Err(format!(
            "entrypoint expects {} argument(s), got {}",
            params.len(),
            raw_args.len()
        ));
    }
    let mut out = Vec::with_capacity(params.len());
    for (p, raw) in params.iter().zip(raw_args.iter()) {
        let val =
            match p.ty {
                Type::I64 => TypedVal::I64(raw.parse::<i64>().map_err(|e| {
                    format!("invalid i64 argument '{}' for '{}': {e}", raw, p.name)
                })?),
                Type::I32 => TypedVal::I32(raw.parse::<i32>().map_err(|e| {
                    format!("invalid i32 argument '{}' for '{}': {e}", raw, p.name)
                })?),
                Type::Bool => TypedVal::Bool(raw.parse::<bool>().map_err(|e| {
                    format!("invalid bool argument '{}' for '{}': {e}", raw, p.name)
                })?),
                Type::Bytes => TypedVal::Bytes(raw.as_bytes().to_vec()),
                ref other => {
                    return Err(format!(
                        "unsupported CLI entrypoint parameter type '{other}' for '{}'",
                        p.name
                    ));
                }
            };
        out.push(val);
    }
    Ok(out)
}

fn interpret_return_val(val: &TypedVal) -> (i32, Option<String>) {
    match val {
        TypedVal::I64(0) | TypedVal::I32(0) | TypedVal::Unit | TypedVal::Bool(true) => (0, None),
        TypedVal::I64(code) => (i32::try_from(*code).unwrap_or(1).clamp(1, 255), None),
        TypedVal::I32(code) => ((*code).clamp(1, 255), None),
        TypedVal::Bool(false) => (1, None),
        TypedVal::Bytes(bytes) => (0, Some(String::from_utf8_lossy(bytes).into_owned())),
        _ => (0, None),
    }
}
