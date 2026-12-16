//! Self-hosted WebAssembly compiler pipeline CLI runners (`lex`, `parse`, `check`,
//! `prove`, `emit`, `run`, and `verify --self-hosted`).
//!
//! Executes directly from the embedded fixed-point `compiler/bootstrap/*.wasm` seeds
//! with **zero Stage-0 Rust compiler logic** in the execution path.

use crate::cli::cli_workspace::{format_check_summary_wasm, format_prove_summary_wasm};
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use terrane::smt::{ObligationStatus, Z3Config, prove_smt_bundle, prove_smt_bundle_subset};
use terrane::wasm::{
    BOOTSTRAP_CHECKER_WASM, BOOTSTRAP_EMITTER_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM,
    BOOTSTRAP_VCGEN_WASM, RunConfig, RuntimeError, SelfHostCheckOutput, SmtMode,
    bootstrap_pipeline, check_module_with_wasm, emit_module_with_wasm, generate_vcs_with_wasm_mode,
    lex_with_wasm, parse_sexprs_with_wasm, precompile_aot, run_wasm,
    verify_with_self_hosted_pipeline_mode,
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

pub(crate) fn cmd_check_self_hosted(file: &Path, json: bool) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let report = check_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_CHECKER_WASM,
        &source,
    )?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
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
        print_check_diagnostics(file, &report);
    }
    if !report.ok {
        bail!(
            "self-hosted check failed ({} diagnostic(s))",
            report.diag_count
        );
    }
    Ok(())
}

pub(crate) fn cmd_emit_self_hosted(file: &Path, out: &Path, aot: bool) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let check = check_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_CHECKER_WASM,
        &source,
    )?;
    if !check.ok {
        print_check_diagnostics(file, &check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot emit Wasm",
            check.diag_count
        );
    }
    let emitted = emit_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_EMITTER_WASM,
        &source,
    )?;
    let bytes = if aot {
        precompile_aot(&emitted.wasm_bytes)?
    } else {
        emitted.wasm_bytes
    };
    fs::write(out, &bytes)
        .with_context(|| format!("failed to write output '{}'", out.display()))?;
    let kind = if aot {
        "Cranelift AOT (.cwasm)"
    } else {
        "WebAssembly (.wasm)"
    };
    println!(
        "self-hosted emit ok ({kind}): {} ({} bytes; emitter={}B, fuel={}, arena={}B)",
        out.display(),
        bytes.len(),
        emitted.emitter_wasm_bytes,
        emitted.emit_fuel,
        emitted.total_arena_bytes
    );
    Ok(())
}

pub(crate) fn cmd_run_self_hosted(
    file: &Path,
    function: &str,
    args: &[i64],
    seed: u64,
    fuel: u64,
    json: bool,
) -> Result<()> {
    let source = terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))?;
    let check = check_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_CHECKER_WASM,
        &source,
    )?;
    if !check.ok {
        print_check_diagnostics(file, &check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot run",
            check.diag_count
        );
    }
    let emitted = emit_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_EMITTER_WASM,
        &source,
    )?;
    let cfg = RunConfig {
        seed,
        fuel_limit: fuel,
        ..RunConfig::default()
    };
    let result = run_wasm(&emitted.wasm_bytes, function, args, &cfg)?;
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
    let check = check_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_CHECKER_WASM,
        &source,
    )?;
    if !check.ok {
        print_check_diagnostics(file, &check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot prove",
            check.diag_count
        );
    }

    let vcs = generate_vcs_with_wasm_mode(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_VCGEN_WASM,
        &source,
        smt_mode,
    )?;
    let mod_name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
    let cfg = Z3Config {
        binary: z3,
        use_cache: !no_cache,
        ..Z3Config::default()
    };
    let targets: BTreeSet<String> = fn_filter.iter().cloned().collect();
    let report = if targets.is_empty() {
        prove_smt_bundle(mod_name, &vcs.smt_bundle, &cfg)?
    } else {
        prove_smt_bundle_subset(mod_name, &vcs.smt_bundle, Some(&targets), &cfg)?
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "{}",
            format_prove_summary_wasm(
                &report.module,
                report.proved,
                report.total,
                vcs.vcgen_wasm_bytes,
                vcs.vcgen_fuel,
                vcs.total_arena_bytes,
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
        let pol = dir.join("_plate.trn.md");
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

    let mod_name = mod_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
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
        |bundle| {
            let rep = prove_smt_bundle(mod_name, bundle, &cfg)
                .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
            Ok((rep.proved, rep.total))
        },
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
