//! CLI subcommands for inspecting and verifying Terrane **Plates** (`_plate.trn.v.md`).

use crate::cli::cli_workspace::format_plate_summary_wasm;
use crate::cli::component_cmd::cmd_compose_plate;
use crate::cli::spec_cmd::default_plates_root;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::ir::{Module, format_module};
use terrane::smt::Z3Config;
use terrane::spec::{
    VerifyConfig, build_executable_plate, default_build_output_path, inspect_plate, parse_spec,
    resolve_and_link, resolve_plate_target, run_executable_plate_with_config, verify_directory,
};
use terrane::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, RunConfig, SmtMode, TypedVal, emit_component,
    parse_module, precompile_aot, precompile_aot_release, precompile_component_aot,
    run_compile_verify_self_hosted, run_wasm,
};

pub(crate) enum PlateAction {
    Inspect {
        name: String,
        plates_dir: PathBuf,
        json: bool,
    },
    Verify {
        name: String,
        plates_dir: PathBuf,
        z3: String,
        json: bool,
    },
    Compose {
        consumer: PathBuf,
        deps: Vec<String>,
        out: PathBuf,
        json: bool,
    },
}

pub(crate) fn cmd_plate(action: PlateAction) -> Result<()> {
    match action {
        PlateAction::Inspect {
            name,
            plates_dir,
            json,
        } => {
            let plan = inspect_plate(&name, &plates_dir).map_err(anyhow::Error::msg)?;
            let summary = plan.summary();
            if json {
                println!("{}", serde_json::to_string_pretty(&summary)?);
            } else {
                let effs = format_permissions(summary.allowed_effects.as_deref());
                let ep = summary.entrypoint.as_deref().unwrap_or("");
                let includes_csv = summary.includes.join(", ");
                let members_nul = plan
                    .members
                    .iter()
                    .map(|m| {
                        format!(
                            "{}  (fns={}, mod=blake3:{})",
                            m.namespace,
                            m.fn_count,
                            &m.module_hash[..12]
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\0");
                let text = format_plate_summary_wasm(
                    &summary.name,
                    &summary.merkle_hash,
                    &effs,
                    ep,
                    &includes_csv,
                    &members_nul,
                    summary.members.len(),
                )?;
                print!("{text}");
            }
            Ok(())
        }
        PlateAction::Verify {
            name,
            plates_dir,
            z3,
            json,
        } => cmd_plate_verify(&name, &plates_dir, z3, json),
        PlateAction::Compose {
            consumer,
            deps,
            out,
            json,
        } => cmd_compose_plate(&consumer, &deps, &out, json),
    }
}

fn cmd_plate_verify(name: &str, plates_dir: &Path, z3: String, json: bool) -> Result<()> {
    let plan = inspect_plate(name, plates_dir).map_err(anyhow::Error::msg)?;
    let target_dir = if plan.is_root {
        plates_dir.to_path_buf()
    } else {
        plates_dir.join(name)
    };
    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        plate_search_roots: vec![plates_dir.to_path_buf()],
        ..VerifyConfig::default()
    };
    let report = verify_directory(&target_dir, &target_dir, &cfg).map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        for entry in &report.results {
            let tag = if entry.report.passed { "OK" } else { "FAIL" };
            println!(
                "  [{tag}] {} (proofs={}/{}, scenarios={}, wasm={}B)",
                entry.report.spec,
                entry.report.obligations_proved,
                entry.report.obligations_total,
                entry.report.scenarios_passed,
                entry.report.wasm_bytes.unwrap_or(0),
            );
            for f in &entry.report.failures {
                eprintln!("       [{}] {}", f.stage, f.message);
            }
        }
        if report.passed {
            println!(
                "plate verify ok: '{}' ({}/{} modules passed, blake3:{})",
                plan.name,
                report.specs_checked,
                report.specs_checked,
                &plan.merkle_hash[..16]
            );
        } else {
            eprintln!("plate verify FAILED: '{}'", plan.name);
        }
    }
    if !report.passed {
        bail!("plate verification failed");
    }
    Ok(())
}

pub(crate) fn load_module_maybe_linked(
    file: &Path,
    spec_path: Option<&Path>,
) -> Result<(Module, Option<BTreeSet<String>>)> {
    let src =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let module = parse_module(&src).map_err(anyhow::Error::from)?;
    let Some(sp) = spec_path else {
        return Ok((module, None));
    };
    let spec_src =
        fs::read_to_string(sp).with_context(|| format!("failed to read '{}'", sp.display()))?;
    let spec = parse_spec(&spec_src)?;
    let public_exports: BTreeSet<String> = spec.exports.iter().map(|e| e.name.clone()).collect();
    if spec.deps.is_empty() {
        return Ok((module, Some(public_exports)));
    }
    let linked = resolve_and_link(&spec, &module, &VerifyConfig::default().plate_search_roots)
        .map_err(|errs| {
            let msgs: Vec<String> = errs.into_iter().map(|e| e.message).collect();
            anyhow::anyhow!("dependency linking failed:\n  {}", msgs.join("\n  "))
        })?;
    Ok((linked.module, Some(public_exports)))
}

#[allow(clippy::fn_params_excessive_bools)]
pub(crate) fn cmd_emit_linked(
    file: &Path,
    spec: Option<&Path>,
    out: &Path,
    component: bool,
    aot: bool,
    release: bool,
) -> Result<()> {
    let (module, public_exports) = load_module_maybe_linked(file, spec)?;
    let src = format_module(&module);
    let compiled = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: &module.name,
        mod_src: &src,
        do_overlay: false,
        do_prove: false,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: public_exports.as_ref(),
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: None,
    })?;
    if compiled.outcome == CompileVerifyOutcome::CheckFailed {
        bail!("cannot emit Wasm for module with static check errors");
    }
    let wasm = if component {
        emit_component(&compiled.wasm_bytes, &module)?
    } else {
        compiled.wasm_bytes
    };
    let bytes = if aot {
        if component {
            precompile_component_aot(&wasm, release)?
        } else if release {
            precompile_aot_release(&wasm)?
        } else {
            precompile_aot(&wasm)?
        }
    } else {
        wasm
    };
    fs::write(out, &bytes)
        .with_context(|| format!("failed to write output '{}'", out.display()))?;
    let kind = match (component, aot, release) {
        (true, true, true) => "WebAssembly Component AOT release (.cwasm)",
        (true, true, false) => "WebAssembly Component AOT (.cwasm)",
        (true, false, _) => "WebAssembly Component (.wasm)",
        (false, true, true) => "Cranelift AOT release (.cwasm)",
        (false, true, false) => "Cranelift AOT (.cwasm)",
        (false, false, _) => "WebAssembly (.wasm)",
    };
    println!("emitted {kind}: {} ({} bytes)", out.display(), bytes.len());
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_run_linked(
    file: &Path,
    spec: Option<&Path>,
    function: &str,
    args: &[i64],
    seed: u64,
    fuel: u64,
    release: bool,
    json: bool,
) -> Result<()> {
    let (module, public_exports) = load_module_maybe_linked(file, spec)?;
    let src = format_module(&module);
    let compiled = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: &module.name,
        mod_src: &src,
        do_overlay: false,
        do_prove: false,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: public_exports.as_ref(),
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: None,
    })?;
    if compiled.outcome == CompileVerifyOutcome::CheckFailed {
        bail!("cannot run module with static check errors");
    }
    let cfg = RunConfig {
        seed,
        fuel_limit: fuel,
        release,
        ..RunConfig::default()
    };
    let result = run_wasm(&compiled.wasm_bytes, function, args, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        if !result.stdout.is_empty() {
            print!("{}", result.stdout);
        }
        println!(
            "result={}  fuel={}  arena_bytes={}  io_log={:?}",
            result.return_value.as_deref().unwrap_or("unit"),
            result.fuel_consumed,
            result.arena_bytes_used,
            result.io_log
        );
    }
    Ok(())
}

