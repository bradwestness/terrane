//! Self-hosted WebAssembly compiler pipeline CLI runners (`lex`, `parse`, `check --self-hosted`).

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use terrane_ir::parse_module;
use terrane_smt::{ObligationStatus, Z3Config, prove_smt_bundle};
use terrane_wasm::{
    check_module_with_wasm, emit_module_with_wasm, emit_wasm, generate_vcs_with_wasm,
    lex_with_wasm, parse_sexprs_with_wasm, precompile_aot,
};

const SELF_HOSTED_LEXER_SRC: &str = include_str!("../../../compiler/sexpr_lexer.trn");
const SELF_HOSTED_PARSER_SRC: &str = include_str!("../../../compiler/sexpr_parser.trn");
const SELF_HOSTED_CHECKER_SRC: &str = include_str!("../../../compiler/ir_checker.trn");
const SELF_HOSTED_EMITTER_SRC: &str = include_str!("../../../compiler/wasm_emit.trn");
const SELF_HOSTED_VCGEN_SRC: &str = include_str!("../../../compiler/smt_vcgen.trn");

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
