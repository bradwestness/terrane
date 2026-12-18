//! `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.
//!
//! CLI argument routing, flag validation, help/version formatting, and JSON-RPC 2.0 / MCP
//! protocol framing all execute Terrane's embedded self-hosted `plates/cli` WebAssembly
//! binary (`plates/cli/.trn/bootstrap/cli.wasm`), and all 12 compiler passes execute
//! `plates/compiler/.trn/bootstrap/*.wasm`.

mod cli;

use anyhow::{Context, Result, bail};
use cli::bootstrap_cmd::cmd_bootstrap;
use cli::cli_bridge::{
    CliFields, CliOutcome, DEFAULT_RUN_SEED, DEFAULT_VERIFY_SEED, parse_cli_argv,
};
use cli::component_cmd::{cmd_compose_plate, cmd_run_component_file};
use cli::init_cmd::{InitMode, cmd_init, cmd_std_list};
use cli::lint_cmd::{LintProfile, cmd_lint};
use cli::mcp;
use cli::plate_cmd::{
    cmd_build_plate, cmd_plate_inspect, cmd_plate_verify, cmd_pull_plate, cmd_push_plate,
    cmd_run_plate, cmd_serve,
};
use cli::self_host_cmd::{
    cmd_check_self_hosted, cmd_emit_self_hosted, cmd_lex, cmd_parse, cmd_prove_self_hosted,
    cmd_run_self_hosted, cmd_verify_self_hosted,
};
use cli::spec_cmd::{
    cmd_doc, cmd_graph, cmd_openapi, cmd_verify, cmd_wit, default_plates_root, parse_i64_args,
    resolve_trn_companion,
};
use cli::test_cmd::cmd_test;
use std::path::PathBuf;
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
        CliOutcome::Command(cmd_id, fields) => dispatch_command(cmd_id, *fields),
    }
}

fn dispatch_command(cmd_id: u8, mut f: CliFields) -> Result<()> {
    let json = f.has(2);
    match cmd_id {
        1 => cmd_check_self_hosted(&f.next_path("<file>")?, json),
        2 => {
            let file = f.next_path("<file>")?;
            let mode = if f.has(4) {
                SmtMode::Checked
            } else {
                f.smt_mode.unwrap_or(SmtMode::Int)
            };
            let z3 = f.z3_bin();
            cmd_prove_self_hosted(&file, json, z3, mode, &f.fns, f.has(5))
        }
        3 => cmd_graph(&f.next_path("<file>")?, json),
        4 => {
            let file = f.next_path("<file>")?;
            let out = f.out.take().context("missing --out")?;
            cmd_emit_self_hosted(
                &file,
                f.spec.as_deref(),
                &out,
                f.has(31),
                f.has(6),
                f.has(29),
                f.has(34),
            )
        }
        5 => {
            let target = f.pos.next().map(PathBuf::from);
            let z3 = f.z3_bin();
            cmd_build_plate(
                target.as_deref(),
                f.out.as_deref(),
                f.has(31),
                f.has(6),
                f.has(29),
                f.has(34),
                f.has(7),
                z3,
                json,
            )
        }
        6 => dispatch_run(f, json),
        7 => {
            let mode = f.has(4).then_some(SmtMode::Checked).or(f.smt_mode);
            let spec_path = f.pos.next().map_or_else(default_plates_root, PathBuf::from);
            let target = f
                .pos
                .next()
                .map_or_else(|| resolve_trn_companion(&spec_path), PathBuf::from);
            let z3 = f.z3_bin();
            if f.has(3) {
                cmd_verify_self_hosted(&spec_path, &target, json, z3, mode)
            } else {
                let seed = f.seed.unwrap_or(DEFAULT_VERIFY_SEED);
                cmd_verify(&spec_path, &target, json, z3, seed, mode)
            }
        }
        8 => {
            let compiler_dir = f
                .compiler_dir
                .take()
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn"));
            let out = f
                .out
                .take()
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn/bootstrap"));
            cmd_bootstrap(&compiler_dir, &out, f.has(8))
        }
        9 => cmd_wit(&f.next_path("<spec>")?),
        10 => {
            let plates_dir = f.pos.next().map_or_else(default_plates_root, PathBuf::from);
            let out = f.out.context("missing --out")?;
            cmd_doc(&plates_dir, &out, f.logo.as_deref(), json)
        }
        11 => cmd_lex(&f.next_path("<file>")?, json),
        12 => cmd_parse(&f.next_path("<file>")?, json),
        13..=24 => dispatch_ext_command(cmd_id, f, json),
        other => bail!("unknown command id {other}"),
    }
}

