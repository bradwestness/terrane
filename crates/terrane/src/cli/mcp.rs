//! Minimal JSON-RPC 2.0 stdio MCP compiler oracle host bridge.
//!
//! All JSON-RPC 2.0 parsing, `initialize` / `tools/list` handling, error-code framing,
//! tool lookup, and MCP result envelope serialization execute inside Terrane's self-hosted
//! `plates/cli/.trn/bootstrap/cli.wasm` (`cli/mcp/proto`).

use crate::cli::cli_bridge::CLI_BRIDGE_FUEL;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::io::{self, BufRead, Write};
use terrane::ir::{GraphStore, format_module};
use terrane::smt::Z3Config;
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, RunConfig, SmtMode, WasmArg, call_cli_bytes,
    parse_function, parse_module, run_compile_verify_self_hosted, run_wasm,
};

enum McpRouteAction {
    Ignore,
    Respond(String),
    Dispatch {
        tool_id: u8,
        id_raw: String,
        args_json: String,
    },
}

fn mcp_route_line_wasm(line: &[u8]) -> Result<McpRouteAction> {
    let bytes = call_cli_bytes(
        "mcp_route_line",
        &[
            WasmArg::Bytes(line),
            WasmArg::Bytes(env!("CARGO_PKG_VERSION").as_bytes()),
        ],
        CLI_BRIDGE_FUEL,
    )
    .context("self-hosted cli.wasm::mcp_route_line failed")?;
    let Some((&act, rest)) = bytes.split_first() else {
        bail!("cli.wasm::mcp_route_line returned empty output");
    };
    match act {
        0 => Ok(McpRouteAction::Ignore),
        1 => Ok(McpRouteAction::Respond(
            String::from_utf8(rest.to_vec()).context("non-UTF-8 MCP response")?,
        )),
        2 => {
            let mut r = TlvReader::new(rest, "mcp_route_line");
            Ok(McpRouteAction::Dispatch {
                tool_id: r.read_u8()?,
                id_raw: r.read_str()?,
                args_json: r.read_str()?,
            })
        }
        other => bail!("cli.wasm::mcp_route_line returned unknown action {other}"),
    }
}

fn mcp_wrap_tool_result_wasm(id_raw: &str, payload_text: &str, is_error: bool) -> Result<String> {
    let bytes = call_cli_bytes(
        "mcp_wrap_tool_result",
        &[
            WasmArg::Bytes(id_raw.as_bytes()),
            WasmArg::Bytes(payload_text.as_bytes()),
            WasmArg::Scalar(i64::from(is_error)),
        ],
        CLI_BRIDGE_FUEL,
    )
    .context("self-hosted cli.wasm::mcp_wrap_tool_result failed")?;
    String::from_utf8(bytes).context("non-UTF-8 wrapped MCP tool result")
}

struct OracleState {
    graph: GraphStore,
}

impl OracleState {
    fn new() -> Self {
        Self {
            graph: GraphStore::new("workspace"),
        }
    }

