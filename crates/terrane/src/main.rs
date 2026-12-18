//! `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.

mod cli;

use anyhow::{Context, Result, bail};
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{WasmArg, call_cli_bytes};

const DEFAULT_RUN_SEED: u64 = 0x5EED_CAFE_1234_5678;
const DEFAULT_VERIFY_SEED: u64 = 0x7E44_A4E0_0000_0001;
const CLI_BRIDGE_FUEL: u64 = 5_000_000;

enum CliOutcome {
    Command(u8, Box<CliFields>),
    Print(String),
    UsageError(String),
}

#[derive(Default)]
struct CliFields {
    pos: std::vec::IntoIter<String>,
    flags: u64,
    z3: Option<String>,
    smt_mode: Option<SmtMode>,
    fns: Vec<String>,
    spec: Option<PathBuf>,
    out: Option<PathBuf>,
    args: Option<String>,
    seed: Option<u64>,
    fuel: Option<u64>,
    compiler_dir: Option<PathBuf>,
    plates_dir: Option<PathBuf>,
    plate_args: Vec<String>,
    fs_root: Option<PathBuf>,
    filter: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    profile: Option<LintProfile>,
    logo: Option<PathBuf>,
    deps: Vec<String>,
    hash: Option<String>,
}

impl CliFields {
    fn has(&self, tag: u8) -> bool {
        (self.flags & (1u64 << u32::from(tag))) != 0
    }
    fn next_path(&mut self, label: &str) -> Result<PathBuf> {
        self.pos
            .next()
            .map(PathBuf::from)
            .with_context(|| format!("missing {label}"))
    }
    fn z3_bin(&mut self) -> String {
        self.z3.take().unwrap_or_else(|| "z3".to_owned())
    }
}

fn parse_cli_argv(raw_args: &[String]) -> Result<CliOutcome> {
    let argv_nul = raw_args.join("\0");
    let bytes = call_cli_bytes(
        "parse_argv",
        &[
            WasmArg::Bytes(argv_nul.as_bytes()),
            WasmArg::Bytes(env!("CARGO_PKG_VERSION").as_bytes()),
        ],
        CLI_BRIDGE_FUEL,
    )
    .context("self-hosted cli.wasm::parse_argv failed")?;
    let Some((&status, rest)) = bytes.split_first() else {
        bail!("cli.wasm::parse_argv returned empty output");
    };
    match status {
        1 => Ok(CliOutcome::Print(
            String::from_utf8_lossy(rest).into_owned(),
        )),
        2 => Ok(CliOutcome::UsageError(
            String::from_utf8_lossy(rest).into_owned(),
        )),
        0 => {
            let mut r = TlvReader::new(rest, "parse_argv");
            let cmd_id = r.read_u8()?;
            let (mut pos, mut f) = (Vec::new(), CliFields::default());
            while r.remaining() > 0 {
                let (tag, val) = (r.read_u8()?, r.read_str()?);
                match tag {
                    1 => pos.push(val),
                    2..=9 | 22..=24 | 29 | 31 | 34 => f.flags |= 1u64 << u32::from(tag),
                    10 => f.z3 = Some(val),
                    11 => f.smt_mode = Some(val.parse().map_err(anyhow::Error::msg)?),
                    12 => f.fns.push(val),
                    13 => f.spec = Some(PathBuf::from(val)),
                    14 => f.out = Some(PathBuf::from(val)),
                    15 => f.args = Some(val),
                    16 => {
                        f.seed = Some(
                            val.parse()
                                .with_context(|| format!("invalid --seed '{val}'"))?,
                        );
                    }
                    17 => {
                        f.fuel = Some(
                            val.parse()
                                .with_context(|| format!("invalid --fuel '{val}'"))?,
                        );
                    }
                    18 => f.compiler_dir = Some(PathBuf::from(val)),
                    19 => f.plates_dir = Some(PathBuf::from(val)),
                    20 => f.plate_args.push(val),
                    21 => f.fs_root = Some(PathBuf::from(val)),
                    25 => f.filter = Some(val),
                    26 => f.host = Some(val),
                    27 => {
                        f.port = Some(
                            val.parse()
                                .with_context(|| format!("invalid --port '{val}'"))?,
                        );
                    }
                    28 => {
                        f.profile = Some(match val.as_str() {
                            "core" => LintProfile::Core,
                            "wasm" => LintProfile::Wasm,
                            other => bail!("invalid --profile '{other}'"),
                        });
                    }
                    30 => f.logo = Some(PathBuf::from(val)),
                    32 => f.deps.push(val),
                    33 => f.hash = Some(val),
                    other => bail!("unknown CLI TLV tag {other}"),
                }
            }
            f.pos = pos.into_iter();
            Ok(CliOutcome::Command(cmd_id, Box::new(f)))
        }
        other => bail!("cli.wasm::parse_argv returned unknown status {other}"),
    }
}
use cli::init_cmd::{InitMode, cmd_compose_plate, cmd_init, cmd_run_component_file, cmd_std_list};
use cli::mcp;
use cli::plate_cmd::{
    cmd_bootstrap, cmd_build_plate, cmd_plate_inspect, cmd_plate_verify, cmd_pull_plate,
    cmd_push_plate, cmd_run_plate, cmd_serve,
};
use cli::self_host_cmd::{
    cmd_check_self_hosted, cmd_emit_self_hosted, cmd_lex, cmd_parse, cmd_prove_self_hosted,
    cmd_run_self_hosted, cmd_verify_self_hosted,
};
use cli::spec_cmd::{
    LintProfile, cmd_doc, cmd_graph, cmd_lint, cmd_openapi, cmd_test, cmd_verify, cmd_wit,
    default_plates_root, parse_i64_args, resolve_trn_companion,
};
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
                cmd_verify(
                    &spec_path,
                    &target,
                    json,
                    z3,
                    f.seed.unwrap_or(DEFAULT_VERIFY_SEED),
                    mode,
                )
            }
        }
        8 => {
            let cdir = f
                .compiler_dir
                .take()
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn"));
            let out = f
                .out
                .take()
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn/bootstrap"));
            cmd_bootstrap(&cdir, &out, f.has(8))
        }
        9 => cmd_wit(&f.next_path("<spec>")?),
        10 => {
            let plates = f.pos.next().map_or_else(default_plates_root, PathBuf::from);
            cmd_doc(
                &plates,
                &f.out.context("missing --out")?,
                f.logo.as_deref(),
                json,
            )
        }
        11 => cmd_lex(&f.next_path("<file>")?, json),
        12 => cmd_parse(&f.next_path("<file>")?, json),
        13..=24 => dispatch_ext_command(cmd_id, f, json),
        other => bail!("unknown command id {other}"),
    }
}

