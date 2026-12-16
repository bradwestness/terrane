//! `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.
//!
//! CLI argument routing, flag validation, help/version formatting, and JSON-RPC 2.0 / MCP
//! protocol framing all execute Terrane's embedded self-hosted `plates/cli` WebAssembly
//! binary (`plates/cli/.trn/bootstrap/cli.wasm`), and all 11 compiler passes execute
//! `plates/compiler/.trn/bootstrap/*.wasm`.

mod cli_bridge;
mod cli_workspace;
mod mcp;
mod mcp_files;
mod plate_cmd;
mod self_host_cmd;
mod spec_cmd;

use anyhow::{Result, bail};
use cli_bridge::{CliOutcome, Command, parse_cli_argv};
use plate_cmd::{cmd_build_plate, cmd_emit_linked, cmd_plate, cmd_run_linked, cmd_run_plate};
use self_host_cmd::{
    cmd_bootstrap, cmd_check_self_hosted, cmd_emit_self_hosted, cmd_lex, cmd_parse,
    cmd_prove_self_hosted, cmd_run_self_hosted, cmd_verify_self_hosted,
};
use spec_cmd::{
    cmd_doc, cmd_graph, cmd_verify, cmd_wit, default_plates_root, parse_i64_args,
    resolve_trn_companion,
};
use terrane_wasm::SmtMode;

fn main() -> Result<()> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    match parse_cli_argv(&raw_args)? {
        CliOutcome::Print(text) => {
            print!("{text}");
            Ok(())
        }
        CliOutcome::UsageError(msg) => {
            eprint!("{msg}");
            std::process::exit(2);
        }
        CliOutcome::Command(cmd) => dispatch_command(cmd),
    }
}

fn dispatch_command(command: Command) -> Result<()> {
    match command {
        Command::Check { file, json } => cmd_check_self_hosted(&file, json),
        Command::Prove {
            file,
            json,
            z3,
            smt_mode,
            overflow,
            fn_filter,
            no_cache,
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
            fs_root,
            fs_read_only,
        } => dispatch_run(
            target.as_deref(),
            spec.as_deref(),
            function.as_deref(),
            &args,
            &plate_args,
            seed,
            fuel,
            json,
            fs_root.as_deref(),
            fs_read_only,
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
    fs_root: Option<&std::path::Path>,
    fs_read_only: bool,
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
        cmd_run_plate(
            target,
            function,
            args,
            plate_args,
            seed,
            fuel,
            json,
            fs_root,
            fs_read_only,
        )
    }
}
