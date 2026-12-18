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

use cli::init_cmd::{cmd_compose_plate, cmd_init, cmd_run_component_file, cmd_std_list};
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
    cmd_doc, cmd_graph, cmd_lint, cmd_openapi, cmd_test, cmd_verify, cmd_wit, default_plates_root,
    parse_i64_args,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use terrane::spec::resolve_spec_module_path;
use terrane::wasm::{SmtMode, is_wasm_component};

#[derive(Default)]
struct CliFields {
    pos: std::vec::IntoIter<String>,
    flags: u64,
    vals: BTreeMap<u8, String>,
    lists: BTreeMap<u8, Vec<String>>,
}

impl CliFields {
    fn has(&self, tag: u8) -> bool {
        (self.flags & (1u64 << u32::from(tag))) != 0
    }
    fn opt_path(&mut self) -> Option<PathBuf> {
        self.pos.next().map(PathBuf::from)
    }
    fn next_path(&mut self, label: &str) -> Result<PathBuf> {
        self.opt_path().with_context(|| format!("missing {label}"))
    }
    fn str(&self, tag: u8) -> Option<&str> {
        self.vals.get(&tag).map(String::as_str)
    }
    fn path(&self, tag: u8) -> Option<PathBuf> {
        self.vals.get(&tag).map(PathBuf::from)
    }
    fn parse<T: std::str::FromStr>(&self, tag: u8, flag: &str) -> Result<Option<T>>
    where
        T::Err: std::fmt::Display,
    {
        self.str(tag)
            .map(|v| {
                v.parse()
                    .map_err(|e| anyhow::anyhow!("invalid {flag} '{v}': {e}"))
            })
            .transpose()
    }
    fn list(&self, tag: u8) -> &[String] {
        self.lists.get(&tag).map_or(&[], Vec::as_slice)
    }
    fn z3_bin(&self) -> String {
        self.str(10).unwrap_or("z3").to_owned()
    }
    fn plates_or_default(&self) -> PathBuf {
        self.path(19).unwrap_or_else(|| PathBuf::from("plates"))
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
                    12 | 20 | 32 => f.lists.entry(tag).or_default().push(val),
                    10 | 11 | 13..=19 | 21 | 25..=28 | 30 | 33 => {
                        f.vals.insert(tag, val);
                    }
                    other => bail!("unknown CLI TLV tag {other}"),
                }
            }
            f.pos = pos.into_iter();
            Ok(CliOutcome::Command(cmd_id, Box::new(f)))
        }
        other => bail!("cli.wasm::parse_argv returned unknown status {other}"),
    }
}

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
            let (file, z3) = (f.next_path("<file>")?, f.z3_bin());
            let mode = if f.has(4) {
                SmtMode::Checked
            } else {
                f.parse(11, "--smt-mode")?.unwrap_or(SmtMode::Int)
            };
            cmd_prove_self_hosted(&file, json, z3, mode, f.list(12), f.has(5))
        }
        3 => cmd_graph(&f.next_path("<file>")?, json),
        4 => cmd_emit_self_hosted(
            &f.next_path("<file>")?,
            f.path(13).as_deref(),
            &f.path(14).context("missing --out")?,
            f.has(31),
            f.has(6),
            f.has(29),
            f.has(34),
        ),
        5 => cmd_build_plate(
            f.opt_path().as_deref(),
            f.path(14).as_deref(),
            f.has(31),
            f.has(6),
            f.has(29),
            f.has(34),
            f.has(7),
            f.z3_bin(),
            json,
        ),
        6 => dispatch_run(f, json),
        7 => {
            let mode = f
                .has(4)
                .then_some(SmtMode::Checked)
                .or(f.parse(11, "--smt-mode")?);
            let spec_path = f.opt_path().unwrap_or_else(default_plates_root);
            let target = f
                .opt_path()
                .unwrap_or_else(|| resolve_spec_module_path(&spec_path));
            let z3 = f.z3_bin();
            if f.has(3) {
                cmd_verify_self_hosted(&spec_path, &target, json, z3, mode)
            } else {
                let seed = f.parse(16, "--seed")?.unwrap_or(DEFAULT_VERIFY_SEED);
                cmd_verify(&spec_path, &target, json, z3, seed, mode)
            }
        }
        8 => cmd_bootstrap(
            &f.path(18)
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn")),
            &f.path(14)
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn/bootstrap")),
            f.has(8),
        ),
        9 => cmd_wit(&f.next_path("<spec>")?),
        10 => cmd_doc(
            &f.opt_path().unwrap_or_else(default_plates_root),
            &f.path(14).context("missing --out")?,
            f.path(30).as_deref(),
            json,
        ),
        11 => cmd_lex(&f.next_path("<file>")?, json),
        12 => cmd_parse(&f.next_path("<file>")?, json),
        13..=24 => dispatch_ext_command(cmd_id, f, json),
        other => bail!("unknown command id {other}"),
    }
}

