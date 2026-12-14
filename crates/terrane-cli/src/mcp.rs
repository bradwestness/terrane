//! Minimal JSON-RPC 2.0 stdio MCP server exposing Terrane's semantic graph, checker,
//! Z3 prover, and deterministic Wasmtime runner as compiler-oracle tools for AI agents.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use terrane_check::check_module;
use terrane_ir::{GraphStore, parse_function, parse_module};
use terrane_smt::{Z3Config, prove_module};
use terrane_wasm::{RunConfig, emit_wasm, run_wasm};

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
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let payload = match name {
            "terrane_graph_put" => self.tool_graph_put(&args),
            "terrane_graph_snapshot" => self.tool_graph_snapshot(),
            "terrane_check" => self.tool_check(),
            "terrane_prove" => self.tool_prove(&args),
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
        let trimmed = source.trim_start();
        let summary = if trimmed.starts_with("(module") {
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
        let report = check_module(&module);
        serde_json::to_value(report).map_err(|e| e.to_string())
    }

    fn tool_prove(&self, args: &Value) -> Result<Value, String> {
        let module = self.graph.to_module();
        let check = check_module(&module);
        if !check.ok {
            return serde_json::to_value(check).map_err(|e| e.to_string());
        }
        let binary = args
            .get("z3")
            .and_then(Value::as_str)
            .unwrap_or("z3")
            .to_owned();
        let report = prove_module(
            &module,
            &Z3Config {
                binary,
                ..Z3Config::default()
            },
        )
        .map_err(|e| e.to_string())?;
        serde_json::to_value(report).map_err(|e| e.to_string())
    }

    fn tool_run(&self, args: &Value) -> Result<Value, String> {
        let fn_name = args
            .get("function")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing string argument 'function'".to_owned())?;
        let fn_args: Vec<i64> = args
            .get("args")
            .and_then(Value::as_array)
            .map_or_default(|arr| arr.iter().filter_map(Value::as_i64).collect());
        let seed = args
            .get("seed")
            .and_then(Value::as_u64)
            .unwrap_or(RunConfig::default().seed);
        let fuel_limit = args
            .get("fuel_limit")
            .and_then(Value::as_u64)
            .unwrap_or(RunConfig::default().fuel_limit);

        let module = self.graph.to_module();
        let check = check_module(&module);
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
                "description": "Verify all req/ens/assert/div/bounds contracts with Z3 and return JSON counterexamples.",
                "inputSchema": { "type": "object", "properties": { "z3": { "type": "string" } } }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_oracle_roundtrip_put_check_prove_run() {
        let mut state = OracleState::new();
        let src = "(module demo
                     (fn inc
                       (params (val x i64))
                       (eff)
                       (req (ge x 0))
                       (ens (gt result x))
                       (ret i64)
                       (body (ret (add x 1)))))";

        let put = state
            .handle_request(RpcRequest {
                jsonrpc: Some("2.0".to_owned()),
                id: Some(json!(1)),
                method: "tools/call".to_owned(),
                params: json!({ "name": "terrane_graph_put", "arguments": { "source": src } }),
            })
            .expect("response");
        assert!(put.error.is_none());

        let prove = state
            .handle_request(RpcRequest {
                jsonrpc: Some("2.0".to_owned()),
                id: Some(json!(2)),
                method: "tools/call".to_owned(),
                params: json!({ "name": "terrane_prove", "arguments": {} }),
            })
            .expect("response");
        let text = prove.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned();
        let proof_json: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(proof_json["all_proved"], json!(true));

        let run = state
            .handle_request(RpcRequest {
                jsonrpc: Some("2.0".to_owned()),
                id: Some(json!(3)),
                method: "tools/call".to_owned(),
                params: json!({
                    "name": "terrane_run",
                    "arguments": { "function": "inc", "args": [41] }
                }),
            })
            .expect("response");
        let run_text = run.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned();
        let run_json: Value = serde_json::from_str(&run_text).unwrap();
        assert_eq!(run_json["return_value"], json!("42"));
    }
}
