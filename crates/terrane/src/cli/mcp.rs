//! Minimal JSON-RPC 2.0 stdio MCP compiler oracle host bridge backed by `cli.wasm` (`cli/mcp/proto`).

use crate::cli::spec_cmd::verify_spec_file;
use crate::cli::{module_stem, run_prove_source};
use crate::query_std_catalog;
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use terrane::ir::{GraphStore, format_module};
use terrane::spec::{
    VerifyConfig, parse_spec, resolve_spec_module_path, verify_module_against_spec,
};
use terrane::wasm::tlv::TlvReader;
use terrane::wasm::{
    CompileVerifyOutcome, CompileVerifyRequest, RunConfig, SmtMode, WasmArg, call_cli_bytes,
    call_cli_scalar, parse_function, parse_module, run_compile_verify_self_hosted, run_wasm,
};

const CLI_BRIDGE_FUEL: u64 = 5_000_000;

fn rpc_err(id: &Value, code: i32, msg: &str) -> String {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
        .to_string()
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
        let bytes = match call_cli_bytes(
            "mcp_route_line",
            &[
                WasmArg::Bytes(line.as_bytes()),
                WasmArg::Bytes(env!("CARGO_PKG_VERSION").as_bytes()),
            ],
            CLI_BRIDGE_FUEL,
        ) {
            Ok(b) => b,
            Err(e) => {
                return Some(rpc_err(
                    &Value::Null,
                    -32603,
                    &format!("cli.wasm error: {e}"),
                ));
            }
        };
        let (&act, rest) = bytes.split_first()?;
        match act {
            0 => None,
            1 => String::from_utf8(rest.to_vec()).ok(),
            2 => {
                let mut r = TlvReader::new(rest, "mcp_route_line");
                let (Ok(tool_id), Ok(id_raw), Ok(args_json)) =
                    (r.read_u8(), r.read_str(), r.read_str())
                else {
                    return Some(rpc_err(
                        &Value::Null,
                        -32603,
                        "malformed mcp_route_line TLV",
                    ));
                };
                let Some(args) = serde_json::from_str::<Value>(&args_json)
                    .ok()
                    .filter(Value::is_object)
                else {
                    let id = serde_json::from_str::<Value>(&id_raw).unwrap_or(Value::Null);
                    return Some(rpc_err(
                        &id,
                        -32602,
                        "tools/call 'arguments' must be an object",
                    ));
                };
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
                call_cli_bytes(
                    "mcp_wrap_tool_result",
                    &[
                        WasmArg::Bytes(id_raw.as_bytes()),
                        WasmArg::Bytes(text.as_bytes()),
                        WasmArg::Scalar(i64::from(is_error)),
                    ],
                    CLI_BRIDGE_FUEL,
                )
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
            }
            other => Some(rpc_err(
                &Value::Null,
                -32603,
                &format!("unknown mcp_route_line action {other}"),
            )),
        }
    }

    fn tool_graph_put(&mut self, args: &Value) -> Result<Value, String> {
        let source = req_str(args, "source")?;
        let is_mod = call_cli_scalar(
            "is_module_source",
            &[WasmArg::Bytes(source.as_bytes())],
            CLI_BRIDGE_FUEL,
        )
        .is_ok_and(|v| v != 0);
        let summary = if is_mod {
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
        prove_to_json(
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
        let cfg = mcp_verify_cfg(args)?;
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
        let req = CompileVerifyRequest {
            do_emit: true,
            ..CompileVerifyRequest::new(&module.name, &src)
        };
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

fn prove_to_json(
    mod_name: &str,
    source: &str,
    z3_bin: &str,
    smt_mode: SmtMode,
    use_cache: bool,
    targets: Option<&BTreeSet<String>>,
) -> Result<Value, String> {
    let out = run_prove_source(mod_name, source, z3_bin, smt_mode, use_cache, targets)?;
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
    let mut targets = BTreeSet::new();
    if non_null(args, "function").is_some() {
        targets.insert(optional_str(args, "function", "")?.to_owned());
    }
    if let Some(list) = non_null(args, "functions") {
        for (i, item) in list
            .as_array()
            .ok_or_else(|| "argument 'functions' must be an array of strings".to_owned())?
            .iter()
            .enumerate()
        {
            targets.insert(
                item.as_str()
                    .ok_or_else(|| format!("argument 'functions[{i}]' must be a string"))?
                    .to_owned(),
            );
        }
    }
    prove_to_json(
        module_stem(path),
        &source,
        optional_str(args, "z3", "z3")?,
        optional_smt_mode(args)?.unwrap_or(SmtMode::Int),
        use_cache,
        (!targets.is_empty()).then_some(&targets),
    )
}

fn tool_verify_file(args: &Value) -> Result<Value, String> {
    let spec_path = Path::new(req_str(args, "spec_path")?);
    let mod_path = match non_null(args, "module_path") {
        None => resolve_spec_module_path(spec_path),
        Some(v) => PathBuf::from(
            v.as_str()
                .ok_or_else(|| "argument 'module_path' must be a string".to_owned())?,
        ),
    };
    let report = verify_spec_file(spec_path, &mod_path, mcp_verify_cfg(args)?, true)
        .map_err(|e| format!("{e:#}"))?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

fn tool_std_catalog(args: &Value) -> Result<Value, String> {
    let filter = optional_str(args, "filter", "")?;
    let raw = optional_str(args, "plates_dir", "")?;
    let json_str = query_std_catalog(filter, (!raw.is_empty()).then(|| Path::new(raw)), true)
        .map_err(|e| e.to_string())?;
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

fn mcp_verify_cfg(args: &Value) -> Result<VerifyConfig, String> {
    let mut cfg = VerifyConfig::with_z3(optional_str(args, "z3", "z3")?.to_owned());
    cfg.property_seed = optional_u64(args, "seed", cfg.property_seed)?;
    cfg.smt_mode = optional_smt_mode(args)?;
    Ok(cfg)
}

fn non_null<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key).filter(|v| !v.is_null())
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string argument '{key}'"))
}

fn optional_str<'a>(args: &'a Value, key: &str, default: &'a str) -> Result<&'a str, String> {
    non_null(args, key).map_or(Ok(default), |v| {
        v.as_str()
            .ok_or_else(|| format!("argument '{key}' must be a string"))
    })
}

fn optional_smt_mode(args: &Value) -> Result<Option<SmtMode>, String> {
    non_null(args, "smt_mode")
        .map(|_| optional_str(args, "smt_mode", "")?.parse())
        .transpose()
}

fn optional_u64(args: &Value, key: &str, default: u64) -> Result<u64, String> {
    non_null(args, key).map_or(Ok(default), |v| {
        v.as_u64()
            .ok_or_else(|| format!("argument '{key}' must be a non-negative integer (u64)"))
    })
}

fn optional_i64_array(args: &Value, key: &str) -> Result<Vec<i64>, String> {
    let Some(v) = non_null(args, key) else {
        return Ok(Vec::new());
    };
    v.as_array()
        .ok_or_else(|| format!("argument '{key}' must be an array of i64 integers"))?
        .iter()
        .enumerate()
        .map(|(i, x)| {
            x.as_i64()
                .ok_or_else(|| format!("argument '{key}[{i}]' must be an i64 integer"))
        })
        .collect()
}
