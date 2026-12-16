//! Self-hosted WebAssembly compiler pipeline CLI runners (`lex`, `parse`, `check`,
//! `prove`, `emit`, `run`, and `verify --self-hosted`).
//!
//! Executes directly through `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/driver`)
//! and the embedded fixed-point `compiler/bootstrap/*.wasm` seeds with **zero Stage-0 Rust
//! compiler orchestration** in the execution path.

use crate::cli::cli_workspace::{format_check_summary_wasm, format_prove_summary_wasm};
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use terrane::smt::{ObligationStatus, Z3Config};
use terrane::wasm::{
    BOOTSTRAP_EMITTER_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, BOOTSTRAP_VCGEN_WASM,
    CompileVerifyOutcome, CompileVerifyRequest, RunConfig, SelfHostCheckOutput, SmtMode,
    bootstrap_pipeline, emit_component, lex_with_wasm, parse_module, parse_sexprs_with_wasm,
    precompile_aot, precompile_aot_release, precompile_component_aot,
    run_compile_verify_self_hosted, run_wasm, verify_with_self_hosted_pipeline_mode,
};

pub(crate) fn cmd_lex(file: &Path, json: bool) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let out = lex_with_wasm(BOOTSTRAP_LEXER_WASM, &source)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!(
            "self-hosted lex ok: {} tokens (lexer_wasm={}B, fuel={}, arena={}B)",
            out.tokens.len(),
            out.wasm_bytes,
            out.fuel_consumed,
            out.arena_bytes_used
        );
    }
    Ok(())
}

pub(crate) fn cmd_parse(file: &Path, json: bool) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let parsed = parse_sexprs_with_wasm(BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, &source)??;
    if json {
        println!("{}", serde_json::to_string_pretty(&parsed.summary())?);
    } else {
        println!(
            "self-hosted parse ok: {} form(s), {} AST nodes (lexer={}B/{} fuel, parser={}B/{} fuel, arena={}B)",
            parsed.exprs.len(),
            parsed.node_count,
            parsed.lexer_wasm_bytes,
            parsed.lex_fuel,
            parsed.parser_wasm_bytes,
            parsed.parse_fuel,
            parsed.total_arena_bytes
        );
    }
    Ok(())
}

pub(crate) fn print_check_diagnostics(file: &Path, report: &SelfHostCheckOutput) {
    for d in &report.diagnostics {
        eprintln!(
            "[{}] ({}:{}:{}): {}",
            d.code.code_str(),
            file.display(),
            d.span.line,
            d.span.col,
            d.message
        );
        if let Some(snippet) = &d.snippet {
            eprintln!("{snippet}");
        }
    }
}

fn module_stem(file: &Path) -> &str {
    file.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module")
}

pub(crate) fn cmd_check_self_hosted(file: &Path, json: bool) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let out = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: module_stem(file),
        mod_src: &source,
        do_overlay: false,
        do_prove: false,
        do_emit: false,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: None,
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: None,
    })?;
    let report = &out.check;
    if json {
        println!("{}", serde_json::to_string_pretty(report)?);
    } else if report.ok {
        println!(
            "{}",
            format_check_summary_wasm(
                report.fn_count,
                &report.effects.join(","),
                report.contract_count,
                report.checker_wasm_bytes,
                report.check_fuel,
                report.total_arena_bytes,
            )?
        );
    } else {
        print_check_diagnostics(file, report);
    }
    if !report.ok {
        bail!(
            "self-hosted check failed ({} diagnostic(s))",
            report.diag_count
        );
    }
    Ok(())
}

#[allow(clippy::fn_params_excessive_bools)]
pub(crate) fn cmd_emit_self_hosted(
    file: &Path,
    out: &Path,
    component: bool,
    aot: bool,
    release: bool,
) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let compiled = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: module_stem(file),
        mod_src: &source,
        do_overlay: false,
        do_prove: false,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: None,
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: None,
    })?;
    if compiled.outcome == CompileVerifyOutcome::CheckFailed {
        print_check_diagnostics(file, &compiled.check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot emit Wasm",
            compiled.check.diag_count
        );
    }
    let wasm = if component {
        let module = parse_module(&source).map_err(anyhow::Error::from)?;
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
    println!(
        "self-hosted emit ok ({kind}): {} ({} bytes; emitter={}B, fuel={}, arena={}B)",
        out.display(),
        bytes.len(),
        BOOTSTRAP_EMITTER_WASM.len(),
        compiled.emit_fuel,
        compiled.total_child_arena
    );
    Ok(())
}

