//! Minimal JSON-RPC 2.0 stdio MCP compiler oracle host bridge backed by `cli.wasm` (`cli/mcp/proto`).

use crate::cli::spec_cmd::verify_spec_file;
use crate::cli::{module_stem, run_prove_source};
use crate::query_std_catalog;
use anyhow::Result;
use serde_json::{Value, to_value};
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

const FUEL: u64 = 5_000_000;

fn rpc_err(id: &Value, code: i32, msg: &str) -> String {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
        .to_string()
}

fn non_null<'a>(a: &'a Value, k: &str) -> Option<&'a Value> {
    a.get(k).filter(|v| !v.is_null())
}
fn req_str<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string argument '{k}'"))
}
fn opt_str<'a>(a: &'a Value, k: &str, d: &'a str) -> Result<&'a str, String> {
    non_null(a, k).map_or(Ok(d), |v| {
        v.as_str()
            .ok_or_else(|| format!("argument '{k}' must be a string"))
    })
}
fn opt_u64(a: &Value, k: &str, d: u64) -> Result<u64, String> {
    non_null(a, k).map_or(Ok(d), |v| {
        v.as_u64()
            .ok_or_else(|| format!("argument '{k}' must be a non-negative integer (u64)"))
    })
}
fn opt_smt_mode(a: &Value) -> Result<Option<SmtMode>, String> {
    non_null(a, "smt_mode")
        .map(|_| opt_str(a, "smt_mode", "")?.parse())
        .transpose()
}
fn verify_cfg(a: &Value) -> Result<VerifyConfig, String> {
    let mut cfg = VerifyConfig::with_z3(opt_str(a, "z3", "z3")?.to_owned());
    cfg.property_seed = opt_u64(a, "seed", cfg.property_seed)?;
    cfg.smt_mode = opt_smt_mode(a)?;
    Ok(cfg)
}

fn prove_to_json(
    mod_name: &str,
    src: &str,
    args: &Value,
    use_cache: bool,
    targets: Option<&BTreeSet<String>>,
) -> Result<Value, String> {
    let out = run_prove_source(
        mod_name,
        src,
        opt_str(args, "z3", "z3")?,
        opt_smt_mode(args)?.unwrap_or(SmtMode::Int),
        use_cache,
        targets,
    )?;
    if out.outcome == CompileVerifyOutcome::CheckFailed {
        return Err(format!(
            "module failed static check; cannot prove: {}",
            serde_json::to_string(&out.check).map_err(|e| e.to_string())?
        ));
    }
    let rep = out
        .smt_report
        .ok_or_else(|| "self-hosted proof driver returned no SMT report".to_owned())??;
    to_value(rep).map_err(|e| e.to_string())
}

fn dispatch_tool(graph: &mut GraphStore, tool_id: u8, args: &Value) -> Result<Value, String> {
    let str_err = |e: serde_json::Error| e.to_string();
    match tool_id {
        1 => {
            let src = req_str(args, "source")?;
            let is_mod =
                call_cli_scalar("is_module_source", &[WasmArg::Bytes(src.as_bytes())], FUEL)
                    .is_ok_and(|v| v != 0);
            let sum = if is_mod {
                graph.upsert_module(&parse_module(src).map_err(|e| e.to_string())?)
            } else {
                graph.upsert_function(parse_function(src).map_err(|e| e.to_string())?)
            };
            to_value(sum).map_err(str_err)
        }
        2 => to_value(graph.snapshot()).map_err(str_err),
        3 => {
            let m = graph.to_module();
            let out = run_compile_verify_self_hosted(&CompileVerifyRequest::new(
                &m.name,
                &format_module(&m),
            ))
            .map_err(|e| e.to_string())?;
            to_value(out.check).map_err(str_err)
        }
        4 => {
            let m = graph.to_module();
            prove_to_json(&m.name, &format_module(&m), args, true, None)
        }
        5 => tool_prove_fn(args),
        6 => {
            let spec = parse_spec(req_str(args, "spec")?).map_err(|e| e.to_string())?;
            to_value(verify_module_against_spec(
                &spec,
                &graph.to_module(),
                &verify_cfg(args)?,
            ))
            .map_err(str_err)
        }
        7 => {
            let sp = Path::new(req_str(args, "spec_path")?);
            let mp = match non_null(args, "module_path") {
                None => resolve_spec_module_path(sp),
                Some(v) => PathBuf::from(
                    v.as_str()
                        .ok_or_else(|| "argument 'module_path' must be a string".to_owned())?,
                ),
            };
            to_value(
                verify_spec_file(sp, &mp, verify_cfg(args)?, true).map_err(|e| format!("{e:#}"))?,
            )
            .map_err(str_err)
        }
        8 => tool_run(graph, args),
        9 => {
            let raw = opt_str(args, "plates_dir", "")?;
            let js = query_std_catalog(
                opt_str(args, "filter", "")?,
                (!raw.is_empty()).then(|| Path::new(raw)),
                true,
            )
            .map_err(|e| e.to_string())?;
            serde_json::from_str(&js).map_err(str_err)
        }
        other => Err(format!("unknown tool id {other}")),
    }
}