fn dispatch_ext_command(cmd_id: u8, mut f: CliFields, json: bool) -> Result<()> {
    match cmd_id {
        13 => {
            let (name, dir) = (
                f.pos.next().context("missing <name>")?,
                f.plates_or_default(),
            );
            cmd_plate_inspect(&name, &dir, json)
        }
        14 => {
            let (name, dir, z3) = (
                f.pos.next().context("missing <name>")?,
                f.plates_or_default(),
                f.z3_bin(),
            );
            cmd_plate_verify(&name, &dir, z3, json)
        }
        15 => mcp::serve_stdio(),
        16 => {
            let mode = if f.has(22) {
                1
            } else if f.has(23) {
                2
            } else {
                0
            };
            cmd_init(f.pos.next().as_deref(), mode, f.has(24), json)
        }
        17 => cmd_std_list(f.pos.next().as_deref(), f.path(19).as_deref(), json),
        18 => cmd_test(
            f.opt_path().as_deref(),
            f.str(25),
            f.path(19).as_deref(),
            f.z3_bin(),
            f.parse(16, "--seed")?.unwrap_or(DEFAULT_VERIFY_SEED),
            json,
        ),
        19 => cmd_serve(
            f.opt_path().as_deref(),
            f.str(26).map(str::to_owned),
            f.parse(27, "--port")?,
            f.has(7),
            f.z3_bin(),
            f.path(21).as_deref(),
            f.has(9),
            f.has(29),
        ),
        20 => {
            let core_only = match f.str(28).unwrap_or("wasm") {
                "core" => true,
                "wasm" => false,
                other => bail!("invalid --profile '{other}'"),
            };
            cmd_lint(
                &f.pos.map(PathBuf::from).collect::<Vec<_>>(),
                core_only,
                json,
            )
        }
        21 => cmd_openapi(f.opt_path().as_deref(), f.path(14).as_deref()),
        22 => cmd_compose_plate(
            &f.next_path("<consumer.wasm>")?,
            f.list(32),
            &f.path(14).context("missing --out")?,
            json,
        ),
        23 => cmd_pull_plate(
            &f.pos.next().context("missing <oci-ref>")?,
            f.str(33),
            f.path(14).as_deref(),
            json,
        ),
        24 => {
            let (plate, oci_ref) = (
                f.pos.next().context("missing <plate>")?,
                f.pos.next().context("missing <oci-ref>")?,
            );
            cmd_push_plate(&plate, &oci_ref, f.path(19).as_deref(), f.has(31), json)
        }
        other => bail!("unknown command id {other}"),
    }
}

fn dispatch_run(mut f: CliFields, json: bool) -> Result<()> {
    let (fs_read_only, release) = (f.has(9), f.has(29));
    let target = f.pos.next().map(PathBuf::from);
    let function = f.list(12).last().map(String::as_str);
    let args = f.str(15).unwrap_or("");
    let seed = f.parse(16, "--seed")?.unwrap_or(DEFAULT_RUN_SEED);
    let fuel = f.parse(17, "--fuel")?;
    let fs_root = f.path(21);
    if let Some(file) = target.as_deref()
        && file.extension().and_then(|e| e.to_str()) == Some("wasm")
        && file.is_file()
        && std::fs::read(file).is_ok_and(|b| is_wasm_component(&b))
    {
        return cmd_run_component_file(
            file,
            function,
            args,
            f.list(20),
            seed,
            fuel,
            fs_root.as_deref(),
            fs_read_only,
            release,
            json,
        );
    }
    if let Some(file) = target.as_deref()
        && file.extension().and_then(|e| e.to_str()) == Some("trn")
        && file.is_file()
    {
        let fn_name =
            function.context("--fn <FUNCTION> is required when running a raw '.trn' file")?;
        cmd_run_self_hosted(
            file,
            f.path(13).as_deref(),
            fn_name,
            &parse_i64_args(args)?,
            seed,
            fuel.unwrap_or(1_000_000),
            release,
            json,
        )
    } else {
        cmd_run_plate(
            target.as_deref(),
            function,
            args,
            f.list(20),
            seed,
            fuel,
            json,
            fs_root.as_deref(),
            fs_read_only,
            release,
        )
    }
}
