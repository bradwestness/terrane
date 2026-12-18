//! Executable Plates & convention entrypoints (`main.trn.v.md` / `## Entrypoint`).
//!
//! Promotes standalone Plates from library bundles to capability-confined runnable
//! WebAssembly & Cranelift AOT executables whose runtime sandbox is derived directly
//! from `_plate.trn.v.md` `## Permissions` and `## Limits`.

use crate::ir::{Module, Type, format_module};
use crate::spec::ast::{Budget, CapabilityPolicy};
use crate::spec::linker::resolve_and_link;
use crate::spec::parse_spec;
use crate::spec::plate::{
    MAIN_FUNCTION_NAME, MAIN_SPEC_FILENAME, PLATE_FILENAME, PlateEntrypoint, TRN_DIR_NAME,
};
use crate::spec::plate_plan::inspect_plate;
use crate::spec::policy::{check_module_capabilities_wasm, mask_to_effects, pack_cap_flags};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    BOOTSTRAP_CLI_WASM, CompileVerifyOutcome, CompileVerifyRequest, RunConfig, TypedVal, WasmArg,
    call_cli_bytes, parse_module, run_compile_verify_self_hosted, run_wasm, run_wasm_typed,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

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
    /// Effective resource budget ceiling (tightened by `_plate.trn.v.md`).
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

