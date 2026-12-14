//! Self-hosted WebAssembly compiler pipeline CLI runners (`lex`, `parse`, `check --self-hosted`).

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use terrane_ir::parse_module;
use terrane_smt::{ObligationStatus, Z3Config, prove_smt_bundle};
use terrane_wasm::{
    RuntimeError, SelfHostPipeline, check_module_with_wasm, emit_module_with_wasm, emit_wasm,
    generate_vcs_with_wasm, lex_with_wasm, parse_sexprs_with_wasm, precompile_aot,
    verify_with_self_hosted_pipeline,
};

const SELF_HOSTED_LEXER_SRC: &str = include_str!("../../../compiler/sexpr_lexer.trn");
const SELF_HOSTED_PARSER_SRC: &str = include_str!("../../../compiler/sexpr_parser.trn");
const SELF_HOSTED_CHECKER_SRC: &str = include_str!("../../../compiler/ir_checker.trn");
const SELF_HOSTED_EMITTER_SRC: &str = include_str!("../../../compiler/wasm_emit.trn");
const SELF_HOSTED_VCGEN_SRC: &str = include_str!("../../../compiler/smt_vcgen.trn");
const SELF_HOSTED_SPEC_PARSER_SRC: &str = include_str!("../../../compiler/spec_parser.trn");
const SELF_HOSTED_PLATE_LINKER_SRC: &str = include_str!("../../../compiler/plate_linker.trn");
const SELF_HOSTED_ORCHESTRATOR_SRC: &str = include_str!("../../../compiler/orchestrator.trn");

pub(crate) fn cmd_lex(file: &Path, json: bool) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let lexer_wasm = emit_wasm(&parse_module(SELF_HOSTED_LEXER_SRC)?)?;
    let out = lex_with_wasm(&lexer_wasm, &source)?;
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
    let lexer_wasm = emit_wasm(&parse_module(SELF_HOSTED_LEXER_SRC)?)?;
    let parser_wasm = emit_wasm(&parse_module(SELF_HOSTED_PARSER_SRC)?)?;
    let parsed = parse_sexprs_with_wasm(&lexer_wasm, &parser_wasm, &source)??;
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

pub(crate) fn cmd_check_self_hosted(file: &Path, json: bool) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let lexer_wasm = emit_wasm(&parse_module(SELF_HOSTED_LEXER_SRC)?)?;
    let parser_wasm = emit_wasm(&parse_module(SELF_HOSTED_PARSER_SRC)?)?;
    let checker_wasm = emit_wasm(&parse_module(SELF_HOSTED_CHECKER_SRC)?)?;
    let report = check_module_with_wasm(&lexer_wasm, &parser_wasm, &checker_wasm, &source)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.ok {
        println!(
            "self-hosted check ok: {} fn(s), effects=[{}], contracts={} (checker={}B, fuel={}, arena={}B)",
            report.fn_count,
            report.effects.join(","),
            report.contract_count,
            report.checker_wasm_bytes,
            report.check_fuel,
            report.total_arena_bytes
        );
    } else {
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
    let lexer_wasm = emit_wasm(&parse_module(SELF_HOSTED_LEXER_SRC)?)?;
    let parser_wasm = emit_wasm(&parse_module(SELF_HOSTED_PARSER_SRC)?)?;
    let checker_wasm = emit_wasm(&parse_module(SELF_HOSTED_CHECKER_SRC)?)?;
    let emitter_wasm = emit_wasm(&parse_module(SELF_HOSTED_EMITTER_SRC)?)?;

    let check = check_module_with_wasm(&lexer_wasm, &parser_wasm, &checker_wasm, &source)?;
    if !check.ok {
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot emit Wasm",
            check.diag_count
        );
    }
    let emitted = emit_module_with_wasm(&lexer_wasm, &parser_wasm, &emitter_wasm, &source)?;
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

pub(crate) fn cmd_prove_self_hosted(file: &Path, json: bool, z3: String) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let lexer_wasm = emit_wasm(&parse_module(SELF_HOSTED_LEXER_SRC)?)?;
    let parser_wasm = emit_wasm(&parse_module(SELF_HOSTED_PARSER_SRC)?)?;
    let checker_wasm = emit_wasm(&parse_module(SELF_HOSTED_CHECKER_SRC)?)?;
    let vcgen_wasm = emit_wasm(&parse_module(SELF_HOSTED_VCGEN_SRC)?)?;

    let check = check_module_with_wasm(&lexer_wasm, &parser_wasm, &checker_wasm, &source)?;
    if !check.ok {
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot prove",
            check.diag_count
        );
    }

    let vcs = generate_vcs_with_wasm(&lexer_wasm, &parser_wasm, &vcgen_wasm, &source)?;
    let mod_name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
    let cfg = Z3Config {
        binary: z3,
        ..Z3Config::default()
    };
    let report = prove_smt_bundle(mod_name, &vcs.smt_bundle, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "self-hosted prove {}: {}/{} obligations proved (vcgen={}B, fuel={}, arena={}B)",
            report.module,
            report.proved,
            report.total,
            vcs.vcgen_wasm_bytes,
            vcs.vcgen_fuel,
            vcs.total_arena_bytes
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
) -> Result<()> {
    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    let mod_src = fs::read_to_string(mod_path)
        .with_context(|| format!("failed to read '{}'", mod_path.display()))?;

    let mut policy_paths = Vec::new();
    let mut cur = spec_path.parent();
    while let Some(dir) = cur {
        let pol = dir.join("_policy.trn.md");
        if pol.is_file() {
            policy_paths.push(pol);
        }
        if dir.file_name().and_then(|n| n.to_str()) == Some("specs") {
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

    let emit_pass = |src: &str| -> Result<Vec<u8>> { Ok(emit_wasm(&parse_module(src)?)?) };
    let pipeline = SelfHostPipeline {
        lexer_wasm: emit_pass(SELF_HOSTED_LEXER_SRC)?,
        parser_wasm: emit_pass(SELF_HOSTED_PARSER_SRC)?,
        checker_wasm: emit_pass(SELF_HOSTED_CHECKER_SRC)?,
        vcgen_wasm: emit_pass(SELF_HOSTED_VCGEN_SRC)?,
        emitter_wasm: emit_pass(SELF_HOSTED_EMITTER_SRC)?,
        spec_parser_wasm: emit_pass(SELF_HOSTED_SPEC_PARSER_SRC)?,
        plate_linker_wasm: emit_pass(SELF_HOSTED_PLATE_LINKER_SRC)?,
        orchestrator_wasm: emit_pass(SELF_HOSTED_ORCHESTRATOR_SRC)?,
    };

    let mod_name = mod_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
    let cfg = Z3Config {
        binary: z3,
        ..Z3Config::default()
    };

    let out =
        verify_with_self_hosted_pipeline(&pipeline, &policy_refs, &spec_src, &mod_src, |bundle| {
            let rep = prove_smt_bundle(mod_name, bundle, &cfg)
                .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
            Ok((rep.proved, rep.total))
        })?;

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
        bail!(
            "self-hosted verification failed (fail_mask={})",
            out.fail_mask
        );
    }
    Ok(())
}