#[derive(Serialize)]
#[allow(clippy::struct_excessive_bools)]
struct PlateBuildSummary {
    plate: String,
    entrypoint: String,
    merkle_hash: String,
    allowed_effects: Option<Vec<String>>,
    out: String,
    bytes: usize,
    component: bool,
    aot: bool,
    release: bool,
    verified: bool,
}

fn plate_search_roots(plates_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![plates_root.to_path_buf()];
    let default_root = default_plates_root();
    if !roots.contains(&default_root) {
        roots.push(default_root);
    }
    for r in VerifyConfig::default().plate_search_roots {
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    roots
}

#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
pub(crate) fn cmd_build_plate(
    target: Option<&Path>,
    out: Option<&Path>,
    component: bool,
    aot: bool,
    release: bool,
    verify: bool,
    z3: String,
    json: bool,
) -> Result<()> {
    let default_root = default_plates_root();
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_root).map_err(anyhow::Error::msg)?;
    let search_roots = plate_search_roots(&plates_root);
    let built = build_executable_plate(&plate_name, &plates_root, &search_roots, None)
        .map_err(anyhow::Error::msg)?;

    if verify {
        let cfg = VerifyConfig {
            z3: Z3Config {
                binary: z3,
                ..Z3Config::default()
            },
            plate_search_roots: search_roots,
            ..VerifyConfig::default()
        };
        let report = verify_directory(&built.plate_dir, &built.plate_dir, &cfg)
            .map_err(anyhow::Error::msg)?;
        if !report.passed {
            bail!(
                "plate verification failed before build for '{}'",
                built.plate
            );
        }
    }

    let out_path = out.map_or_else(|| default_build_output_path(&built, aot), Path::to_path_buf);
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create '{}'", parent.display()))?;
    }

    let payload_wasm = if component {
        emit_component(&built.wasm_bytes, &built.module)?
    } else {
        built.wasm_bytes.clone()
    };
    let bytes = if aot {
        if component {
            precompile_component_aot(&payload_wasm, release)?
        } else if release {
            precompile_aot_release(&payload_wasm)?
        } else {
            precompile_aot(&payload_wasm)?
        }
    } else {
        payload_wasm
    };
    fs::write(&out_path, &bytes)
        .with_context(|| format!("failed to write '{}'", out_path.display()))?;

    let summary = PlateBuildSummary {
        plate: built.plate.clone(),
        entrypoint: built.entrypoint.to_string(),
        merkle_hash: built.merkle_hash.clone(),
        allowed_effects: built.allowed_effects.clone(),
        out: out_path.display().to_string(),
        bytes: bytes.len(),
        component,
        aot,
        release,
        verified: verify,
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        let kind = match (component, aot, release) {
            (true, true, true) => ".cwasm (Component AOT release)",
            (true, true, false) => ".cwasm (Component AOT)",
            (true, false, _) => ".wasm (Component)",
            (false, true, true) => ".cwasm (AOT release)",
            (false, true, false) => ".cwasm (AOT)",
            (false, false, _) => ".wasm",
        };
        let perms = format_permissions(summary.allowed_effects.as_deref());
        println!(
            "build ok: {} ({}) -> {} ({} B {kind}, permissions={perms})",
            summary.plate, summary.entrypoint, summary.out, summary.bytes
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_run_plate(
    target: Option<&Path>,
    fn_override: Option<&str>,
    comma_args: &str,
    trailing_args: &[String],
    seed: u64,
    fuel: Option<u64>,
    json: bool,
    fs_root: Option<&Path>,
    fs_read_only: bool,
    release: bool,
) -> Result<()> {
    let default_root = default_plates_root();
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_root).map_err(anyhow::Error::msg)?;
    let search_roots = plate_search_roots(&plates_root);
    let built = build_executable_plate(&plate_name, &plates_root, &search_roots, fn_override)
        .map_err(anyhow::Error::msg)?;

    let raw_args: Vec<String> = if !trailing_args.is_empty() {
        trailing_args.to_vec()
    } else if !comma_args.trim().is_empty() {
        comma_args.split(',').map(|s| s.trim().to_owned()).collect()
    } else {
        Vec::new()
    };

    let base_cfg = RunConfig {
        seed,
        fuel_limit: fuel.unwrap_or(1_000_000),
        release,
        fs_host_root: fs_root.map(Path::to_path_buf),
        fs_read_only,
        ..RunConfig::default()
    };
    let res = run_executable_plate_with_config(&built, &raw_args, &base_cfg)
        .map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&res)?);
    } else {
        if !res.stdout.is_empty() {
            print!("{}", res.stdout);
        }
        if let Some(text) = &res.output_text {
            print!("{text}");
        } else if res.stdout.is_empty()
            && !matches!(
                res.return_value,
                TypedVal::Unit | TypedVal::I64(0) | TypedVal::I32(0)
            )
        {
            println!("{}", res.return_value);
        }
    }
    if res.exit_code != 0 {
        std::process::exit(res.exit_code);
    }
    Ok(())
}

fn format_permissions(effs: Option<&[String]>) -> String {
    effs.map_or_else(
        || "unconstrained".to_owned(),
        |e| {
            if e.is_empty() {
                "none (pure)".to_owned()
            } else {
                e.join(", ")
            }
        },
    )
}
