//! End-to-end stdio JSON-RPC 2.0 integration tests for `terrane mcp`.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct McpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl McpClient {
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_terrane"))
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn terrane mcp");
        let stdin = child.stdin.take().expect("mcp stdin");
        let stdout = BufReader::new(child.stdout.take().expect("mcp stdout"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send_raw_line(&mut self, line: &str) -> Value {
        writeln!(self.stdin, "{line}").expect("write mcp line");
        self.stdin.flush().expect("flush mcp stdin");
        let mut resp = String::new();
        let n = self.stdout.read_line(&mut resp).expect("read mcp stdout");
        assert!(n > 0, "terrane mcp closed stdout unexpectedly");
        serde_json::from_str(&resp).expect("valid JSON-RPC response")
    }

    fn send_notification(&mut self, req: &Value) {
        writeln!(self.stdin, "{req}").expect("write notification");
        self.stdin.flush().expect("flush notification");
    }

    fn send_rpc(&mut self, req: &Value) -> Value {
        self.send_raw_line(&req.to_string())
    }

    fn call_tool(&mut self, id: i64, name: &str, arguments: &Value) -> (Value, bool) {
        let resp = self.send_rpc(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }));
        assert!(resp.get("error").is_none(), "unexpected RPC error: {resp}");
        let result = &resp["result"];
        let is_error = result["isError"].as_bool().expect("isError bool");
        let text = result["content"][0]["text"].as_str().expect("content text");
        let payload: Value = serde_json::from_str(text).expect("valid JSON text payload");
        (payload, is_error)
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn mcp_oracle_roundtrip_put_check_prove_run() {
    let mut mcp = McpClient::spawn();
    let src = "(module demo
                 (fn inc
                   (params (val x i64))
                   (eff)
                   (req (ge x 0))
                   (ens (gt result x))
                   (ret i64)
                   (body (ret (add x 1)))))";

    assert!(
        !mcp.call_tool(1, "terrane_graph_put", &json!({ "source": src }))
            .1
    );

    let (proof_json, prove_err) = mcp.call_tool(2, "terrane_prove", &json!({}));
    assert!(!prove_err);
    assert_eq!(proof_json["all_proved"], json!(true));

    let run_arg = json!({ "function": "inc", "args": [41] });
    let (run_json, run_err) = mcp.call_tool(3, "terrane_run", &run_arg);
    assert!(!run_err);
    assert_eq!(run_json["return_value"], json!("42"));
}

#[test]
fn mcp_graph_put_accepts_comment_prefixed_module_and_spaced_head() {
    let mut mcp = McpClient::spawn();
    for (id, src, want_mod) in [
        (
            1,
            "; leading comment\n  ; second comment\n(module ring\n  (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))",
            "ring",
        ),
        (
            2,
            "( ; inline comment\n  module spaced\n  (fn zero (params) (eff) (ret i64) (body (ret 0))))",
            "spaced",
        ),
        (
            3,
            "; standalone function\n(fn one (params) (eff) (ret i64) (body (ret 1)))",
            "spaced",
        ),
    ] {
        let arg = json!({ "source": src });
        let (out, err) = mcp.call_tool(id, "terrane_graph_put", &arg);
        assert!(!err && out["module"] == json!(want_mod), "{out}");
    }
}

#[test]
fn mcp_rejects_malformed_optional_tool_arguments() {
    let mut mcp = McpClient::spawn();
    let src = "(module demo
                 (fn inc
                   (params (val x i64))
                   (eff)
                   (ret i64)
                   (body (ret (add x 1)))))";
    assert!(
        !mcp.call_tool(1, "terrane_graph_put", &json!({ "source": src }))
            .1
    );

    let (bad_elem, is_err) = mcp.call_tool(
        2,
        "terrane_run",
        &json!({ "function": "inc", "args": ["41"] }),
    );
    assert!(is_err, "expected error for string in args: {bad_elem}");

    let (bad_arr, is_err) = mcp.call_tool(
        3,
        "terrane_run",
        &json!({ "function": "inc", "args": "41" }),
    );
    assert!(is_err, "expected error for non-array args: {bad_arr}");

    let (bad_fuel, is_err) = mcp.call_tool(
        4,
        "terrane_run",
        &json!({ "function": "inc", "args": [1], "fuel_limit": -5 }),
    );
    assert!(is_err, "expected error for negative fuel_limit: {bad_fuel}");

    let (bad_seed, is_err) = mcp.call_tool(
        5,
        "terrane_run",
        &json!({ "function": "inc", "args": [1], "seed": "123" }),
    );
    assert!(is_err, "expected error for non-u64 seed: {bad_seed}");

    let (bad_z3, is_err) = mcp.call_tool(6, "terrane_prove", &json!({ "z3": 42 }));
    assert!(is_err, "expected error for non-string z3: {bad_z3}");

    let spec = "spec demo v1 { export fn inc(x: i64) -> i64 }";
    let (bad_spec_seed, is_err) = mcp.call_tool(
        7,
        "terrane_verify_spec",
        &json!({ "spec": spec, "seed": -1 }),
    );
    assert!(
        is_err,
        "expected error for negative verify_spec seed: {bad_spec_seed}"
    );

    let (bad_spec_z3, is_err) = mcp.call_tool(
        8,
        "terrane_verify_spec",
        &json!({ "spec": spec, "z3": false }),
    );
    assert!(
        is_err,
        "expected error for non-string verify_spec z3: {bad_spec_z3}"
    );

    let bad_args_resp = mcp.send_rpc(&json!({
        "jsonrpc": "2.0",
        "id": 9,
        "method": "tools/call",
        "params": { "name": "terrane_check", "arguments": 123 }
    }));
    assert_eq!(bad_args_resp["error"]["code"], json!(-32602));
}