    fn handle_line(&mut self, line: &str) -> Option<String> {
        let action = match mcp_route_line_wasm(line.as_bytes()) {
            Ok(act) => act,
            Err(e) => {
                return Some(
                    serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": null,
                        "error": { "code": -32603, "message": format!("cli.wasm error: {e}") }
                    })
                    .to_string(),
                );
            }
        };

        match action {
            McpRouteAction::Ignore => None,
            McpRouteAction::Respond(resp_json) => Some(resp_json),
            McpRouteAction::Dispatch {
                tool_id,
                id_raw,
                args_json,
            } => {
                let args: Value = match serde_json::from_str::<Value>(&args_json) {
                    Ok(v) if v.is_object() => v,
                    _ => {
                        return Some(
                            serde_json::json!({
                                "jsonrpc": "2.0",
                                "id": serde_json::from_str::<Value>(&id_raw).unwrap_or(Value::Null),
                                "error": { "code": -32602, "message": "tools/call 'arguments' must be an object" }
                            })
                            .to_string(),
                        );
                    }
                };
                let payload = match tool_id {
                    1 => self.tool_graph_put(&args),
                    2 => self.tool_graph_snapshot(),
                    3 => self.tool_check(),
                    4 => self.tool_prove(&args),
                    5 => crate::cli::mcp_files::tool_prove_fn(&args),
                    6 => self.tool_verify_spec(&args),
                    7 => crate::cli::mcp_files::tool_verify_file(&args),
                    8 => self.tool_run(&args),
                    9 => Self::tool_std_catalog(&args),
                    other => Err(format!("unknown tool id {other}")),
                };
                let (text, is_error) = match payload {
                    Ok(val) => (
                        serde_json::to_string_pretty(&val).unwrap_or_default(),
                        false,
                    ),
                    Err(msg) => (msg, true),
                };
                mcp_wrap_tool_result_wasm(&id_raw, &text, is_error).ok()
            }
        }
    }

    fn tool_graph_put(&mut self, args: &Value) -> Result<Value, String> {
        let source = args
            .get("source")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing string argument 'source'".to_owned())?;
        let summary = if is_module_source(source) {
            let m = parse_module(source).map_err(|e| e.to_string())?;
            self.graph.upsert_module(&m)
        } else {
            let f = parse_function(source).map_err(|e| e.to_string())?;
            self.graph.upsert_function(f)
        };
        serde_json::to_value(summary).map_err(|e| e.to_string())
    }

    fn tool_graph_snapshot(&self) -> Result<Value, String> {
        serde_json::to_value(self.graph.snapshot()).map_err(|e| e.to_string())
    }

    fn tool_check(&self) -> Result<Value, String> {
        let module = self.graph.to_module();
        let src = format_module(&module);
        let out = run_compile_verify_self_hosted(&CompileVerifyRequest::new(&module.name, &src))
            .map_err(|e| e.to_string())?;
        serde_json::to_value(out.check).map_err(|e| e.to_string())
    }

    fn tool_prove(&self, args: &Value) -> Result<Value, String> {
        let binary = optional_str_arg(args, "z3", "z3")?.to_owned();
        let smt_mode = optional_smt_mode_arg(args)?.unwrap_or(SmtMode::Int);
        let module = self.graph.to_module();
        let src = format_module(&module);
        let z3 = Z3Config {
            binary,
            ..Z3Config::default()
        };
        let mut req = CompileVerifyRequest::new(&module.name, &src);
        req.do_prove = true;
        req.smt_mode = smt_mode;
        req.z3 = Some(&z3);
        let out = run_compile_verify_self_hosted(&req).map_err(|e| e.to_string())?;
        if out.outcome == CompileVerifyOutcome::CheckFailed {
            let details = serde_json::to_string(&out.check).map_err(|e| e.to_string())?;
            return Err(format!(
                "module failed static check; cannot prove: {details}"
            ));
        }
        let report = out
            .smt_report
            .ok_or_else(|| "self-hosted driver returned no SMT report".to_owned())??;
        serde_json::to_value(report).map_err(|e| e.to_string())
    }

    fn tool_verify_spec(&self, args: &Value) -> Result<Value, String> {
        let spec_src = args
            .get("spec")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing string argument 'spec'".to_owned())?;
        let binary = optional_str_arg(args, "z3", "z3")?.to_owned();
        let property_seed = optional_u64_arg(args, "seed", VerifyConfig::default().property_seed)?;
        let smt_mode = optional_smt_mode_arg(args)?;
        let spec = parse_spec(spec_src).map_err(|e| e.to_string())?;
        let module = self.graph.to_module();
        let report = verify_module_against_spec(
            &spec,
            &module,
            &VerifyConfig {
                z3: Z3Config {
                    binary,
                    ..Z3Config::default()
                },
                property_seed,
                smt_mode,
                ..VerifyConfig::default()
            },
        );
        serde_json::to_value(report).map_err(|e| e.to_string())
    }

    fn tool_run(&self, args: &Value) -> Result<Value, String> {
        let fn_name = args
            .get("function")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing string argument 'function'".to_owned())?;
        let fn_args = optional_i64_array_arg(args, "args")?;
        let seed = optional_u64_arg(args, "seed", RunConfig::default().seed)?;
        let fuel_limit = optional_u64_arg(args, "fuel_limit", RunConfig::default().fuel_limit)?;

        let module = self.graph.to_module();
        let src = format_module(&module);
        let mut req = CompileVerifyRequest::new(&module.name, &src);
        req.do_emit = true;
        let out = run_compile_verify_self_hosted(&req).map_err(|e| e.to_string())?;
        if out.outcome == CompileVerifyOutcome::CheckFailed {
            return Err("module failed static check; run terrane_check first".to_owned());
        }
        let cfg = RunConfig {
            seed,
            fuel_limit,
            ..RunConfig::default()
        };
        let res = run_wasm(&out.wasm_bytes, fn_name, &fn_args, &cfg).map_err(|e| e.to_string())?;
        serde_json::to_value(res).map_err(|e| e.to_string())
    }

    fn tool_std_catalog(args: &Value) -> Result<Value, String> {
        let filter = optional_str_arg(args, "filter", "")?;
        let plates_dir_raw = optional_str_arg(args, "plates_dir", "")?;
        let plates_dir = (!plates_dir_raw.is_empty()).then(|| std::path::Path::new(plates_dir_raw));
        let json_str = crate::cli::init_cmd::query_std_catalog(filter, plates_dir, true)
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&json_str).map_err(|e| e.to_string())
    }
}

/// Runs the newline-delimited JSON-RPC 2.0 stdio loop for `terrane mcp`.
pub fn serve_stdio() -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let mut state = OracleState::new();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = state.handle_line(trimmed) {
            stdout.write_all(resp.as_bytes())?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn is_module_source(source: &str) -> bool {
    terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_CLI_WASM,
        "is_module_source",
        &[terrane::wasm::WasmArg::Bytes(source.as_bytes())],
        terrane::wasm::OutputKind::Scalar,
        &terrane::wasm::RunConfig {
            fuel_limit: 5_000_000,
            ..terrane::wasm::RunConfig::default()
        },
    )
    .is_ok_and(|r| r.return_i64 != 0)
}

pub(crate) fn optional_smt_mode_arg(args: &Value) -> Result<Option<SmtMode>, String> {
    match args.get("smt_mode") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .ok_or_else(|| "argument 'smt_mode' must be a string".to_owned())?
            .parse::<SmtMode>()
            .map(Some),
    }
}

pub(crate) fn optional_str_arg<'a>(
    args: &'a Value,
    key: &str,
    default: &'a str,
) -> Result<&'a str, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_str()
            .ok_or_else(|| format!("argument '{key}' must be a string")),
    }
}

pub(crate) fn optional_u64_arg(args: &Value, key: &str, default: u64) -> Result<u64, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_u64()
            .ok_or_else(|| format!("argument '{key}' must be a non-negative integer (u64)")),
    }
}

fn optional_i64_array_arg(args: &Value, key: &str) -> Result<Vec<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(arr)) => arr
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                item.as_i64()
                    .ok_or_else(|| format!("argument '{key}[{idx}]' must be an i64 integer"))
            })
            .collect(),
        Some(_) => Err(format!("argument '{key}' must be an array of i64 integers")),
    }
}
