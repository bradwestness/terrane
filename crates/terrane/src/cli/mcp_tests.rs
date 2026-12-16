use super::*;
use serde_json::json;

fn send_rpc(state: &mut OracleState, req: &Value) -> Option<Value> {
    let line = req.to_string();
    state
        .handle_line(&line)
        .map(|s| serde_json::from_str(&s).expect("valid JSON-RPC response"))
}

fn call_tool(state: &mut OracleState, id: i64, name: &str, arguments: &Value) -> (Value, bool) {
    let resp = send_rpc(
        state,
        &json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }),
    )
    .expect("response");
    assert!(resp.get("error").is_none(), "unexpected RPC error: {resp}");
    let result = &resp["result"];
    let is_error = result["isError"].as_bool().expect("isError bool");
    let text = result["content"][0]["text"].as_str().expect("content text");
    let payload: Value = serde_json::from_str(text).expect("valid JSON text payload");
    (payload, is_error)
}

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

    let (_, put_err) = call_tool(
        &mut state,
        1,
        "terrane_graph_put",
        &json!({ "source": src }),
    );
    assert!(!put_err);

    let (proof_json, prove_err) = call_tool(&mut state, 2, "terrane_prove", &json!({}));
    assert!(!prove_err);
    assert_eq!(proof_json["all_proved"], json!(true));

    let (run_json, run_err) = call_tool(
        &mut state,
        3,
        "terrane_run",
        &json!({ "function": "inc", "args": [41] }),
    );
    assert!(!run_err);
    assert_eq!(run_json["return_value"], json!("42"));
}

#[test]
fn mcp_graph_put_accepts_comment_prefixed_module_and_spaced_head() {
    let mut state = OracleState::new();
    let commented_mod = "; leading comment\n  ; second comment\n(module ring\n  (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    let (put_json, put_err) = call_tool(
        &mut state,
        1,
        "terrane_graph_put",
        &json!({ "source": commented_mod }),
    );
    assert!(!put_err, "unexpected error: {put_json}");
    assert_eq!(put_json["module"], json!("ring"));

    let spaced_mod =
        "( ; inline comment\n  module spaced\n  (fn zero (params) (eff) (ret i64) (body (ret 0))))";
    let (spaced_json, spaced_err) = call_tool(
        &mut state,
        2,
        "terrane_graph_put",
        &json!({ "source": spaced_mod }),
    );
    assert!(!spaced_err, "unexpected error: {spaced_json}");
    assert_eq!(spaced_json["module"], json!("spaced"));

    let commented_fn = "; standalone function\n(fn one (params) (eff) (ret i64) (body (ret 1)))";
    let (fn_json, fn_err) = call_tool(
        &mut state,
        3,
        "terrane_graph_put",
        &json!({ "source": commented_fn }),
    );
    assert!(!fn_err, "unexpected error: {fn_json}");
    assert_eq!(fn_json["module"], json!("spaced"));
}

#[test]
fn mcp_rejects_malformed_optional_tool_arguments() {
    let mut state = OracleState::new();
    let src = "(module demo
                 (fn inc
                   (params (val x i64))
                   (eff)
                   (ret i64)
                   (body (ret (add x 1)))))";
    let (_, put_err) = call_tool(
        &mut state,
        1,
        "terrane_graph_put",
        &json!({ "source": src }),
    );
    assert!(!put_err);

    // Non-i64 element inside `args` must fail rather than being silently dropped.
    let (bad_elem, is_err) = call_tool(
        &mut state,
        2,
        "terrane_run",
        &json!({ "function": "inc", "args": ["41"] }),
    );
    assert!(is_err, "expected error for string in args: {bad_elem}");

    // Non-array `args` must fail rather than silently defaulting to `[]`.
    let (bad_arr, is_err) = call_tool(
        &mut state,
        3,
        "terrane_run",
        &json!({ "function": "inc", "args": "41" }),
    );
    assert!(is_err, "expected error for non-array args: {bad_arr}");

    // Negative `fuel_limit` must fail rather than silently falling back to default.
    let (bad_fuel, is_err) = call_tool(
        &mut state,
        4,
        "terrane_run",
        &json!({ "function": "inc", "args": [1], "fuel_limit": -5 }),
    );
    assert!(is_err, "expected error for negative fuel_limit: {bad_fuel}");

    // String `seed` on `terrane_run` must fail.
    let (bad_seed, is_err) = call_tool(
        &mut state,
        5,
        "terrane_run",
        &json!({ "function": "inc", "args": [1], "seed": "123" }),
    );
    assert!(is_err, "expected error for non-u64 seed: {bad_seed}");

    // Non-string `z3` on `terrane_prove` must fail.
    let (bad_z3, is_err) = call_tool(&mut state, 6, "terrane_prove", &json!({ "z3": 42 }));
    assert!(is_err, "expected error for non-string z3: {bad_z3}");

    // Malformed `seed` and `z3` on `terrane_verify_spec` must fail.
    let spec = "spec demo v1 { export fn inc(x: i64) -> i64 }";
    let (bad_spec_seed, is_err) = call_tool(
        &mut state,
        7,
        "terrane_verify_spec",
        &json!({ "spec": spec, "seed": -1 }),
    );
    assert!(
        is_err,
        "expected error for negative verify_spec seed: {bad_spec_seed}"
    );

    let (bad_spec_z3, is_err) = call_tool(
        &mut state,
        8,
        "terrane_verify_spec",
        &json!({ "spec": spec, "z3": false }),
    );
    assert!(
        is_err,
        "expected error for non-string verify_spec z3: {bad_spec_z3}"
    );

    // Non-object `arguments` must fail with JSON-RPC -32602 (handled inside cli.wasm).
    let bad_args_resp = send_rpc(
        &mut state,
        &json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "name": "terrane_check", "arguments": 123 }
        }),
    )
    .expect("response");
    assert_eq!(bad_args_resp["error"]["code"], json!(-32602));
}