pub(crate) fn cmd_run_self_hosted(
    file: &Path,
    function: &str,
    args: &[i64],
    seed: u64,
    fuel: u64,
    release: bool,
    json: bool,
) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let compiled = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: module_stem(file),
        mod_src: &source,
        do_overlay: false,
        do_prove: false,
        do_emit: true,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: None,
        smt_mode: SmtMode::Int,
        proof_targets: None,
        z3: None,
    })?;
    if compiled.outcome == CompileVerifyOutcome::CheckFailed {
        print_check_diagnostics(file, &compiled.check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot run",
            compiled.check.diag_count
        );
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

pub(crate) fn cmd_prove_self_hosted(
    file: &Path,
    json: bool,
    z3: String,
    smt_mode: SmtMode,
    fn_filter: &[String],
    no_cache: bool,
) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let cfg = Z3Config {
        binary: z3,
        use_cache: !no_cache,
        ..Z3Config::default()
    };
    let targets: BTreeSet<String> = fn_filter.iter().cloned().collect();
    let compiled = run_compile_verify_self_hosted(&CompileVerifyRequest {
        module_name: module_stem(file),
        mod_src: &source,
        do_overlay: false,
        do_prove: true,
        do_emit: false,
        invs_tlv: None,
        exports_tlv: None,
        filter_exports: None,
        smt_mode,
        proof_targets: (!targets.is_empty()).then_some(&targets),
        z3: Some(&cfg),
    })?;
    if compiled.outcome == CompileVerifyOutcome::CheckFailed {
        print_check_diagnostics(file, &compiled.check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot prove",
            compiled.check.diag_count
        );
    }
    let report = compiled
        .smt_report
        .context("self-hosted proof driver returned no SMT report")?
        .map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "{}",
            format_prove_summary_wasm(
                &report.module,
                report.proved,
                report.total,
                BOOTSTRAP_VCGEN_WASM.len(),
                compiled.vcgen_fuel,
                compiled.total_child_arena,
            )?
        );
        for ob in &report.obligations {
            let tag = match ob.status {
                ObligationStatus::Proved => "PROVED",
                ObligationStatus::Counterexample => "COUNTEREXAMPLE",
                ObligationStatus::Unknown => "UNKNOWN",
            };
            println!(
                "  [{tag}] {} ({}) - {}",
                ob.function, ob.kind, ob.description
            );
            if let Some(ce) = &ob.counterexample {
                println!("    witness: {ce:?}");
            }
        }
    }
    if !report.all_proved {
        bail!("self-hosted proof failed ({} unproved)", report.failed);
    }
    Ok(())
}

pub(crate) fn cmd_verify_self_hosted(
    spec_path: &Path,
    mod_path: &Path,
    json: bool,
    z3: String,
    smt_mode: Option<SmtMode>,
) -> Result<()> {
    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    let mod_src = terrane::spec::resolve_linked_trn_source(mod_path)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", mod_path.display()))?;

    let mut policy_paths = Vec::new();
    let mut cur = spec_path.parent();
    while let Some(dir) = cur {
        let pol = dir.join("_plate.trn.v.md");
        if pol.is_file() {
            policy_paths.push(pol);
        }
        if matches!(
            dir.file_name().and_then(|n| n.to_str()),
            Some("plates" | "specs")
        ) {
            break;
        }
        cur = dir.parent();
    }
    policy_paths.reverse();
    let mut policy_srcs = Vec::with_capacity(policy_paths.len());
    for pol in &policy_paths {
        policy_srcs.push(
            fs::read_to_string(pol)
                .with_context(|| format!("failed to read '{}'", pol.display()))?,
        );
    }
    let policy_refs: Vec<&str> = policy_srcs.iter().map(String::as_str).collect();

    let pipeline = bootstrap_pipeline();
    let cfg = Z3Config {
        binary: z3,
        ..Z3Config::default()
    };

    let out = verify_with_self_hosted_pipeline_mode(
        &pipeline,
        &policy_refs,
        &spec_src,
        &mod_src,
        smt_mode,
        &cfg,
    )?;

    if json {
        println!("{}", out.verdict_json);
    } else if out.passed {
        println!(
            "self-hosted verify ok (8-pass Wasm): proofs={}/{}, exports={}, wasm={}B, compiler_fuel={}",
            out.obligations_proved,
            out.obligations_total,
            out.matched_exports,
            out.wasm_bytes.len(),
            out.total_compiler_fuel
        );
    } else {
        eprintln!("self-hosted verify FAILED: {}", out.verdict_json);
    }

    if !out.passed {
        bail!("self-hosted verify failed (fail_mask={:#x})", out.fail_mask);
    }
    Ok(())
}
