//! `terrane` CLI and JSON-RPC 2.0 MCP compiler oracle server.

mod mcp;
mod plate_cmd;
mod self_host_cmd;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use plate_cmd::{PlateAction, cmd_emit_linked, cmd_plate, cmd_run_linked};
use self_host_cmd::{
    cmd_check_self_hosted, cmd_emit_self_hosted, cmd_lex, cmd_parse, cmd_prove_self_hosted,
    cmd_verify_self_hosted,
};
use std::fs;
use std::path::{Path, PathBuf};
use terrane_check::check_module;
use terrane_ir::{GraphStore, Module, parse_module};
use terrane_smt::{ObligationStatus, Z3Config, prove_module};
use terrane_spec::{
    VerifyConfig, export_wit, generate_api_docs, parse_spec, verify_directory,
    verify_module_against_spec,
};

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
        /// Run the 3-stage self-hosted WebAssembly pipeline (`sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm`).
        #[arg(long)]
        self_hosted: bool,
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
        /// Generate SMT-LIB2 VCs using the self-hosted `smt_vcgen.wasm` pipeline.
        #[arg(long)]
        self_hosted: bool,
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
        /// Optional `.trn.md` spec file to resolve & tree-shake `## Dependencies` plates.
        #[arg(long)]
        spec: Option<PathBuf>,
        /// Output binary path.
        #[arg(short, long)]
        out: PathBuf,
        /// Emit Cranelift AOT native machine code (`.cwasm`) instead of portable `.wasm`.
        #[arg(long)]
        aot: bool,
        /// Run the 4-stage self-hosted WebAssembly compiler pipeline (`sexpr_lexer` -> `sexpr_parser` -> `ir_checker` -> `wasm_emit`).
        #[arg(long)]
        self_hosted: bool,
    },
    /// Compile and run an exported function deterministically in embedded Wasmtime.
    Run {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Optional `.trn.md` spec file to resolve & tree-shake `## Dependencies` plates.
        #[arg(long)]
        spec: Option<PathBuf>,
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
    /// Verify Terrane module(s) against `.trn.md` boundary file(s) or directories.
    Verify {
        /// Path to a `.trn.md` spec file or a specs directory.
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
        /// Run the 8-pass self-hosted WebAssembly verification pipeline (zero Stage-0 Rust compiler logic).
        #[arg(long)]
        self_hosted: bool,
    },
    /// Export a `.trn.md` boundary specification as a WebAssembly Interface Types (`.wit`) world.
    Wit {
        /// Path to a `.trn.md` specification file.
        spec: PathBuf,
    },
    /// Generate a Rustdoc-style static HTML API documentation site from `.trn.md` specs.
    Doc {
        /// Root directory containing `.trn.md` specifications, policies, and Plate manifests.
        specs_dir: PathBuf,
        /// Output directory for generated HTML & CSS files.
        #[arg(short, long)]
        out: PathBuf,
        /// Emit structured JSON summary.
        #[arg(long)]
        json: bool,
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
    /// Inspect or verify Terrane **Plates** (`_plate.trn.md` packages & meta-packages).
    Plate {
        #[command(subcommand)]
        action: PlateAction,
    },
    /// Start the JSON-RPC 2.0 stdio MCP compiler oracle server for AI coding agents.
    Mcp,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Check {
            file,
            json,
            self_hosted,
        } => {
            if self_hosted {
                cmd_check_self_hosted(&file, json)
            } else {
                cmd_check(&file, json)
            }
        }
        Command::Prove {
            file,
            json,
            z3,
            self_hosted,
        } => {
            if self_hosted {
                cmd_prove_self_hosted(&file, json, z3)
            } else {
                cmd_prove(&file, json, z3)
            }
        }
        Command::Graph { file, json } => cmd_graph(&file, json),
        Command::Emit {
            file,
            spec,
            out,
            aot,
            self_hosted,
        } => {
            if self_hosted {
                cmd_emit_self_hosted(&file, &out, aot)
            } else {
                cmd_emit_linked(&file, spec.as_deref(), &out, aot)
            }
        }
        Command::Run {
            file,
            spec,
            function,
            args,
            seed,
            fuel,
            json,
        } => {
            let parsed_args = parse_i64_args(&args)?;
            cmd_run_linked(
                &file,
                spec.as_deref(),
                &function,
                &parsed_args,
                seed,
                fuel,
                json,
            )
        }
        Command::Verify {
            spec,
            file,
            json,
            z3,
            seed,
            self_hosted,
        } => {
            if self_hosted {
                cmd_verify_self_hosted(&spec, &file, json, z3)
            } else {
                cmd_verify(&spec, &file, json, z3, seed)
            }
        }
        Command::Wit { spec } => cmd_wit(&spec),
        Command::Doc {
            specs_dir,
            out,
            json,
        } => cmd_doc(&specs_dir, &out, json),
        Command::Lex { file, json } => cmd_lex(&file, json),
        Command::Parse { file, json } => cmd_parse(&file, json),
        Command::Plate { action } => cmd_plate(action),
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

fn cmd_verify(spec_path: &Path, file: &Path, json: bool, z3: String, seed: u64) -> Result<()> {
    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        property_seed: seed,
        ..VerifyConfig::default()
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

fn cmd_doc(specs_dir: &Path, out: &Path, json: bool) -> Result<()> {
    let report = generate_api_docs(specs_dir, out).map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "doc ok: {} modules, {} plates, {} functions -> {}",
            report.modules_documented,
            report.plates_indexed,
            report.functions_documented,
            report.out_dir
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