fn load_entrypoint_member(
    plan: &crate::spec::plate_plan::ResolvedPlatePlan,
    plates_root: &Path,
    entrypoint: &PlateEntrypoint,
) -> Result<(crate::spec::ast::Spec, Module), String> {
    let member_meta = plan
        .members
        .iter()
        .find(|m| m.namespace == entrypoint.module)
        .ok_or_else(|| {
            format!(
                "plate '{}' missing entrypoint module '{}'",
                plan.name, entrypoint.module
            )
        })?;
    let spec_path = plates_root.join(&member_meta.spec_rel);
    let mod_path = plates_root.join(&member_meta.module_rel);
    let spec_src = fs::read_to_string(&spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mut member_spec = parse_spec(&spec_src)
        .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;
    member_spec.capabilities = member_meta.capabilities.clone();
    member_spec.budget = member_meta.budget.clone();
    crate::spec::bindings::collect_ancestor_bindings(&spec_path, &mut member_spec.bindings);

    if !member_spec
        .exports
        .iter()
        .any(|e| e.name == entrypoint.function)
    {
        return Err(format!(
            "entrypoint function '{}' is not exported by '{}'",
            entrypoint.function,
            spec_path.display()
        ));
    }

    let mod_src = crate::spec::read_module_source(&mod_path)?;
    let member_module = parse_module(&mod_src)
        .map_err(|e| format!("failed to parse '{}': {e}", mod_path.display()))?;
    Ok((member_spec, member_module))
}

/// Builds, links, capability-checks, and emits a validated `.wasm` binary for an executable Plate.
pub fn build_executable_plate(
    plate_name: &str,
    plates_root: &Path,
    search_roots: &[PathBuf],
    fn_override: Option<&str>,
) -> Result<PlateBuildResult, String> {
    build_executable_plate_with_mode(plate_name, plates_root, search_roots, fn_override, true)
}

/// Builds and statically checks an executable Plate, optionally skipping Wasm emission for `--native`.
pub fn build_executable_plate_with_mode(
    plate_name: &str,
    plates_root: &Path,
    search_roots: &[PathBuf],
    fn_override: Option<&str>,
    emit_wasm: bool,
) -> Result<PlateBuildResult, String> {
    let plan = inspect_plate(plate_name, plates_root)?;
    let mut entrypoint = plan.entrypoint.clone().ok_or_else(|| {
        format!(
            "plate '{}' is not executable: add '{}' exporting '{}' or declare '## Entrypoint' in '{}'",
            plan.name, MAIN_SPEC_FILENAME, MAIN_FUNCTION_NAME, PLATE_FILENAME
        )
    })?;
    if let Some(fn_name) = fn_override {
        fn_name.clone_into(&mut entrypoint.function);
    }
    let (member_spec, member_module) = load_entrypoint_member(&plan, plates_root, &entrypoint)?;
    let mut effective_roots = Vec::with_capacity(search_roots.len() + 1);
    effective_roots.push(plates_root.to_path_buf());
    for r in search_roots {
        if !effective_roots.contains(r) {
            effective_roots.push(r.clone());
        }
    }
    let (linked_module, wasm_bytes) = compile_plate_member_mode(
        &plan.name,
        &member_spec,
        &member_module,
        &effective_roots,
        emit_wasm,
    )?;

    if let Some(max_wasm) = member_spec.budget.max_wasm_bytes
        && wasm_bytes.len() > max_wasm
    {
        return Err(format!(
            "compiled Wasm size ({} B) exceeds Plate/spec limit ({max_wasm} B)",
            wasm_bytes.len()
        ));
    }

    let (allowed_effects, allowed_effects_mask) =
        compute_runtime_sandbox_self_hosted(&member_spec.capabilities)?;
    let plate_dir = if plan.is_root {
        plates_root.to_path_buf()
    } else {
        plates_root.join(&plan.name)
    };

    Ok(PlateBuildResult {
        plate: plan.name,
        plate_dir,
        entrypoint,
        merkle_hash: plan.merkle_hash,
        allowed_effects,
        allowed_effects_mask,
        budget: member_spec.budget,
        module: linked_module,
        wasm_bytes,
    })
}

/// Executes a built executable Plate inside its `_plate.trn.v.md`-derived Wasmtime sandbox.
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
/// `_plate.trn.v.md` permissions, fuel, and arena ceilings.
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

pub(crate) fn compile_plate_member(
    plate_name: &str,
    member_spec: &crate::spec::ast::Spec,
    member_module: &Module,
    search_roots: &[PathBuf],
) -> Result<(Module, Vec<u8>), String> {
    compile_plate_member_mode(plate_name, member_spec, member_module, search_roots, true)
}

fn compile_plate_member_mode(
    plate_name: &str,
    member_spec: &crate::spec::ast::Spec,
    member_module: &Module,
    search_roots: &[PathBuf],
    emit_wasm: bool,
) -> Result<(Module, Vec<u8>), String> {
    let linked_module = if member_spec.deps.is_empty() {
        member_module.clone()
    } else {
        resolve_and_link(member_spec, member_module, search_roots)
            .map_err(|errs| {
                let msgs: Vec<String> = errs.into_iter().map(|e| e.message).collect();
                format!("dependency linking failed:\n  {}", msgs.join("\n  "))
            })?
            .module
    };
    enforce_effective_caps(&member_spec.capabilities, &linked_module)?;
    let public_exports: BTreeSet<String> =
        member_spec.exports.iter().map(|e| e.name.clone()).collect();
    let formatted_src = format_module(&linked_module);
    let mut req = CompileVerifyRequest::new(&linked_module.name, &formatted_src);
    req.do_emit = emit_wasm;
    req.filter_exports = Some(&public_exports);
    let built_out = run_compile_verify_self_hosted(&req)
        .map_err(|e| format!("self-hosted cli.wasm build failed: {e}"))?;
    if built_out.outcome == CompileVerifyOutcome::CheckFailed {
        let msgs: Vec<String> = built_out
            .check
            .diagnostics
            .iter()
            .map(|d| format!("{:?}: {}", d.code, d.message))
            .collect();
        return Err(format!(
            "static check failed for plate '{plate_name}':\n  {}",
            msgs.join("\n  ")
        ));
    }
    Ok((linked_module, built_out.wasm_bytes))
}

pub(crate) fn enforce_effective_caps(
    policy: &CapabilityPolicy,
    module: &Module,
) -> Result<(), String> {
    let msgs = check_module_capabilities_wasm(policy, module, 1)?;
    if let Some(first) = msgs.into_iter().next() {
        return Err(first);
    }
    Ok(())
}

pub(crate) fn compute_runtime_sandbox_self_hosted(
    policy: &CapabilityPolicy,
) -> Result<(Option<Vec<String>>, Option<u16>), String> {
    let cap_flags = pack_cap_flags(policy);
    let run = run_wasm(
        BOOTSTRAP_CLI_WASM,
        "compute_runtime_sandbox_mask",
        &[cap_flags],
        &RunConfig::default(),
    )
    .map_err(|e| format!("self-hosted cli.wasm::compute_runtime_sandbox_mask failed: {e}"))?;
    let raw = run
        .return_value
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(-1);
    if raw < 0 {
        return Ok((None, None));
    }
    let mask = u16::try_from(raw).unwrap_or(0);
    let names = mask_to_effects(mask)
        .into_iter()
        .map(|e| e.to_string())
        .collect();
    Ok((Some(names), Some(mask)))
}

fn parse_entrypoint_args(
    params: &[crate::ir::Param],
    raw_args: &[String],
) -> Result<Vec<TypedVal>, String> {
    let mut w = TlvWriter::with_capacity(128);
    w.push_u32(params.len());
    for p in params {
        w.push_u32_str(&p.name);
        let tag = match p.ty {
            Type::I64 => 1u8,
            Type::I32 => 2,
            Type::Bool => 3,
            Type::Bytes => 4,
            _ => 0,
        };
        w.push_u8(tag);
        w.push_u32_str(&p.ty.to_string());
    }
    w.push_u32(raw_args.len());
    for a in raw_args {
        w.push_u32_str(a);
    }
    let raw = call_cli_bytes(
        "parse_entrypoint_args",
        &[WasmArg::Bytes(&w.into_vec())],
        50_000_000,
    )
    .map_err(|e| format!("cli.wasm::parse_entrypoint_args failed: {e}"))?;
    let Some((&status, rest)) = raw.split_first() else {
        return Err("cli.wasm::parse_entrypoint_args returned empty response".to_owned());
    };
    if status != 0 {
        return Err(String::from_utf8_lossy(rest).into_owned());
    }
    let mut r = TlvReader::new(rest, "parse_entrypoint_args");
    let e = |err: crate::wasm::RuntimeError| err.to_string();
    let cnt = r.read_u32().map_err(e)?;
    let mut out = Vec::with_capacity(cnt);
    for _ in 0..cnt {
        let v = match r.read_u8().map_err(e)? {
            1 => TypedVal::I64(r.read_i64().map_err(e)?),
            2 => TypedVal::I32(i32::try_from(r.read_i64().map_err(e)?).unwrap_or(0)),
            3 => TypedVal::Bool(r.read_u8().map_err(e)? != 0),
            4 => TypedVal::Bytes(r.read_bytes().map_err(e)?),
            t => return Err(format!("unsupported entrypoint arg tag {t}")),
        };
        out.push(v);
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
