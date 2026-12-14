//! `terrane` CLI and JSON-RPC 2.0 MCP compiler oracle server.

mod mcp;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use std::fs;
use std::path::{Path, PathBuf};
use terrane_check::check_module;
use terrane_ir::{GraphStore, Module, parse_module};
use terrane_smt::{ObligationStatus, Z3Config, prove_module};
use terrane_spec::{
    VerifyConfig, export_wit, parse_spec, verify_directory, verify_module_against_spec,
};
use terrane_wasm::{
    RunConfig, emit_wasm, lex_with_wasm, parse_sexprs_with_wasm, precompile_aot, run_wasm,
};

const SELF_HOSTED_LEXER_SRC: &str = include_str!("../../../compiler/sexpr_lexer.trn");
const SELF_HOSTED_PARSER_SRC: &str = include_str!("../../../compiler/sexpr_parser.trn");

#[derive(Parser)]
#[command(
    name = "terrane",
    version,
    about = "Agent-first, SMT-verified systems language compiling to Wasm and bare-metal AOT"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Type, ownership, region, and capability/effect check a Terrane module.
    Check {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Prove all `req`/`ens`/`assert`/bounds/div contracts with Z3.
    Prove {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
        /// Path or command name for the Z3 solver binary.
        #[arg(long, default_value = "z3")]
        z3: String,
    },
    /// Print the BLAKE3 content-addressed semantic DAG for a module.
    Graph {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Compile a verified module to WebAssembly (`.wasm`) or Cranelift AOT (`.cwasm`).
    Emit {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Output binary path.
        #[arg(short, long)]
        out: PathBuf,
        /// Emit Cranelift AOT native machine code (`.cwasm`) instead of portable `.wasm`.
        #[arg(long)]
        aot: bool,
    },
    /// Compile and run an exported function deterministically in embedded Wasmtime.
    Run {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Exported function name to invoke.
        #[arg(long = "fn")]
        function: String,
        /// Comma-separated integer arguments (e.g. `7,8,10`).
        #[arg(long, default_value = "")]
        args: String,
        /// Deterministic seed for `rng.next_i64`.
        #[arg(long, default_value_t = 0x5EED_CAFE_1234_5678)]
        seed: u64,
        /// Instruction fuel limit.
        #[arg(long, default_value_t = 1_000_000)]
        fuel: u64,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Verify Terrane module(s) against `.trnspec` / `.trnspec.md` boundary file(s) or directories.
    Verify {
        /// Path to a spec file (`.trnspec` / `.trnspec.md`) or a specs directory.
        spec: PathBuf,
        /// Path to a `.trn` implementation module or a source directory.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
        /// Path or command name for the Z3 solver binary.
        #[arg(long, default_value = "z3")]
        z3: String,
        /// Deterministic seed for property sampling.
        #[arg(long, default_value_t = 0x7E44_A4E0_0000_0001)]
        seed: u64,
    },
    /// Export a `.trnspec` boundary specification as a WebAssembly Interface Types (`.wit`) world.
    Wit {
        /// Path to a `.trnspec` specification file.
        spec: PathBuf,
    },
    /// Tokenize a `.trn` file using Terrane's self-hosted WebAssembly lexer (`compiler/sexpr_lexer.trn`).
    Lex {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Parse a `.trn` file into an S-expression AST using Terrane's two-stage self-hosted Wasm pipeline (`sexpr_lexer.wasm` -> `sexpr_parser.wasm`).
    Parse {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON summary.
        #[arg(long)]
        json: bool,
    },
    /// Start the JSON-RPC 2.0 stdio MCP compiler oracle server for AI coding agents.
    Mcp,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Check { file, json } => cmd_check(&file, json),
        Command::Prove { file, json, z3 } => cmd_prove(&file, json, z3),
        Command::Graph { file, json } => cmd_graph(&file, json),
        Command::Emit { file, out, aot } => cmd_emit(&file, &out, aot),
        Command::Run {
            file,
            function,
            args,
            seed,
            fuel,
            json,
        } => cmd_run(&file, &function, &args, seed, fuel, json),
        Command::Verify {
            spec,
            file,
            json,
            z3,
            seed,
        } => cmd_verify(&spec, &file, json, z3, seed),
        Command::Wit { spec } => cmd_wit(&spec),
        Command::Lex { file, json } => cmd_lex(&file, json),
        Command::Parse { file, json } => cmd_parse(&file, json),
        Command::Mcp => mcp::serve_stdio(),
    }
}

fn load_module(path: &Path) -> Result<Module> {
    let src =
        fs::read_to_string(path).with_context(|| format!("failed to read '{}'", path.display()))?;
    parse_module(&src).map_err(anyhow::Error::from)
}

fn cmd_check(file: &Path, json: bool) -> Result<()> {
    let module = load_module(file)?;
    let report = check_module(&module);
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.ok {
        println!(
            "check ok: module '{}' ({} functions)",
            module.name,
            module.functions.len()
        );
    } else {
        for d in &report.diagnostics {
            eprintln!(
                "[{}] {} ({}:{}:{}): {}\n  help: {}",
                d.code,
                d.function,
                file.display(),
                d.span.line,
                d.span.col,
                d.message,
                d.help
            );
        }
        for h in &report.holes {
            eprintln!(
                "[HOLE] ?{} in {} (expected: {:?}, effects: {:?})",
                h.name, h.function, h.expected_type, h.available_effects
            );
        }
    }
    if !report.ok {
        bail!("check failed");
    }
    Ok(())
}

fn cmd_prove(file: &Path, json: bool, z3: String) -> Result<()> {
    let module = load_module(file)?;
    let check = check_module(&module);
    if !check.ok {
        bail!("cannot prove module with static check errors (run `terrane check`)");
    }
    let cfg = Z3Config {
        binary: z3,
        ..Z3Config::default()
    };
    let report = prove_module(&module, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "prove {}: {}/{} obligations proved",
            module.name, report.proved, report.total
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
        bail!("proof failed ({} obligation(s) unproved)", report.failed);
    }
    Ok(())
}

fn cmd_graph(file: &Path, json: bool) -> Result<()> {
    let module = load_module(file)?;
    let store = GraphStore::from_module(&module);
    let snap = store.snapshot();
    if json {
        println!("{}", serde_json::to_string_pretty(&snap)?);
    } else {
        println!("module {}  root=#{}", snap.module, snap.root_hash.0);
        for n in &snap.nodes {
            println!(
                "  #{:<16} {:<20} eff=[{}] contracts={} callees={:?}",
                n.hash.0,
                n.name,
                n.effects.join(","),
                n.contract_count,
                n.callees
            );
        }
    }
    Ok(())
}

fn cmd_emit(file: &Path, out: &Path, aot: bool) -> Result<()> {
    let module = load_module(file)?;
    let check = check_module(&module);
    if !check.ok {
        bail!("cannot emit Wasm for module with static check errors");
    }
    let wasm = emit_wasm(&module)?;
    let bytes = if aot { precompile_aot(&wasm)? } else { wasm };
    fs::write(out, &bytes)
        .with_context(|| format!("failed to write output '{}'", out.display()))?;
    let kind = if aot {
        "Cranelift AOT (.cwasm)"
    } else {
        "WebAssembly (.wasm)"
    };
    println!("emitted {kind}: {} ({} bytes)", out.display(), bytes.len());
    Ok(())
}

fn cmd_run(
    file: &Path,
    function: &str,
    args_str: &str,
    seed: u64,
    fuel: u64,
    json: bool,
) -> Result<()> {
    let module = load_module(file)?;
    let check = check_module(&module);
    if !check.ok {
        bail!("cannot run module with static check errors");
    }
    let wasm = emit_wasm(&module)?;
    let args = parse_i64_args(args_str)?;
    let cfg = RunConfig {
        seed,
        fuel_limit: fuel,
        ..RunConfig::default()
    };
    let result = run_wasm(&wasm, function, &args, &cfg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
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

fn cmd_verify(spec_path: &Path, file: &Path, json: bool, z3: String, seed: u64) -> Result<()> {
    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        property_seed: seed,
    };
    if spec_path.is_dir() || file.is_dir() {
        if !spec_path.is_dir() || !file.is_dir() {
            bail!(
                "mismatched paths: both '{}' and '{}' must be files, or both must be directories",
                spec_path.display(),
                file.display()
            );
        }
        return cmd_verify_dir(spec_path, file, json, &cfg);
    }

    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    let spec = parse_spec(&spec_src)?;
    let module = load_module(file)?;
    let report = verify_module_against_spec(&spec, &module, &cfg);
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else if report.passed {
        println!(
            "verify ok: '{}' satisfies spec '{}' (proofs={}/{}, scenarios={}, wasm={}B, peak_fuel={}, peak_arena={}B)",
            report.module,
            report.spec,
            report.obligations_proved,
            report.obligations_total,
            report.scenarios_passed,
            report.wasm_bytes.unwrap_or(0),
            report.peak_fuel,
            report.peak_arena_bytes
        );
    } else {
        eprintln!(
            "verify FAILED: '{}' violated spec '{}' ({} failure(s))",
            report.module,
            report.spec,
            report.failures.len()
        );
        for f in &report.failures {
            eprintln!("  [{}] {}", f.stage, f.message);
            if let Some(w) = &f.witness {
                eprintln!("    witness: {w:?}");
            }
        }
    }
    if !report.passed {
        bail!("spec verification failed");
    }
    Ok(())
}

fn cmd_verify_dir(specs_dir: &Path, src_dir: &Path, json: bool, cfg: &VerifyConfig) -> Result<()> {
    let dir_report =
        verify_directory(specs_dir, src_dir, cfg).map_err(|e| anyhow::anyhow!("{e}"))?;
    if json {
        println!("{}", serde_json::to_string_pretty(&dir_report)?);
    } else {
        for entry in &dir_report.results {
            let r = &entry.report;
            let status = if r.passed { "OK" } else { "FAILED" };
            println!(
                "  [{status}] {} -> {} (proofs={}/{}, scenarios={}, wasm={}B, policies={})",
                r.spec,
                r.module,
                r.obligations_proved,
                r.obligations_total,
                r.scenarios_passed,
                r.wasm_bytes.unwrap_or(0),
                entry.applied_policies.len()
            );
            for f in &r.failures {
                eprintln!("    [{}] {}", f.stage, f.message);
            }
        }
        println!(
            "verify dir {}: {}/{} spec(s) passed ({} policy file(s) applied)",
            if dir_report.passed { "ok" } else { "FAILED" },
            dir_report
                .results
                .iter()
                .filter(|r| r.report.passed)
                .count(),
            dir_report.specs_checked,
            dir_report.policies_loaded
        );
    }
    if !dir_report.passed {
        bail!("directory spec verification failed");
    }
    Ok(())
}

fn cmd_wit(spec_path: &Path) -> Result<()> {
    let spec_src = fs::read_to_string(spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
    let spec = parse_spec(&spec_src)?;
    print!("{}", export_wit(&spec));
    Ok(())
}

fn cmd_lex(file: &Path, json: bool) -> Result<()> {
    let source =
        fs::read_to_string(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let lexer_module = parse_module(SELF_HOSTED_LEXER_SRC)?;
    let lexer_wasm = emit_wasm(&lexer_module)?;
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

fn cmd_parse(file: &Path, json: bool) -> Result<()> {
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

fn parse_i64_args(raw: &str) -> Result<Vec<i64>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    trimmed
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<i64>()
                .with_context(|| format!("invalid integer argument '{part}'"))
        })
        .collect()
}
