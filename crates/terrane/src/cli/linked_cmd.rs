//! CLI handlers for emitting and running individual `.trn` modules linked against
//! `--spec <file.trn.v.md>` dependencies.

use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use terrane::ir::{Module, format_module};
use terrane::spec::{VerifyConfig, parse_spec, resolve_and_link};
use terrane::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, RunConfig, SmtMode, emit_component, parse_module,
    precompile_aot, precompile_aot_release, precompile_component_aot,
    run_compile_verify_self_hosted, run_wasm,
};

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
