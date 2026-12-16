//! Self-hosted WebAssembly compiler pipeline CLI runners (`lex`, `parse`, `check`,
//! `prove`, `emit`, `run`, `verify --self-hosted`, and `bootstrap`).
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
    BOOTSTRAP_PASSES, BOOTSTRAP_VCGEN_WASM, RunConfig, RuntimeError, SelfHostCheckOutput, SmtMode,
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

fn print_check_diagnostics(file: &Path, report: &SelfHostCheckOutput) {
    for d in &report.diagnostics {
        eprintln!(
            "[{:?}] ({}:{}:{}): {}",
            d.code,
            file.display(),
            d.span.line,
            d.span.col,
            d.message
        );
    }
}

pub(crate) fn cmd_check_self_hosted(file: &Path, json: bool) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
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
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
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
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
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
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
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
    let mod_src = fs::read_to_string(mod_path)
        .with_context(|| format!("failed to read '{}'", mod_path.display()))?;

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

/// Self-compiles all 8 compiler passes from `compiler_dir` using the embedded
/// `compiler/bootstrap/*.wasm` compiler (zero Stage-0 Rust), verifies bit-exact
/// `Stage N+1 == Stage N+2` fixed-point convergence, and either checks bit-exact
/// equality against the embedded seeds (`check_only`) or writes them to `out_dir`.
pub(crate) fn cmd_bootstrap(compiler_dir: &Path, out_dir: &Path, check_only: bool) -> Result<()> {
    let mut sources: Vec<(&str, String)> = Vec::with_capacity(BOOTSTRAP_PASSES.len());
    for (name, _) in BOOTSTRAP_PASSES {
        let p = compiler_dir.join(format!("{name}.trn"));
        let src =
            fs::read_to_string(&p).with_context(|| format!("failed to read '{}'", p.display()))?;
        let chk = check_module_with_wasm(
            BOOTSTRAP_LEXER_WASM,
            BOOTSTRAP_PARSER_WASM,
            BOOTSTRAP_CHECKER_WASM,
            &src,
        )?;
        if !chk.ok {
            print_check_diagnostics(&p, &chk);
            bail!(
                "self-hosted checker rejected compiler pass '{name}' ({} diagnostic(s))",
                chk.diag_count
            );
        }
        sources.push((name, src));
    }

    // Round 1: embedded bootstrap compiler -> stage1
    let mut stage1: Vec<Vec<u8>> = Vec::with_capacity(sources.len());
    for (name, src) in &sources {
        let emitted = emit_module_with_wasm(
            BOOTSTRAP_LEXER_WASM,
            BOOTSTRAP_PARSER_WASM,
            BOOTSTRAP_EMITTER_WASM,
            src,
        )
        .with_context(|| format!("round-1 self-compile failed for '{name}'"))?;
        stage1.push(emitted.wasm_bytes);
    }

    // Round 2: stage1 compiler -> stage2 (reflects any new codegen encoding in `wasm_emit.trn`)
    let mut stage2: Vec<Vec<u8>> = Vec::with_capacity(sources.len());
    for (name, src) in &sources {
        let emitted = emit_module_with_wasm(&stage1[0], &stage1[1], &stage1[4], src)
            .with_context(|| format!("round-2 self-compile failed for '{name}'"))?;
        stage2.push(emitted.wasm_bytes);
    }

    // Round 3: stage2 compiler -> stage3 (must match stage2 bit-for-bit!)
    for (idx, (name, src)) in sources.iter().enumerate() {
        let emitted = emit_module_with_wasm(&stage2[0], &stage2[1], &stage2[4], src)
            .with_context(|| format!("round-3 fixed-point compile failed for '{name}'"))?;
        if emitted.wasm_bytes != stage2[idx] {
            bail!(
                "fixed-point mismatch on '{name}': stage2={}B vs stage3={}B",
                stage2[idx].len(),
                emitted.wasm_bytes.len()
            );
        }
        if check_only && emitted.wasm_bytes.as_slice() != BOOTSTRAP_PASSES[idx].1 {
            bail!(
                "bootstrap seed drift on '{name}.wasm': embedded={}B vs fresh={}B (run `terrane bootstrap`)",
                BOOTSTRAP_PASSES[idx].1.len(),
                emitted.wasm_bytes.len()
            );
        }
    }

    if !check_only {
        fs::create_dir_all(out_dir)
            .with_context(|| format!("failed to create '{}'", out_dir.display()))?;
        for ((name, _), bytes) in BOOTSTRAP_PASSES.iter().zip(stage2.iter()) {
            let dest = out_dir.join(format!("{name}.wasm"));
            fs::write(&dest, bytes)
                .with_context(|| format!("failed to write '{}'", dest.display()))?;
        }
    }

    let cli_bytes_total = bootstrap_cli_seed(compiler_dir, check_only)?;
    let pass_count = BOOTSTRAP_PASSES.len();
    let total_bytes: usize = stage2.iter().map(Vec::len).sum();
    if check_only {
        println!(
            "bootstrap check ok: all {pass_count} passes match embedded seeds bit-for-bit ({total_bytes} bytes total; cli.wasm={cli_bytes_total}B)"
        );
    } else {
        println!(
            "bootstrap ok: wrote {pass_count} fixed-point verified passes to {} ({total_bytes} bytes total; cli.wasm={cli_bytes_total}B)",
            out_dir.display()
        );
    }
    Ok(())
}

fn bootstrap_cli_seed(compiler_dir: &Path, check_only: bool) -> Result<usize> {
    let cli_plate_dir = Path::new("plates/cli");
    if compiler_dir != Path::new("plates/compiler/.trn")
        || !cli_plate_dir.join("_plate.trn.md").is_file()
    {
        return Ok(0);
    }
    let built = terrane::spec::build_executable_plate(
        "cli",
        Path::new("plates"),
        &[Path::new("plates").to_path_buf()],
        None,
    )
    .map_err(anyhow::Error::msg)
    .context("failed to self-compile plates/cli")?;
    if check_only {
        if built.wasm_bytes.as_slice() != crate::cli::cli_bridge::BOOTSTRAP_CLI_WASM {
            bail!(
                "bootstrap seed drift on 'plates/cli/.trn/bootstrap/cli.wasm': embedded={}B vs fresh={}B (run `terrane bootstrap`)",
                crate::cli::cli_bridge::BOOTSTRAP_CLI_WASM.len(),
                built.wasm_bytes.len()
            );
        }
    } else {
        let cli_seed = cli_plate_dir.join(".trn/bootstrap/cli.wasm");
        if let Some(parent) = cli_seed.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&cli_seed, &built.wasm_bytes)
            .with_context(|| format!("failed to write '{}'", cli_seed.display()))?;
    }
    Ok(built.wasm_bytes.len())
}