fn tool_prove_fn(args: &Value) -> Result<Value, String> {
    let path = Path::new(req_str(args, "path")?);
    let src = terrane::spec::resolve_linked_trn_source(path)?;
    let use_cache = !args
        .get("no_cache")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut targets = BTreeSet::new();
    if non_null(args, "function").is_some() {
        targets.insert(opt_str(args, "function", "")?.to_owned());
    }
    if let Some(list) = non_null(args, "functions") {
        for (i, item) in list
            .as_array()
            .ok_or("argument 'functions' must be an array of strings")?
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
        &src,
        args,
        use_cache,
        (!targets.is_empty()).then_some(&targets),
    )
}

fn tool_run(graph: &GraphStore, args: &Value) -> Result<Value, String> {
    let fn_name = req_str(args, "function")?;
    let fn_args: Vec<i64> = match non_null(args, "args") {
        None => Vec::new(),
        Some(v) => v
            .as_array()
            .ok_or("argument 'args' must be an array of i64 integers")?
            .iter()
            .enumerate()
            .map(|(i, x)| {
                x.as_i64()
                    .ok_or_else(|| format!("argument 'args[{i}]' must be an i64 integer"))
            })
            .collect::<Result<_, _>>()?,
    };
    let m = graph.to_module();
    let out = run_compile_verify_self_hosted(&CompileVerifyRequest {
        do_emit: true,
        ..CompileVerifyRequest::new(&m.name, &format_module(&m))
    })
    .map_err(|e| e.to_string())?;
    if out.outcome == CompileVerifyOutcome::CheckFailed {
        return Err("module failed static check; run terrane_check first".to_owned());
    }
    let cfg = RunConfig {
        seed: opt_u64(args, "seed", RunConfig::default().seed)?,
        fuel_limit: opt_u64(args, "fuel_limit", RunConfig::default().fuel_limit)?,
        ..RunConfig::default()
    };
    to_value(run_wasm(&out.wasm_bytes, fn_name, &fn_args, &cfg).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

fn handle_line(graph: &mut GraphStore, line: &str) -> Option<String> {
    let bytes = match call_cli_bytes(
        "mcp_route_line",
        &[
            WasmArg::Bytes(line.as_bytes()),
            WasmArg::Bytes(env!("CARGO_PKG_VERSION").as_bytes()),
        ],
        FUEL,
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
            let (Ok(tid), Ok(id_raw), Ok(args_json)) = (r.read_u8(), r.read_str(), r.read_str())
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
            let (text, is_err) = match dispatch_tool(graph, tid, &args) {
                Ok(v) => (serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                Err(m) => (m, true),
            };
            call_cli_bytes(
                "mcp_wrap_tool_result",
                &[
                    WasmArg::Bytes(id_raw.as_bytes()),
                    WasmArg::Bytes(text.as_bytes()),
                    WasmArg::Scalar(i64::from(is_err)),
                ],
                FUEL,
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

/// Runs the newline-delimited JSON-RPC 2.0 stdio loop for `terrane mcp`.
pub fn serve_stdio() -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let mut graph = GraphStore::new("workspace");
    for line in stdin.lock().lines() {
        let trimmed = line?;
        if !trimmed.trim().is_empty()
            && let Some(resp) = handle_line(&mut graph, trimmed.trim())
        {
            stdout.write_all(resp.as_bytes())?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
