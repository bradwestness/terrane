//! Thin host bridge into Terrane's self-hosted `plates/cli` WebAssembly binary (`cli.wasm`),
//! executing CLI argument routing (`parse_argv`) inside Wasmtime and returning the decoded
//! command ID and parsed TLV fields directly for dispatch.

use crate::cli::spec_cmd::LintProfile;
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{SmtMode, WasmArg, call_cli_bytes};

pub(crate) const DEFAULT_RUN_SEED: u64 = 0x5EED_CAFE_1234_5678;
pub(crate) const DEFAULT_VERIFY_SEED: u64 = 0x7E44_A4E0_0000_0001;
pub(crate) const CLI_BRIDGE_FUEL: u64 = 5_000_000;

pub(crate) enum CliOutcome {
    Command(u8, Box<CliFields>),
    Print(String),
    UsageError(String),
}

#[derive(Default)]
pub(crate) struct CliFields {
    pub(crate) pos: std::vec::IntoIter<String>,
    pub(crate) flags: u64,
    pub(crate) z3: Option<String>,
    pub(crate) smt_mode: Option<SmtMode>,
    pub(crate) fns: Vec<String>,
    pub(crate) spec: Option<PathBuf>,
    pub(crate) out: Option<PathBuf>,
    pub(crate) args: Option<String>,
    pub(crate) seed: Option<u64>,
    pub(crate) fuel: Option<u64>,
    pub(crate) compiler_dir: Option<PathBuf>,
    pub(crate) plates_dir: Option<PathBuf>,
    pub(crate) plate_args: Vec<String>,
    pub(crate) fs_root: Option<PathBuf>,
    pub(crate) filter: Option<String>,
    pub(crate) host: Option<String>,
    pub(crate) port: Option<u16>,
    pub(crate) profile: Option<LintProfile>,
    pub(crate) logo: Option<PathBuf>,
    pub(crate) deps: Vec<String>,
    pub(crate) hash: Option<String>,
}

impl CliFields {
    pub(crate) fn has(&self, tag: u8) -> bool {
        (self.flags & (1u64 << u32::from(tag))) != 0
    }

    pub(crate) fn next_path(&mut self, label: &str) -> Result<PathBuf> {
        self.pos
            .next()
            .map(PathBuf::from)
            .with_context(|| format!("missing {label}"))
    }

    pub(crate) fn z3_bin(&mut self) -> String {
        self.z3.take().unwrap_or_else(|| "z3".to_owned())
    }
}

/// Routes `raw_args` (excluding `argv[0]`) through self-hosted `cli.wasm::parse_argv`.
pub(crate) fn parse_cli_argv(raw_args: &[String]) -> Result<CliOutcome> {
    let mut argv_nul = Vec::new();
    for (i, arg) in raw_args.iter().enumerate() {
        if i > 0 {
            argv_nul.push(0);
        }
        argv_nul.extend_from_slice(arg.as_bytes());
    }
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    let bytes = call_cli_bytes(
        "parse_argv",
        &[WasmArg::Bytes(&argv_nul), WasmArg::Bytes(version)],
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
        0 => decode_command_tlv(rest).map(|(id, f)| CliOutcome::Command(id, Box::new(f))),
        other => bail!("cli.wasm::parse_argv returned unknown status {other}"),
    }
}

fn decode_command_tlv(rest: &[u8]) -> Result<(u8, CliFields)> {
    let mut r = TlvReader::new(rest, "parse_argv");
    let cmd_id = r.read_u8()?;
    let mut pos = Vec::new();
    let mut f = CliFields::default();
    while r.remaining() > 0 {
        let tag = r.read_u8()?;
        let val = r.read_str()?;
        match tag {
            1 => pos.push(val),
            2..=9 | 22..=24 | 29 | 31 | 34 => f.flags |= 1u64 << u32::from(tag),
            10 => f.z3 = Some(val),
            11 => f.smt_mode = Some(val.parse::<SmtMode>().map_err(anyhow::Error::msg)?),
            12 => f.fns.push(val),
            13 => f.spec = Some(PathBuf::from(val)),
            14 => f.out = Some(PathBuf::from(val)),
            15 => f.args = Some(val),
            16 => {
                f.seed = Some(
                    val.parse::<u64>()
                        .with_context(|| format!("invalid --seed value '{val}'"))?,
                );
            }
            17 => {
                f.fuel = Some(
                    val.parse::<u64>()
                        .with_context(|| format!("invalid --fuel value '{val}'"))?,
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
                    val.parse::<u16>()
                        .with_context(|| format!("invalid --port value '{val}'"))?,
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
    Ok((cmd_id, f))
}
