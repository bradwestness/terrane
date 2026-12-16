//! Thin host bridge into Terrane's self-hosted `plates/cli` WebAssembly binary (`cli.wasm`),
//! executing CLI argument routing (`parse_argv`) and JSON-RPC 2.0 / MCP framing (`mcp_route_line`,
//! `mcp_wrap_tool_result`) inside Wasmtime with zero `clap` or manual JSON-RPC boilerplate.

use crate::cli::init_cmd::InitMode;
use crate::cli::plate_cmd::PlateAction;
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, SmtMode, run_wasm_with_bytes_slices,
};

const DEFAULT_RUN_SEED: u64 = 0x5EED_CAFE_1234_5678;
const DEFAULT_VERIFY_SEED: u64 = 0x7E44_A4E0_0000_0001;

pub(crate) enum CliOutcome {
    Command(Command),
    Print(String),
    UsageError(String),
}

pub(crate) enum Command {
    Check {
        file: PathBuf,
        json: bool,
    },
    Prove {
        file: PathBuf,
        json: bool,
        z3: String,
        smt_mode: Option<SmtMode>,
        overflow: bool,
        fn_filter: Vec<String>,
        no_cache: bool,
    },
    Graph {
        file: PathBuf,
        json: bool,
    },
    Emit {
        file: PathBuf,
        spec: Option<PathBuf>,
        out: PathBuf,
        aot: bool,
    },
    Build {
        target: Option<PathBuf>,
        out: Option<PathBuf>,
        aot: bool,
        verify: bool,
        z3: String,
        json: bool,
    },
    Run {
        target: Option<PathBuf>,
        spec: Option<PathBuf>,
        function: Option<String>,
        args: String,
        seed: u64,
        fuel: Option<u64>,
        json: bool,
        plate_args: Vec<String>,
        fs_root: Option<PathBuf>,
        fs_read_only: bool,
    },
    Verify {
        spec: Option<PathBuf>,
        file: Option<PathBuf>,
        json: bool,
        z3: String,
        seed: u64,
        smt_mode: Option<SmtMode>,
        overflow: bool,
        self_hosted: bool,
    },
    Bootstrap {
        compiler_dir: PathBuf,
        out: PathBuf,
        check: bool,
    },
    Wit {
        spec: PathBuf,
    },
    Doc {
        plates_dir: Option<PathBuf>,
        out: PathBuf,
        json: bool,
    },
    Lex {
        file: PathBuf,
        json: bool,
    },
    Parse {
        file: PathBuf,
        json: bool,
    },
    Plate {
        action: PlateAction,
    },
    Mcp,
    Init {
        name: Option<String>,
        mode: InitMode,
        force: bool,
        json: bool,
    },
    StdList {
        filter: Option<String>,
        plates_dir: Option<PathBuf>,
        json: bool,
    },
}

pub(crate) enum McpRouteAction {
    Ignore,
    Respond(String),
    Dispatch {
        tool_id: u8,
        id_raw: String,
        args_json: String,
    },
}

fn cli_run_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 5_000_000,
        ..RunConfig::default()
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
    let res = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "parse_argv",
        &[&argv_nul, version],
        &[],
        OutputKind::Bytes,
        &cli_run_cfg(),
    )
    .context("self-hosted cli.wasm::parse_argv failed")?;
    let bytes = res
        .output_bytes
        .ok_or_else(|| anyhow::anyhow!("cli.wasm::parse_argv returned no bytes"))?;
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
        0 => decode_command_tlv(rest).map(CliOutcome::Command),
        other => bail!("cli.wasm::parse_argv returned unknown status {other}"),
    }
}

/// Routes a JSON-RPC 2.0 line through self-hosted `cli.wasm::mcp_route_line`.
pub(crate) fn mcp_route_line_wasm(line: &[u8]) -> Result<McpRouteAction> {
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    let res = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "mcp_route_line",
        &[line, version],
        &[],
        OutputKind::Bytes,
        &cli_run_cfg(),
    )
    .context("self-hosted cli.wasm::mcp_route_line failed")?;
    let bytes = res
        .output_bytes
        .ok_or_else(|| anyhow::anyhow!("cli.wasm::mcp_route_line returned no bytes"))?;
    let Some((&act, rest)) = bytes.split_first() else {
        bail!("cli.wasm::mcp_route_line returned empty output");
    };
    match act {
        0 => Ok(McpRouteAction::Ignore),
        1 => Ok(McpRouteAction::Respond(
            String::from_utf8(rest.to_vec()).context("non-UTF-8 MCP response")?,
        )),
        2 => decode_mcp_dispatch(rest),
        other => bail!("cli.wasm::mcp_route_line returned unknown action {other}"),
    }
}