#[test]
fn mcp_self_hosted_protocol_initialize_catalog_and_errors() {
    let mut mcp = McpClient::spawn();
    let init = mcp.send_rpc(&json!({ "jsonrpc": "2.0", "id": 100, "method": "initialize" }));
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        json!("terrane-oracle")
    );

    let catalog = mcp.send_rpc(&json!({ "jsonrpc": "2.0", "id": 101, "method": "tools/list" }));
    assert_eq!(
        catalog["result"]["tools"].as_array().expect("tools").len(),
        9
    );

    // Notification produces no response; next request's id proves it was silently ignored.
    mcp.send_notification(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    let parse_err = mcp.send_raw_line("{not valid json");
    assert_eq!(parse_err["error"]["code"], json!(-32700));
}

#[test]
fn mcp_prove_returns_is_error_when_static_check_fails() {
    let mut mcp = McpClient::spawn();
    let invalid_mod = "(module broken
                         (fn bad
                           (params (val x i64))
                           (eff)
                           (ret i64)
                           (body (ret ?todo))))";
    let (_, put_err) = mcp.call_tool(1, "terrane_graph_put", &json!({ "source": invalid_mod }));
    assert!(!put_err);

    let (prove_payload, is_err) = mcp.call_tool(2, "terrane_prove", &json!({}));
    assert!(
        is_err,
        "terrane_prove must set isError=true when static checking fails, got: {prove_payload}"
    );
    let err_msg = prove_payload["error"].as_str().expect("error string");
    assert!(
        err_msg.contains("static check") && err_msg.contains("todo"),
        "expected CheckReport details in error message, got: {err_msg}"
    );
}

#[test]
fn mcp_prove_supports_smt_mode_unbounded_checked_bv_and_rejects_invalid() {
    let mut mcp = McpClient::spawn();
    let src = "(module arith
      (fn ring_add_sub
        (params (val a i64) (val b i64))
        (eff)
        (ens (eq result a))
        (ret i64)
        (body (ret (sub (add a b) b)))))";
    assert!(
        !mcp.call_tool(1, "terrane_graph_put", &json!({ "source": src }))
            .1
    );

    for (id, mode, want) in [
        (2, "unbounded", true),
        (3, "checked", false),
        (4, "bv", true),
    ] {
        let arg = json!({ "smt_mode": mode });
        let (rep, err) = mcp.call_tool(id, "terrane_prove", &arg);
        assert!(!err && rep["all_proved"] == want, "{mode}: {rep}");
    }
    let bad = json!({ "smt_mode": "bogus" });
    assert!(mcp.call_tool(5, "terrane_prove", &bad).1);
}

#[test]
fn mcp_file_backed_prove_fn_and_verify_file_tools() {
    let mut mcp = McpClient::spawn();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();

    let trn_path = root.join("plates/examples/.trn/ring_math.trn");
    let (prove_rep, prove_err) = mcp.call_tool(
        10,
        "terrane_prove_fn",
        &json!({
            "path": trn_path.to_str().expect("utf8 path"),
            "function": "clamp_add"
        }),
    );
    assert!(!prove_err, "terrane_prove_fn failed: {prove_rep}");
    assert_eq!(prove_rep["all_proved"], true);
    let obs = prove_rep["obligations"].as_array().expect("obligations");
    assert_ne!(obs.len(), 0);
    assert!(obs.iter().all(|o| o["function"] == "clamp_add"));

    let spec_path = root.join("plates/examples/ring_math.trn.v.md");
    let (ver_rep, ver_err) = mcp.call_tool(
        11,
        "terrane_verify_file",
        &json!({
            "spec_path": spec_path.to_str().expect("utf8 spec path")
        }),
    );
    assert!(!ver_err, "terrane_verify_file failed: {ver_rep}");
    assert_eq!(ver_rep["passed"], true);

    let (std_rep, std_err) =
        mcp.call_tool(12, "terrane_std_catalog", &json!({ "filter": "btree" }));
    assert!(!std_err, "terrane_std_catalog failed: {std_rep}");
    assert_eq!(std_rep["count"], json!(1));
    let mods = std_rep["modules"].as_array().expect("modules array");
    assert_eq!(mods[0]["module"], json!("std/alloc/btree_map"));
    assert_eq!(mods[0]["permissions"], json!("alloc"));
    assert!(
        mods[0]["exports"]
            .as_array()
            .expect("exports")
            .iter()
            .any(|s| s.as_str().is_some_and(|e| e.starts_with("btree_new(")))
    );
}