#[test]
fn mcp_self_hosted_protocol_initialize_catalog_and_errors() {
    let mut state = OracleState::new();
    let init = send_rpc(
        &mut state,
        &json!({ "jsonrpc": "2.0", "id": 100, "method": "initialize" }),
    )
    .expect("init response");
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        json!("terrane-oracle")
    );

    let catalog = send_rpc(
        &mut state,
        &json!({ "jsonrpc": "2.0", "id": 101, "method": "tools/list" }),
    )
    .expect("tools/list response");
    assert_eq!(
        catalog["result"]["tools"].as_array().expect("tools").len(),
        9
    );

    assert!(
        send_rpc(
            &mut state,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        )
        .is_none()
    );

    let parse_err: Value = serde_json::from_str(
        &state
            .handle_line("{not valid json")
            .expect("parse error response"),
    )
    .expect("valid error JSON");
    assert_eq!(parse_err["error"]["code"], json!(-32700));
}

#[test]
fn mcp_prove_returns_is_error_when_static_check_fails() {
    let mut state = OracleState::new();
    let invalid_mod = "(module broken
                         (fn bad
                           (params (val x i64))
                           (eff)
                           (ret i64)
                           (body (ret ?todo))))";
    let (_, put_err) = call_tool(
        &mut state,
        1,
        "terrane_graph_put",
        &json!({ "source": invalid_mod }),
    );
    assert!(!put_err);

    let (prove_payload, is_err) = call_tool(&mut state, 2, "terrane_prove", &json!({}));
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
fn mcp_prove_supports_smt_mode_int_checked_bv64_and_rejects_invalid() {
    let mut state = OracleState::new();
    let src = "(module arith
      (fn ring_add_sub
        (params (val a i64) (val b i64))
        (eff)
        (ens (eq result a))
        (ret i64)
        (body (ret (sub (add a b) b)))))";
    let (_, put_err) = call_tool(
        &mut state,
        1,
        "terrane_graph_put",
        &json!({ "source": src }),
    );
    assert!(!put_err);

    let (int_rep, int_err) = call_tool(
        &mut state,
        2,
        "terrane_prove",
        &json!({ "smt_mode": "int" }),
    );
    assert!(!int_err && int_rep["all_proved"] == true, "{int_rep}");

    let (chk_rep, chk_err) = call_tool(
        &mut state,
        3,
        "terrane_prove",
        &json!({ "smt_mode": "checked" }),
    );
    assert!(!chk_err && chk_rep["all_proved"] == false, "{chk_rep}");

    let (bv_rep, bv_err) = call_tool(
        &mut state,
        4,
        "terrane_prove",
        &json!({ "smt_mode": "bv64" }),
    );
    assert!(!bv_err && bv_rep["all_proved"] == true, "{bv_rep}");

    let (_, bad_err) = call_tool(
        &mut state,
        5,
        "terrane_prove",
        &json!({ "smt_mode": "bogus" }),
    );
    assert!(bad_err, "invalid smt_mode must return isError=true");
}

#[test]
fn mcp_file_backed_prove_fn_and_verify_file_tools() {
    let mut state = OracleState::new();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();

    let trn_path = root.join("plates/examples/.trn/ring_math.trn");
    let (prove_rep, prove_err) = call_tool(
        &mut state,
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
    let (ver_rep, ver_err) = call_tool(
        &mut state,
        11,
        "terrane_verify_file",
        &json!({
            "spec_path": spec_path.to_str().expect("utf8 spec path")
        }),
    );
    assert!(!ver_err, "terrane_verify_file failed: {ver_rep}");
    assert_eq!(ver_rep["passed"], true);

    let (std_rep, std_err) = call_tool(
        &mut state,
        12,
        "terrane_std_catalog",
        &json!({ "filter": "btree" }),
    );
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
