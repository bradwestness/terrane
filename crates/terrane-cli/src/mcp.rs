//! Minimal JSON-RPC 2.0 stdio MCP server exposing Terrane's semantic graph, checker,
//! Z3 prover, and deterministic Wasmtime runner as compiler-oracle tools for AI agents.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use terrane_ir::GraphStore;
use terrane_smt::{Z3Config, prove_smt_bundle};
use terrane_spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane_wasm::{
    RunConfig, SmtMode, check_module_self_hosted, emit_wasm, generate_vcs_for_module_mode,
    parse_function, parse_module, run_wasm,
};

#[derive(Debug, Deserialize)]
struct RpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize)]
struct RpcError {
    code: i32,
    message: String,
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

    fn handle_request(&mut self, req: RpcRequest) -> Option<RpcResponse> {
        let id = req.id?;
        let response = match req.method.as_str() {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "terrane-oracle",
                    "version": env!("CARGO_PKG_VERSION")
                }
            })),
            "tools/list" => Ok(tool_catalog()),
            "tools/call" => self.handle_tool_call(&req.params),
            other => Err(RpcError {
                code: -32601,
                message: format!("unknown method '{other}'"),
            }),
        };

        Some(match response {
            Ok(result) => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(result),
                error: None,
            },
            Err(error) => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(error),
            },
        })
    }

    fn handle_tool_call(&mut self, params: &Value) -> Result<Value, RpcError> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError {
                code: -32602,
                message: "tools/call missing 'name'".to_owned(),
            })?;
        let args = match params.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(v) if v.is_object() => v.clone(),
            Some(_) => {
                return Err(RpcError {
                    code: -32602,
                    message: "tools/call 'arguments' must be an object".to_owned(),
                });
            }
        };

        let payload = match name {
            "terrane_graph_put" => self.tool_graph_put(&args),
            "terrane_graph_snapshot" => self.tool_graph_snapshot(),
            "terrane_check" => self.tool_check(),
            "terrane_prove" => self.tool_prove(&args),
            "terrane_prove_fn" => crate::mcp_files::tool_prove_fn(&args),
            "terrane_verify_spec" => self.tool_verify_spec(&args),
            "terrane_verify_file" => crate::mcp_files::tool_verify_file(&args),
            "terrane_run" => self.tool_run(&args),
            other => {
                return Err(RpcError {
                    code: -32602,
                    message: format!("unknown tool '{other}'"),
                });
            }
        };

        let (text, is_error) = match payload {
            Ok(val) => (
                serde_json::to_string_pretty(&val).unwrap_or_default(),
                false,
            ),
            Err(msg) => (json!({ "error": msg }).to_string(), true),
        };

        Ok(json!({
            "content": [{ "type": "text", "text": text }],
            "isError": is_error
        }))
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
        let report = check_module_self_hosted(&module).map_err(|e| e.to_string())?;
        serde_json::to_value(report).map_err(|e| e.to_string())
    }

    fn tool_prove(&self, args: &Value) -> Result<Value, String> {
        let binary = optional_str_arg(args, "z3", "z3")?.to_owned();
        let smt_mode = optional_smt_mode_arg(args)?.unwrap_or(SmtMode::Int);
        let module = self.graph.to_module();
        let check = check_module_self_hosted(&module).map_err(|e| e.to_string())?;
        if !check.ok {
            let details = serde_json::to_string(&check).map_err(|e| e.to_string())?;
            return Err(format!(
                "module failed static check; cannot prove: {details}"
            ));
        }
        let vcs = generate_vcs_for_module_mode(&module, smt_mode).map_err(|e| e.to_string())?;
        let report = prove_smt_bundle(
            &module.name,
            &vcs.smt_bundle,
            &Z3Config {
                binary,
                ..Z3Config::default()
            },
        )
        .map_err(|e| e.to_string())?;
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
        let check = check_module_self_hosted(&module).map_err(|e| e.to_string())?;
        if !check.ok {
            return Err("module failed static check; run terrane_check first".to_owned());
        }
        let wasm = emit_wasm(&module).map_err(|e| e.to_string())?;
        let cfg = RunConfig {
            seed,
            fuel_limit,
            ..RunConfig::default()
        };
        let res = run_wasm(&wasm, fn_name, &fn_args, &cfg).map_err(|e| e.to_string())?;
        serde_json::to_value(res).map_err(|e| e.to_string())
    }
}

