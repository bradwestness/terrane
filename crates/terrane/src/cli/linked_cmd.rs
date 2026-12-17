//! CLI handlers for emitting and running individual `.trn` modules linked against
//! `--spec <file.trn.v.md>` dependencies.

use crate::cli::self_host_cmd::{finalize_wasm_artifact, run_and_print_wasm};
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use terrane::ir::{Module, format_module};
use terrane::spec::{VerifyConfig, parse_spec, resolve_and_link};
use terrane::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, parse_module, run_compile_verify_self_hosted,
};

pub(crate) fn load_module_maybe_linked(
    file: &Path,
    spec_path: Option<&Path>,
) -> Result<(Module, Option<BTreeSet<String>>)> {
    let src = terrane::spec::read_module_source(file).map_err(anyhow::Error::msg)?;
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

fn compile_linked(file: &Path, spec: Option<&Path>, action: &str) -> Result<(Module, Vec<u8>)> {
    let (module, public_exports) = load_module_maybe_linked(file, spec)?;
    let src = format_module(&module);
    let mut req = CompileVerifyRequest::new(&module.name, &src);
    req.do_emit = true;
    req.filter_exports = public_exports.as_ref();
    let compiled = run_compile_verify_self_hosted(&req)?;
    if compiled.outcome == CompileVerifyOutcome::CheckFailed {
        bail!("cannot {action} module with static check errors");
    }
    Ok((module, compiled.wasm_bytes))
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
    let (module, wasm) = compile_linked(file, spec, "emit Wasm for")?;
    let (bytes, kind) = finalize_wasm_artifact(wasm, Some(&module), None, component, aot, release)?;
    fs::write(out, &bytes)
        .with_context(|| format!("failed to write output '{}'", out.display()))?;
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
    let (_, wasm) = compile_linked(file, spec, "run")?;
    run_and_print_wasm(&wasm, function, args, seed, fuel, release, json)
}
