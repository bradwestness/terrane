//! Minimal JSON-RPC 2.0 stdio MCP compiler oracle host bridge backed by `cli.wasm` (`cli/mcp/proto`).

use crate::cli::cli_bridge::CLI_BRIDGE_FUEL;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use terrane::ir::{GraphStore, format_module};
use terrane::smt::Z3Config;
use terrane::spec::{
    VerifyConfig, parse_spec, resolve_spec_module_path, verify_module_against_spec,
};
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, CompileVerifyOutcome, CompileVerifyRequest, OutputKind, RunConfig, SmtMode,
    WasmArg, call_cli_bytes, parse_function, parse_module, run_compile_verify_self_hosted,
    run_wasm, run_wasm_args,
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
                let Ok(args) = serde_json::from_str::<Value>(&args_json) else {
                    return Some(invalid_args_json(&id_raw));
                };
                if !args.is_object() {
                    return Some(invalid_args_json(&id_raw));
                }
                let payload = match tool_id {
                    1 => self.tool_graph_put(&args),
                    2 => serde_json::to_value(self.graph.snapshot()).map_err(|e| e.to_string()),
                    3 => self.tool_check(),
                    4 => self.tool_prove(&args),
                    5 => tool_prove_fn(&args),
                    6 => self.tool_verify_spec(&args),
                    7 => tool_verify_file(&args),
                    8 => self.tool_run(&args),
                    9 => tool_std_catalog(&args),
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
        let source = req_str(args, "source")?;
        let summary = if is_module_source(source) {
            self.graph
                .upsert_module(&parse_module(source).map_err(|e| e.to_string())?)
        } else {
            self.graph
                .upsert_function(parse_function(source).map_err(|e| e.to_string())?)
        };
        serde_json::to_value(summary).map_err(|e| e.to_string())
    }

    fn tool_check(&self) -> Result<Value, String> {
        let module = self.graph.to_module();
        let src = format_module(&module);
        let out = run_compile_verify_self_hosted(&CompileVerifyRequest::new(&module.name, &src))
            .map_err(|e| e.to_string())?;
        serde_json::to_value(out.check).map_err(|e| e.to_string())
    }

    fn tool_prove(&self, args: &Value) -> Result<Value, String> {
        let module = self.graph.to_module();
        prove_source_mcp(
            &module.name,
            &format_module(&module),
            optional_str(args, "z3", "z3")?,
            optional_smt_mode(args)?.unwrap_or(SmtMode::Int),
            true,
            None,
        )
    }

    fn tool_verify_spec(&self, args: &Value) -> Result<Value, String> {
        let spec = parse_spec(req_str(args, "spec")?).map_err(|e| e.to_string())?;
        let cfg = VerifyConfig {
            z3: Z3Config {
                binary: optional_str(args, "z3", "z3")?.to_owned(),
                ..Z3Config::default()
            },
            property_seed: optional_u64(args, "seed", VerifyConfig::default().property_seed)?,
            smt_mode: optional_smt_mode(args)?,
            ..VerifyConfig::default()
        };
        serde_json::to_value(verify_module_against_spec(
            &spec,
            &self.graph.to_module(),
            &cfg,
        ))
        .map_err(|e| e.to_string())
    }

    fn tool_run(&self, args: &Value) -> Result<Value, String> {
        let fn_name = req_str(args, "function")?;
        let fn_args = optional_i64_array(args, "args")?;
        let module = self.graph.to_module();
        let src = format_module(&module);
        let mut req = CompileVerifyRequest::new(&module.name, &src);
        req.do_emit = true;
        let out = run_compile_verify_self_hosted(&req).map_err(|e| e.to_string())?;
        if out.outcome == CompileVerifyOutcome::CheckFailed {
            return Err("module failed static check; run terrane_check first".to_owned());
        }
        let cfg = RunConfig {
            seed: optional_u64(args, "seed", RunConfig::default().seed)?,
            fuel_limit: optional_u64(args, "fuel_limit", RunConfig::default().fuel_limit)?,
            ..RunConfig::default()
        };
        let res = run_wasm(&out.wasm_bytes, fn_name, &fn_args, &cfg).map_err(|e| e.to_string())?;
        serde_json::to_value(res).map_err(|e| e.to_string())
    }
}

fn invalid_args_json(id_raw: &str) -> String {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": serde_json::from_str::<Value>(id_raw).unwrap_or(Value::Null),
        "error": { "code": -32602, "message": "tools/call 'arguments' must be an object" }
    })
    .to_string()
}

