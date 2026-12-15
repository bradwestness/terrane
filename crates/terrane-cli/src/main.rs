//! `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.
//!
//! All compiler passes (`lex`, `parse`, `check`, `prove`, `emit`, `run`, `bootstrap`) execute
//! Terrane's embedded self-hosted WebAssembly compiler (`compiler/bootstrap/*.wasm`).

mod mcp;
mod mcp_files;
mod plate_cmd;
mod self_host_cmd;
mod spec_cmd;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use plate_cmd::{
    PlateAction, cmd_build_plate, cmd_emit_linked, cmd_plate, cmd_run_linked, cmd_run_plate,
};
use self_host_cmd::{
    cmd_bootstrap, cmd_check_self_hosted, cmd_emit_self_hosted, cmd_lex, cmd_parse,
    cmd_prove_self_hosted, cmd_run_self_hosted, cmd_verify_self_hosted,
};
use spec_cmd::{
    cmd_doc, cmd_graph, cmd_verify, cmd_wit, default_plates_root, parse_i64_args,
    resolve_trn_companion,
};
use std::path::PathBuf;
use terrane_wasm::SmtMode;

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
    /// Check a Terrane module with Terrane's self-hosted Wasm compiler.
    Check {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
        /// Accepted for backwards compatibility (self-hosted is the sole backend).
        #[arg(long, hide = true)]
        self_hosted: bool,
    },
    /// Prove all `req`/`ens`/`assert`/bounds/div contracts with Z3 via self-hosted `smt_vcgen.wasm`.
    Prove {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
        /// Path or command name for the Z3 solver binary.
        #[arg(long, default_value = "z3")]
        z3: String,
        /// Arithmetic SMT proof mode (`int`, `checked`, or `bv64`).
        #[arg(long)]
        smt_mode: Option<SmtMode>,
        /// Shorthand for `--smt-mode checked` (prove 64-bit overflow & 64 MiB alloc safety).
        #[arg(long, conflicts_with = "smt_mode")]
        overflow: bool,
        /// Restrict Z3 proving to one or more specific function names (repeatable).
        #[arg(long = "fn")]
        fn_filter: Vec<String>,
        /// Disable the BLAKE3 Z3 `Proved` verdict cache for this run.
        #[arg(long)]
        no_cache: bool,
        /// Accepted for backwards compatibility (self-hosted is the sole backend).
        #[arg(long, hide = true)]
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
        /// Optional `.trn.md` spec file to resolve & tree-shake `## Dependencies` plates and filter Wasm exports.
        #[arg(long)]
        spec: Option<PathBuf>,
        /// Output binary path.
        #[arg(short, long)]
        out: PathBuf,
        /// Emit Cranelift AOT native machine code (`.cwasm`) instead of portable `.wasm`.
        #[arg(long)]
        aot: bool,
        /// Accepted for backwards compatibility (self-hosted is the sole backend).
        #[arg(long, hide = true)]
        self_hosted: bool,
    },
    /// Build an executable Plate (`main.trn.md` or `## Entrypoint`) to capability-confined `.wasm` or Cranelift AOT (`.cwasm`).
    Build {
        /// Plate name or directory path (default: single-Plate root `.`, or sole executable Plate under `plates/`).
        target: Option<PathBuf>,
        /// Optional output binary path (default: `<plate>/.trn/build/<name>.wasm` or `.cwasm`).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Emit Cranelift AOT native machine code (`.cwasm`) instead of portable `.wasm`.
        #[arg(long)]
        aot: bool,
        /// Run full Z3 proof & scenario verification on the Plate before writing the output binary.
        #[arg(long)]
        verify: bool,
        /// Path or command name for the Z3 solver binary (used with `--verify`).
        #[arg(long, default_value = "z3")]
        z3: String,
        /// Emit structured JSON summary.
        #[arg(long)]
        json: bool,
    },
    /// Run an executable Plate (`terrane run [plate] [-- args...]`) or a single `.trn` export (`terrane run <file.trn> --fn <name>`).
    Run {
        /// Plate name/directory, or path to a `.trn` file (default: single-Plate root `.`, or sole executable Plate under `plates/`).
        target: Option<PathBuf>,
        /// Optional `.trn.md` spec file to resolve & tree-shake `## Dependencies` plates (single `.trn` file mode).
        #[arg(long)]
        spec: Option<PathBuf>,
        /// Exported function name to invoke (required for single `.trn` files; inferred from `main.trn.md` / `## Entrypoint` for Plates).
        #[arg(long = "fn")]
        function: Option<String>,
        /// Comma-separated arguments (e.g. `7,8,10`).
        #[arg(long, default_value = "")]
        args: String,
        /// Deterministic seed for `rng.next_i64`.
        #[arg(long, default_value_t = 0x5EED_CAFE_1234_5678)]
        seed: u64,
        /// Instruction fuel limit (default: `1,000,000`, capped by `_plate.trn.md` `Fuel` limit for Plates).
        #[arg(long)]
        fuel: Option<u64>,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
        /// Trailing arguments forwarded to an executable Plate (`terrane run [plate] -- arg1 arg2`).
        #[arg(last = true)]
        plate_args: Vec<String>,
    },
    /// Verify Terrane module(s) against `.trn.md` boundary file(s) or directories.
    Verify {
        /// Path to a `.trn.md` spec file, plate directory, or workspace root (default: `plates`, or `.` for a single-plate repo).
        spec: Option<PathBuf>,
        /// Optional path to a `.trn` module or directory (inferred via `<dir>/.trn/<name>.trn` or single-root plate dir when omitted).
        file: Option<PathBuf>,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
        /// Path or command name for the Z3 solver binary.
        #[arg(long, default_value = "z3")]
        z3: String,
        /// Deterministic seed for property sampling.
        #[arg(long, default_value_t = 0x7E44_A4E0_0000_0001)]
        seed: u64,
        /// Override SMT arithmetic proof mode (`int`, `checked`, or `bv64`).
        #[arg(long)]
        smt_mode: Option<SmtMode>,
        /// Shorthand for `--smt-mode checked` (prove 64-bit overflow & 64 MiB alloc safety).
        #[arg(long, conflicts_with = "smt_mode")]
        overflow: bool,
        /// Run the 8-pass self-hosted WebAssembly verification pipeline (zero Stage-0 Rust compiler logic).
        #[arg(long)]
        self_hosted: bool,
    },
    /// Recompile all 11 self-hosted compiler passes using the embedded `.wasm` bootstrap compiler and verify bit-exact fixed-point convergence.
    Bootstrap {
        /// Directory containing compiler `.trn` sources (default: `plates/compiler/.trn`).
        #[arg(long, default_value = "plates/compiler/.trn")]
        compiler_dir: PathBuf,
        /// Output directory for refreshed `.wasm` seeds (default: `plates/compiler/.trn/bootstrap`).
        #[arg(short, long, default_value = "plates/compiler/.trn/bootstrap")]
        out: PathBuf,
        /// Verify that fresh self-compiled outputs match the embedded seeds bit-for-bit without writing files.
        #[arg(long)]
        check: bool,
    },
    /// Export a `.trn.md` boundary specification as a WebAssembly Interface Types (`.wit`) world.
    Wit {
        /// Path to a `.trn.md` specification file.
        spec: PathBuf,
    },
    /// Generate a Rustdoc-style static HTML API documentation site from `.trn.md` specs.
    Doc {
        /// Root directory containing `.trn.md` specifications and Plate manifests (default: `plates`, or `.` for a single-plate repo).
        plates_dir: Option<PathBuf>,
        /// Output directory for generated HTML & CSS files.
        #[arg(short, long)]
        out: PathBuf,
        /// Emit structured JSON summary.
        #[arg(long)]
        json: bool,
    },
    /// Tokenize a `.trn` file using Terrane's self-hosted WebAssembly lexer.
    Lex {
        /// Path to a `.trn` file.
        file: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Parse a `.trn` file into an S-expression AST using Terrane's self-hosted Wasm lexer & parser.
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
            self_hosted: _,
        } => cmd_check_self_hosted(&file, json),
        Command::Prove {
            file,
            json,
            z3,
            smt_mode,
            overflow,
            fn_filter,
            no_cache,
            self_hosted: _,
        } => {
            let mode = if overflow {
                SmtMode::Checked
            } else {
                smt_mode.unwrap_or(SmtMode::Int)
            };
            cmd_prove_self_hosted(&file, json, z3, mode, &fn_filter, no_cache)
        }
        Command::Graph { file, json } => cmd_graph(&file, json),
        Command::Emit {
            file,
            spec,
            out,
            aot,
            self_hosted: _,
        } => {
            if spec.is_some() {
                cmd_emit_linked(&file, spec.as_deref(), &out, aot)
            } else {
                cmd_emit_self_hosted(&file, &out, aot)
            }
        }
        Command::Build {
            target,
            out,
            aot,
            verify,
            z3,
            json,
        } => cmd_build_plate(target.as_deref(), out.as_deref(), aot, verify, z3, json),
        Command::Run {
            target,
            spec,
            function,
            args,
            seed,
            fuel,
            json,
            plate_args,
        } => dispatch_run(
            target.as_deref(),
            spec.as_deref(),
            function.as_deref(),
            &args,
            &plate_args,
            seed,
            fuel,
            json,
        ),
        Command::Verify {
            spec,
            file,
            json,
            z3,
            seed,
            smt_mode,
            overflow,
            self_hosted,
        } => {
            let mode = overflow.then_some(SmtMode::Checked).or(smt_mode);
            let spec_path = spec.unwrap_or_else(default_plates_root);
            let target = file.unwrap_or_else(|| resolve_trn_companion(&spec_path));
            if self_hosted {
                cmd_verify_self_hosted(&spec_path, &target, json, z3, mode)
            } else {
                cmd_verify(&spec_path, &target, json, z3, seed, mode)
            }
        }
        Command::Bootstrap {
            compiler_dir,
            out,
            check,
        } => cmd_bootstrap(&compiler_dir, &out, check),
        Command::Wit { spec } => cmd_wit(&spec),
        Command::Doc {
            plates_dir,
            out,
            json,
        } => cmd_doc(&plates_dir.unwrap_or_else(default_plates_root), &out, json),
        Command::Lex { file, json } => cmd_lex(&file, json),
        Command::Parse { file, json } => cmd_parse(&file, json),
        Command::Plate { action } => cmd_plate(action),
        Command::Mcp => mcp::serve_stdio(),
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch_run(
    target: Option<&std::path::Path>,
    spec: Option<&std::path::Path>,
    function: Option<&str>,
    args: &str,
    plate_args: &[String],
    seed: u64,
    fuel: Option<u64>,
    json: bool,
) -> Result<()> {
    if let Some(file) = target
        && file.extension().and_then(|e| e.to_str()) == Some("trn")
        && file.is_file()
    {
        let Some(fn_name) = function else {
            bail!("--fn <FUNCTION> is required when running a raw '.trn' file");
        };
        let parsed_args = parse_i64_args(args)?;
        let fuel_limit = fuel.unwrap_or(1_000_000);
        if spec.is_some() {
            cmd_run_linked(file, spec, fn_name, &parsed_args, seed, fuel_limit, json)
        } else {
            cmd_run_self_hosted(file, fn_name, &parsed_args, seed, fuel_limit, json)
        }
    } else {
        cmd_run_plate(target, function, args, plate_args, seed, fuel, json)
    }
}
