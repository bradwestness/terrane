//! `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.
//!
//! CLI argument routing, flag validation, help/version formatting, and JSON-RPC 2.0 / MCP
//! protocol framing all execute Terrane's embedded self-hosted `plates/cli` WebAssembly
//! binary (`plates/cli/.trn/bootstrap/cli.wasm`), and all 12 compiler passes execute
//! `plates/compiler/.trn/bootstrap/*.wasm`.

mod cli;

use anyhow::{Result, bail};
use cli::bootstrap_cmd::cmd_bootstrap;
use cli::cli_bridge::{CliOutcome, Command, parse_cli_argv};
use cli::component_cmd::cmd_run_component_file;
use cli::init_cmd::{cmd_init, cmd_std_list};
use cli::linked_cmd::{cmd_emit_linked, cmd_run_linked};
use cli::lint_cmd::cmd_lint;
use cli::mcp;
use cli::openapi_cmd::cmd_openapi;
use cli::plate_cmd::{cmd_build_plate, cmd_plate, cmd_run_plate};
use cli::self_host_cmd::{
    cmd_check_self_hosted, cmd_emit_self_hosted, cmd_lex, cmd_parse, cmd_prove_self_hosted,
    cmd_run_self_hosted, cmd_verify_self_hosted,
};
use cli::serve_cmd::cmd_serve;
use cli::spec_cmd::{
    cmd_doc, cmd_graph, cmd_verify, cmd_wit, default_plates_root, parse_i64_args,
    resolve_trn_companion,
};
use cli::test_cmd::cmd_test;
use terrane::wasm::{SmtMode, is_wasm_component};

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
            component,
            aot,
            release,
        } => {
            if spec.is_some() {
                cmd_emit_linked(&file, spec.as_deref(), &out, component, aot, release)
            } else {
                cmd_emit_self_hosted(&file, &out, component, aot, release)
            }
        }
        Command::Build {
            target,
            out,
            component,
            aot,
            release,
            verify,
            z3,
            json,
        } => cmd_build_plate(
            target.as_deref(),
            out.as_deref(),
            component,
            aot,
            release,
            verify,
            z3,
            json,
        ),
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
            release,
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
            release,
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
        } => dispatch_verify(spec, file, json, z3, seed, smt_mode, overflow, self_hosted),
        other => dispatch_workspace_command(other),
    }
}

fn dispatch_workspace_command(command: Command) -> Result<()> {
    match command {
        Command::Bootstrap {
            compiler_dir,
            out,
            check,
        } => cmd_bootstrap(&compiler_dir, &out, check),
        Command::Wit { spec } => cmd_wit(&spec),
        Command::Doc {
            plates_dir,
            out,
            logo,
            json,
        } => cmd_doc(
            &plates_dir.unwrap_or_else(default_plates_root),
            &out,
            logo.as_deref(),
            json,
        ),
        Command::Lex { file, json } => cmd_lex(&file, json),
        Command::Parse { file, json } => cmd_parse(&file, json),
        Command::Plate { action } => cmd_plate(action),
        Command::Mcp => mcp::serve_stdio(),
        Command::Init {
            name,
            mode,
            force,
            json,
        } => cmd_init(name.as_deref(), mode, force, json),
        Command::StdList {
            filter,
            plates_dir,
            json,
        } => cmd_std_list(filter.as_deref(), plates_dir.as_deref(), json),
        Command::Test {
            target,
            filter,
            plates_dir,
            z3,
            seed,
            json,
        } => cmd_test(
            target.as_deref(),
            filter.as_deref(),
            plates_dir.as_deref(),
            z3,
            seed,
            json,
        ),
        Command::Serve {
            target,
            host,
            port,
            verify,
            z3,
            fs_root,
            fs_read_only,
            release,
        } => cmd_serve(
            target.as_deref(),
            host,
            port,
            verify,
            z3,
            fs_root.as_deref(),
            fs_read_only,
            release,
        ),
        Command::Lint {
            paths,
            profile,
            json,
        } => cmd_lint(&paths, profile, json),
        Command::OpenApi { target, out } => cmd_openapi(target.as_deref(), out.as_deref()),
        _ => unreachable!("handled by dispatch_command"),
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch_verify(
    spec: Option<std::path::PathBuf>,
    file: Option<std::path::PathBuf>,
    json: bool,
    z3: String,
    seed: u64,
    smt_mode: Option<SmtMode>,
    overflow: bool,
    self_hosted: bool,
) -> Result<()> {
    let mode = overflow.then_some(SmtMode::Checked).or(smt_mode);
    let spec_path = spec.unwrap_or_else(default_plates_root);
    let target = file.unwrap_or_else(|| resolve_trn_companion(&spec_path));
    if self_hosted {
        cmd_verify_self_hosted(&spec_path, &target, json, z3, mode)
    } else {
        cmd_verify(&spec_path, &target, json, z3, seed, mode)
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
    release: bool,
) -> Result<()> {
    if let Some(file) = target
        && file.extension().and_then(|e| e.to_str()) == Some("wasm")
        && file.is_file()
        && let Ok(bytes) = std::fs::read(file)
        && is_wasm_component(&bytes)
    {
        return cmd_run_component_file(
            file,
            function,
            args,
            plate_args,
            seed,
            fuel,
            fs_root,
            fs_read_only,
            release,
            json,
        );
    }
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
            cmd_run_linked(
                file,
                spec,
                fn_name,
                &parsed_args,
                seed,
                fuel_limit,
                release,
                json,
            )
        } else {
            cmd_run_self_hosted(file, fn_name, &parsed_args, seed, fuel_limit, release, json)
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
            release,
        )
    }
}
