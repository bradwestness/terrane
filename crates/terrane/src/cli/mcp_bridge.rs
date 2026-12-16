//! Thin Wasmtime host bridge invoking `cli.wasm` for MCP JSON-RPC 2.0 routing and envelope framing.

use crate::cli::cli_bridge::{cli_run_cfg, read_len_prefixed_str};
use anyhow::{Context, Result, bail};
use terrane::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, run_wasm_with_bytes_slices};

pub(crate) enum McpRouteAction {
    Ignore,
    Respond(String),
    Dispatch {
        tool_id: u8,
        id_raw: String,
        args_json: String,
    },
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