/// Serializes an MCP `tools/call` response envelope via `cli.wasm::mcp_wrap_tool_result`.
pub(crate) fn mcp_wrap_tool_result_wasm(
    id_raw: &str,
    payload_text: &str,
    is_error: bool,
) -> Result<String> {
    let res = run_wasm_with_bytes_slices(
        BOOTSTRAP_CLI_WASM,
        "mcp_wrap_tool_result",
        &[id_raw.as_bytes(), payload_text.as_bytes()],
        &[i64::from(is_error)],
        OutputKind::Bytes,
        &cli_run_cfg(),
    )
    .context("self-hosted cli.wasm::mcp_wrap_tool_result failed")?;
    let bytes = res
        .output_bytes
        .ok_or_else(|| anyhow::anyhow!("cli.wasm::mcp_wrap_tool_result returned no bytes"))?;
    String::from_utf8(bytes).context("non-UTF-8 wrapped MCP tool result")
}

fn read_u32_le(buf: &[u8], pos: &mut usize) -> Result<usize> {
    let end = pos
        .checked_add(4)
        .ok_or_else(|| anyhow::anyhow!("TLV offset overflow"))?;
    let slice = buf
        .get(*pos..end)
        .ok_or_else(|| anyhow::anyhow!("truncated TLV length"))?;
    *pos = end;
    let val = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
    Ok(usize::try_from(val).unwrap_or(0))
}

fn read_len_prefixed_str(buf: &[u8], pos: &mut usize) -> Result<String> {
    let len = read_u32_le(buf, pos)?;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| anyhow::anyhow!("TLV length overflow"))?;
    let slice = buf
        .get(*pos..end)
        .ok_or_else(|| anyhow::anyhow!("truncated TLV payload"))?;
    *pos = end;
    String::from_utf8(slice.to_vec()).context("non-UTF-8 TLV payload")
}

fn decode_mcp_dispatch(rest: &[u8]) -> Result<McpRouteAction> {
    let Some((&tool_id, body)) = rest.split_first() else {
        bail!("truncated MCP dispatch payload");
    };
    let mut pos = 0usize;
    let id_raw = read_len_prefixed_str(body, &mut pos)?;
    let args_json = read_len_prefixed_str(body, &mut pos)?;
    Ok(McpRouteAction::Dispatch {
        tool_id,
        id_raw,
        args_json,
    })
}

#[derive(Default)]
struct RawFields {
    pos: Vec<String>,
    flags: u32,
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
}

impl RawFields {
    fn has(&self, tag: u8) -> bool {
        (self.flags & (1u32 << u32::from(tag))) != 0
    }
}

fn decode_command_tlv(rest: &[u8]) -> Result<Command> {
    let Some((&cmd_id, body)) = rest.split_first() else {
        bail!("truncated TLV command id");
    };
    let mut f = RawFields::default();
    let mut pos = 0usize;
    while pos < body.len() {
        let tag = body[pos];
        pos += 1;
        let val = read_len_prefixed_str(body, &mut pos)?;
        match tag {
            1 => f.pos.push(val),
            2..=9 | 22..=24 => f.flags |= 1u32 << u32::from(tag),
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
            other => bail!("unknown CLI TLV tag {other}"),
        }
    }
    build_command(cmd_id, f)
}

fn next_path(pos: &mut std::vec::IntoIter<String>, label: &str) -> Result<PathBuf> {
    pos.next()
        .map(PathBuf::from)
        .with_context(|| format!("missing {label}"))
}