fn dispatch_ext_command(cmd_id: u8, mut f: CliFields, json: bool) -> Result<()> {
    match cmd_id {
        13 => cmd_plate_inspect(
            &f.pos.next().context("missing <name>")?,
            &f.plates_dir.unwrap_or_else(|| PathBuf::from("plates")),
            json,
        ),
        14 => {
            let name = f.pos.next().context("missing <name>")?;
            let dir = f
                .plates_dir
                .take()
                .unwrap_or_else(|| PathBuf::from("plates"));
            let z3 = f.z3_bin();
            cmd_plate_verify(&name, &dir, z3, json)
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
            cmd_test(
                target.as_deref(),
                f.filter.as_deref(),
                f.plates_dir.as_deref(),
                z3,
                f.seed.unwrap_or(DEFAULT_VERIFY_SEED),
                json,
            )
        }
        19 => {
            let target = f.pos.next().map(PathBuf::from);
            let (z3, host) = (f.z3_bin(), f.host.take());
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
        20 => cmd_lint(
            &f.pos.map(PathBuf::from).collect::<Vec<_>>(),
            f.profile.unwrap_or(LintProfile::Wasm),
            json,
        ),
        21 => cmd_openapi(f.pos.next().map(PathBuf::from).as_deref(), f.out.as_deref()),
        22 => cmd_compose_plate(
            &f.next_path("<consumer.wasm>")?,
            &f.deps,
            &f.out.context("missing --out")?,
            json,
        ),
        23 => cmd_pull_plate(
            &f.pos.next().context("missing <oci-ref>")?,
            f.hash.as_deref(),
            f.out.as_deref(),
            json,
        ),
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
        && std::fs::read(file).is_ok_and(|b| is_wasm_component(&b))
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
        let fn_name = function
            .as_deref()
            .context("--fn <FUNCTION> is required when running a raw '.trn' file")?;
        cmd_run_self_hosted(
            file,
            f.spec.as_deref(),
            fn_name,
            &parse_i64_args(&args)?,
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