fn prove_source_mcp(
    mod_name: &str,
    source: &str,
    z3_bin: &str,
    smt_mode: SmtMode,
    use_cache: bool,
    targets: Option<&BTreeSet<String>>,
) -> Result<Value, String> {
    let cfg = Z3Config {
        binary: z3_bin.to_owned(),
        use_cache,
        ..Z3Config::default()
    };
    let mut req = CompileVerifyRequest::new(mod_name, source);
    req.do_prove = true;
    req.smt_mode = smt_mode;
    req.proof_targets = targets;
    req.z3 = Some(&cfg);
    let out = run_compile_verify_self_hosted(&req).map_err(|e| e.to_string())?;
    if out.outcome == CompileVerifyOutcome::CheckFailed {
        let details = serde_json::to_string(&out.check).map_err(|e| e.to_string())?;
        return Err(format!(
            "module failed static check; cannot prove: {details}"
        ));
    }
    let report = out
        .smt_report
        .ok_or_else(|| "self-hosted proof driver returned no SMT report".to_owned())??;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

fn tool_prove_fn(args: &Value) -> Result<Value, String> {
    let path = Path::new(req_str(args, "path")?);
    let source = terrane::spec::resolve_linked_trn_source(path)?;
    let use_cache = !args
        .get("no_cache")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mod_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
    let targets = parse_fn_targets(args)?;
    prove_source_mcp(
        mod_name,
        &source,
        optional_str(args, "z3", "z3")?,
        optional_smt_mode(args)?.unwrap_or(SmtMode::Int),
        use_cache,
        (!targets.is_empty()).then_some(&targets),
    )
}

fn tool_verify_file(args: &Value) -> Result<Value, String> {
    let spec_path = Path::new(req_str(args, "spec_path")?);
    let mod_path = match args.get("module_path") {
        None | Some(Value::Null) => resolve_spec_module_path(spec_path),
        Some(v) => PathBuf::from(
            v.as_str()
                .ok_or_else(|| "argument 'module_path' must be a string".to_owned())?,
        ),
    };
    let spec_src = fs::read_to_string(spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mod_src = terrane::spec::read_module_source(&mod_path)?;
    let (spec, policy_viols) = terrane::spec::apply_ancestor_plate_ceilings(
        spec_path,
        &parse_spec(&spec_src).map_err(|e| e.to_string())?,
    );
    let module = parse_module(&mod_src).map_err(|e| e.to_string())?;
    let mut cfg = VerifyConfig {
        z3: Z3Config {
            binary: optional_str(args, "z3", "z3")?.to_owned(),
            ..Z3Config::default()
        },
        property_seed: optional_u64(args, "seed", VerifyConfig::default().property_seed)?,
        smt_mode: optional_smt_mode(args)?,
        local_source_path: Some(mod_path),
        ..VerifyConfig::default()
    };
    if let Some(parent) = spec_path.parent()
        && !parent.as_os_str().is_empty()
    {
        cfg.plate_search_roots.push(parent.to_path_buf());
    }
    let mut report = verify_module_against_spec(&spec, &module, &cfg);
    if !policy_viols.is_empty() {
        report.passed = false;
        report.failures.extend(policy_viols);
    }
    serde_json::to_value(report).map_err(|e| e.to_string())
}

fn tool_std_catalog(args: &Value) -> Result<Value, String> {
    let filter = optional_str(args, "filter", "")?;
    let raw = optional_str(args, "plates_dir", "")?;
    let dir = (!raw.is_empty()).then(|| Path::new(raw));
    let json_str =
        crate::cli::init_cmd::query_std_catalog(filter, dir, true).map_err(|e| e.to_string())?;
    serde_json::from_str(&json_str).map_err(|e| e.to_string())
}

/// Runs the newline-delimited JSON-RPC 2.0 stdio loop for `terrane mcp`.
pub fn serve_stdio() -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let mut state = OracleState::new();
    for line in stdin.lock().lines() {
        let trimmed = line?;
        if !trimmed.trim().is_empty()
            && let Some(resp) = state.handle_line(trimmed.trim())
        {
            stdout.write_all(resp.as_bytes())?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn is_module_source(source: &str) -> bool {
    run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "is_module_source",
        &[WasmArg::Bytes(source.as_bytes())],
        OutputKind::Scalar,
        &RunConfig {
            fuel_limit: 5_000_000,
            ..RunConfig::default()
        },
    )
    .is_ok_and(|r| r.return_i64 != 0)
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string argument '{key}'"))
}

fn optional_smt_mode(args: &Value) -> Result<Option<SmtMode>, String> {
    match args.get("smt_mode") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .ok_or_else(|| "argument 'smt_mode' must be a string".to_owned())?
            .parse::<SmtMode>()
            .map(Some),
    }
}

fn optional_str<'a>(args: &'a Value, key: &str, default: &'a str) -> Result<&'a str, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_str()
            .ok_or_else(|| format!("argument '{key}' must be a string")),
    }
}

fn optional_u64(args: &Value, key: &str, default: u64) -> Result<u64, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_u64()
            .ok_or_else(|| format!("argument '{key}' must be a non-negative integer (u64)")),
    }
}

fn optional_i64_array(args: &Value, key: &str) -> Result<Vec<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(arr)) => arr
            .iter()
            .enumerate()
            .map(|(i, v)| {
                v.as_i64()
                    .ok_or_else(|| format!("argument '{key}[{i}]' must be an i64 integer"))
            })
            .collect(),
        Some(_) => Err(format!("argument '{key}' must be an array of i64 integers")),
    }
}

fn parse_fn_targets(args: &Value) -> Result<BTreeSet<String>, String> {
    let mut targets = BTreeSet::new();
    if let Some(s) = args.get("function")
        && !s.is_null()
    {
        targets.insert(
            s.as_str()
                .ok_or_else(|| "argument 'function' must be a string".to_owned())?
                .to_owned(),
        );
    }
    if let Some(list) = args.get("functions")
        && !list.is_null()
    {
        let arr = list
            .as_array()
            .ok_or_else(|| "argument 'functions' must be an array of strings".to_owned())?;
        for (i, item) in arr.iter().enumerate() {
            targets.insert(
                item.as_str()
                    .ok_or_else(|| format!("argument 'functions[{i}]' must be a string"))?
                    .to_owned(),
            );
        }
    }
    Ok(targets)
}