fn build_command(cmd_id: u8, mut f: RawFields) -> Result<Command> {
    let (json, self_hosted, overflow, no_cache, aot, verify, check, fs_read_only) = (
        f.has(2),
        f.has(3),
        f.has(4),
        f.has(5),
        f.has(6),
        f.has(7),
        f.has(8),
        f.has(9),
    );
    let mut pos = std::mem::take(&mut f.pos).into_iter();
    let z3 = f.z3.take().unwrap_or_else(|| "z3".to_owned());
    Ok(match cmd_id {
        1 => Command::Check {
            file: next_path(&mut pos, "<file>")?,
            json,
        },
        2 => Command::Prove {
            file: next_path(&mut pos, "<file>")?,
            json,
            z3,
            smt_mode: f.smt_mode,
            overflow,
            fn_filter: f.fns,
            no_cache,
        },
        3 => Command::Graph {
            file: next_path(&mut pos, "<file>")?,
            json,
        },
        4 => Command::Emit {
            file: next_path(&mut pos, "<file>")?,
            spec: f.spec,
            out: f.out.context("missing --out")?,
            aot,
        },
        5 => Command::Build {
            target: pos.next().map(PathBuf::from),
            out: f.out,
            aot,
            verify,
            z3,
            json,
        },
        6 => build_run_command(&mut pos, f, json, fs_read_only),
        7 => Command::Verify {
            spec: pos.next().map(PathBuf::from),
            file: pos.next().map(PathBuf::from),
            json,
            z3,
            seed: f.seed.unwrap_or(DEFAULT_VERIFY_SEED),
            smt_mode: f.smt_mode,
            overflow,
            self_hosted,
        },
        8 => Command::Bootstrap {
            compiler_dir: f
                .compiler_dir
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn")),
            out: f
                .out
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn/bootstrap")),
            check,
        },
        9 => Command::Wit {
            spec: next_path(&mut pos, "<spec>")?,
        },
        10 => Command::Doc {
            plates_dir: pos.next().map(PathBuf::from),
            out: f.out.context("missing --out")?,
            json,
        },
        11 => Command::Lex {
            file: next_path(&mut pos, "<file>")?,
            json,
        },
        12 => Command::Parse {
            file: next_path(&mut pos, "<file>")?,
            json,
        },
        13 | 14 => Command::Plate {
            action: build_plate_action(
                cmd_id,
                pos.next().context("missing <name>")?,
                f.plates_dir,
                z3,
                json,
            ),
        },
        15 => Command::Mcp,
        16 | 17 => build_init_or_std_command(cmd_id, &mut pos, &f, json),
        other => bail!("unknown command id {other}"),
    })
}

fn build_init_or_std_command(
    cmd_id: u8,
    pos: &mut std::vec::IntoIter<String>,
    f: &RawFields,
    json: bool,
) -> Command {
    if cmd_id == 16 {
        let mode = if f.has(22) {
            InitMode::Lib
        } else if f.has(23) {
            InitMode::Workspace
        } else {
            InitMode::App
        };
        Command::Init {
            name: pos.next(),
            mode,
            force: f.has(24),
            json,
        }
    } else {
        Command::StdList {
            filter: pos.next(),
            plates_dir: f.plates_dir.clone(),
            json,
        }
    }
}

fn build_run_command(
    pos: &mut std::vec::IntoIter<String>,
    f: RawFields,
    json: bool,
    fs_read_only: bool,
) -> Command {
    Command::Run {
        target: pos.next().map(PathBuf::from),
        spec: f.spec,
        function: f.fns.into_iter().last(),
        args: f.args.unwrap_or_default(),
        seed: f.seed.unwrap_or(DEFAULT_RUN_SEED),
        fuel: f.fuel,
        json,
        plate_args: f.plate_args,
        fs_root: f.fs_root,
        fs_read_only,
    }
}

fn build_plate_action(
    cmd_id: u8,
    name: String,
    plates_dir: Option<PathBuf>,
    z3: String,
    json: bool,
) -> PlateAction {
    let plates_dir = plates_dir.unwrap_or_else(|| PathBuf::from("plates"));
    if cmd_id == 13 {
        PlateAction::Inspect {
            name,
            plates_dir,
            json,
        }
    } else {
        PlateAction::Verify {
            name,
            plates_dir,
            z3,
            json,
        }
    }
}