fn dispatch_ext_command(cmd_id: u8, mut f: CliFields, json: bool) -> Result<()> {
    match cmd_id {
        13 => {
            let name = f.pos.next().context("missing <name>")?;
            let plates_dir = f.plates_dir.unwrap_or_else(|| PathBuf::from("plates"));
            cmd_plate_inspect(&name, &plates_dir, json)
        }
        14 => {
            let name = f.pos.next().context("missing <name>")?;
            let plates_dir = f
                .plates_dir
                .take()
                .unwrap_or_else(|| PathBuf::from("plates"));
            let z3 = f.z3_bin();
            cmd_plate_verify(&name, &plates_dir, z3, json)
        }
        15 => mcp::serve_stdio(),
        16 => {
            let name = f.pos.next();
            let mode = if f.has(22) {
                InitMode::Lib
            } else if f.has(23) {
                InitMode::Workspace
            } else {
                InitMode::App
            };
            cmd_init(name.as_deref(), mode, f.has(24), json)
        }
        17 => cmd_std_list(f.pos.next().as_deref(), f.plates_dir.as_deref(), json),
        18 => {
            let target = f.pos.next().map(PathBuf::from);
            let z3 = f.z3_bin();
            let seed = f.seed.unwrap_or(DEFAULT_VERIFY_SEED);
            cmd_test(
                target.as_deref(),
                f.filter.as_deref(),
                f.plates_dir.as_deref(),
                z3,
                seed,
                json,
            )
        }
        19 => {
            let target = f.pos.next().map(PathBuf::from);
            let z3 = f.z3_bin();
            let host = f.host.take();
            cmd_serve(
                target.as_deref(),
                host,
                f.port,
                f.has(7),
                z3,
                f.fs_root.as_deref(),
                f.has(9),
                f.has(29),
            )
        }
        20 => {
            let paths: Vec<PathBuf> = f.pos.map(PathBuf::from).collect();
            cmd_lint(&paths, f.profile.unwrap_or(LintProfile::Wasm), json)
        }
        21 => {
            let target = f.pos.next().map(PathBuf::from);
            cmd_openapi(target.as_deref(), f.out.as_deref())
        }
        22 => {
            let consumer = f.next_path("<consumer.wasm>")?;
            let out = f.out.context("missing --out")?;
            cmd_compose_plate(&consumer, &f.deps, &out, json)
        }
        23 => {
            let oci_ref = f.pos.next().context("missing <oci-ref>")?;
            cmd_pull_plate(&oci_ref, f.hash.as_deref(), f.out.as_deref(), json)
        }
        24 => {
            let plate = f.pos.next().context("missing <plate>")?;
            let oci_ref = f.pos.next().context("missing <oci-ref>")?;
            cmd_push_plate(&plate, &oci_ref, f.plates_dir.as_deref(), f.has(31), json)
        }
        other => bail!("unknown command id {other}"),
    }
}

fn dispatch_run(mut f: CliFields, json: bool) -> Result<()> {
    let (fs_read_only, release) = (f.has(9), f.has(29));
    let target = f.pos.next().map(PathBuf::from);
    let function = f.fns.pop();
    let args = f.args.take().unwrap_or_default();
    let seed = f.seed.unwrap_or(DEFAULT_RUN_SEED);
    if let Some(file) = target.as_deref()
        && file.extension().and_then(|e| e.to_str()) == Some("wasm")
        && file.is_file()
        && let Ok(bytes) = std::fs::read(file)
        && is_wasm_component(&bytes)
    {
        return cmd_run_component_file(
            file,
            function.as_deref(),
            &args,
            &f.plate_args,
            seed,
            f.fuel,
            f.fs_root.as_deref(),
            fs_read_only,
            release,
            json,
        );
    }
    if let Some(file) = target.as_deref()
        && file.extension().and_then(|e| e.to_str()) == Some("trn")
        && file.is_file()
    {
        let Some(fn_name) = function.as_deref() else {
            bail!("--fn <FUNCTION> is required when running a raw '.trn' file");
        };
        let parsed_args = parse_i64_args(&args)?;
        cmd_run_self_hosted(
            file,
            f.spec.as_deref(),
            fn_name,
            &parsed_args,
            seed,
            f.fuel.unwrap_or(1_000_000),
            release,
            json,
        )
    } else {
        cmd_run_plate(
            target.as_deref(),
            function.as_deref(),
            &args,
            &f.plate_args,
            seed,
            f.fuel,
            json,
            f.fs_root.as_deref(),
            fs_read_only,
            release,
        )
    }
}