fn tool_catalog() -> Value {
    json!({
        "tools": [
            {
                "name": "terrane_graph_put",
                "description": "Upsert a Terrane (module ...) or single (fn ...) node into the BLAKE3 semantic graph.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "source": { "type": "string" } },
                    "required": ["source"]
                }
            },
            {
                "name": "terrane_graph_snapshot",
                "description": "Inspect the current content-addressed semantic graph DAG and BLAKE3 hashes.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "terrane_check",
                "description": "Run static type, ownership, region, capability checks and report typed holes.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "terrane_prove",
                "description": "Verify all req/ens/assert/div/bounds contracts with Z3 (optionally in checked overflow or bv64 mode) and return JSON counterexamples.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "z3": { "type": "string" },
                        "smt_mode": { "type": "string", "enum": ["int", "checked", "bv64"] }
                    }
                }
            },
            {
                "name": "terrane_prove_fn",
                "description": "Read a .trn file from disk and Z3-prove a single function (or subset of functions) using the BLAKE3 proof cache.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "function": { "type": "string" },
                        "functions": { "type": "array", "items": { "type": "string" } },
                        "z3": { "type": "string" },
                        "smt_mode": { "type": "string", "enum": ["int", "checked", "bv64"] },
                        "no_cache": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "terrane_verify_spec",
                "description": "Verify the active semantic graph against a human-authored .trn.md boundary (capabilities, Z3 contracts, Wasm/fuel/arena budgets, and scenarios).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "spec": { "type": "string" },
                        "z3": { "type": "string" },
                        "seed": { "type": "integer" },
                        "smt_mode": { "type": "string", "enum": ["int", "checked", "bv64"] }
                    },
                    "required": ["spec"]
                }
            },
            {
                "name": "terrane_verify_file",
                "description": "Verify a .trn.md spec file on disk (auto-resolving .trn/<stem>.trn and Plate dependencies) and return structured JSON results.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "spec_path": { "type": "string" },
                        "module_path": { "type": "string" },
                        "z3": { "type": "string" },
                        "seed": { "type": "integer" },
                        "smt_mode": { "type": "string", "enum": ["int", "checked", "bv64"] }
                    },
                    "required": ["spec_path"]
                }
            },
            {
                "name": "terrane_run",
                "description": "Compile the active graph to Wasm and run an export deterministically in Wasmtime with fuel & arena profiling.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "function": { "type": "string" },
                        "args": { "type": "array", "items": { "type": "integer" } },
                        "seed": { "type": "integer" },
                        "fuel_limit": { "type": "integer" }
                    },
                    "required": ["function"]
                }
            }
        ]
    })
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
        let resp = match serde_json::from_str::<RpcRequest>(trimmed) {
            Ok(req) => state.handle_request(req),
            Err(e) => Some(RpcResponse {
                jsonrpc: "2.0",
                id: Value::Null,
                result: None,
                error: Some(RpcError {
                    code: -32700,
                    message: format!("invalid JSON-RPC request: {e}"),
                }),
            }),
        };
        if let Some(resp) = resp {
            serde_json::to_writer(&mut stdout, &resp)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn skip_ws_and_comments(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if let Some(rest) = s.strip_prefix(';') {
            s = match rest.find('\n') {
                Some(idx) => &rest[idx + 1..],
                None => "",
            };
        } else {
            return s;
        }
    }
}

fn is_module_source(source: &str) -> bool {
    let rest = skip_ws_and_comments(source);
    let Some(after_paren) = rest.strip_prefix('(') else {
        return false;
    };
    let head_start = skip_ws_and_comments(after_paren);
    let end = head_start
        .find(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ';'))
        .unwrap_or(head_start.len());
    &head_start[..end] == "module"
}

fn optional_smt_mode_arg(args: &Value) -> Result<Option<SmtMode>, String> {
    match args.get("smt_mode") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .ok_or_else(|| "argument 'smt_mode' must be a string".to_owned())?
            .parse::<SmtMode>()
            .map(Some),
    }
}

fn optional_str_arg<'a>(args: &'a Value, key: &str, default: &'a str) -> Result<&'a str, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_str()
            .ok_or_else(|| format!("argument '{key}' must be a string")),
    }
}

fn optional_u64_arg(args: &Value, key: &str, default: u64) -> Result<u64, String> {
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

#[cfg(test)]
#[path = "mcp_tests.rs"]
mod tests;
