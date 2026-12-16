//! End-to-end integration tests for the verified `std/json` plate (`std/json/parser` and
//! `std/json/builder`), including full builder -> parser roundtrips, 64-level nesting cap,
//! RFC 8259 edge cases, and `terrane std list json` discovery (live + embedded).

use std::fs;
use std::path::Path;
use std::process::Command;

use terrane::spec::{VerifyConfig, parse_spec, resolve_and_link, verify_module_against_spec};
use terrane::wasm::{OutputKind, RunConfig, emit_wasm, parse_module, run_wasm_with_bytes};

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

const ROUNDTRIP_SPEC: &str = r#"# json_roundtrip/rt

Full roundtrip consumer exercising every `std/json/builder` and `std/json/parser` export.

## Dependencies
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `build_complex(msg: bytes) -> bytes`

Builds a nested JSON payload exercising all `JsonBuilder` methods.

- Given `len(msg) <= 128`
- Returns `len(result) >= 1`

### `verify_roundtrip(msg: bytes) -> int`

Builds with `JsonBuilder`, validates and extracts all fields with `std/json/parser`, returning `1` iff every assertion holds.

- Given `len(msg) <= 128`
- Returns `0 <= result <= 1`

| msg | returns |
| --- | --- |
| "hello\n\"world\"\\ok" | 1 |
| b"ctrl:\t\r\x08\x0c" | 1 |
| "" | 1 |
"#;

const ROUNDTRIP_MODULE: &str = r#"(module json_roundtrip/rt
  (fn build_complex
    (params (ref msg bytes))
    (eff alloc)
    (req (le (len msg) 128))
    (ens (ge (len result) 1))
    (ret bytes)
    (body
      (let b (call std/json/builder::json_new 128))
      (do (call std/json/builder::json_begin_object b))
      (do (call std/json/builder::json_field_i64 b "min" -9223372036854775808))
      (do (call std/json/builder::json_field_i64 b "max" 9223372036854775807))
      (do (call std/json/builder::json_field_bool b "ok" true))
      (do (call std/json/builder::json_field_bool b "flag" false))
      (do (call std/json/builder::json_field_null b "empty"))
      (do (call std/json/builder::json_field_str b "msg" msg))
      (do (call std/json/builder::json_key b "raw"))
      (do (call std/json/builder::json_raw b "{\"nested\":3.14e-2}"))
      (do (call std/json/builder::json_key b "items"))
      (do (call std/json/builder::json_begin_array b))
      (do (call std/json/builder::json_null b))
      (do (call std/json/builder::json_bool b false))
      (do (call std/json/builder::json_i64 b -42))
      (do (call std/json/builder::json_str b "tag"))
      (do (call std/json/builder::json_begin_object b))
      (do (call std/json/builder::json_field_i64 b "k" 7))
      (do (call std/json/builder::json_end_object b))
      (do (call std/json/builder::json_end_array b))
      (do (call std/json/builder::json_end_object b))
      (ret (call std/json/builder::json_finish b))))

  (fn bytes_match
    (params (ref a bytes) (ref b bytes))
    (eff)
    (ret bool)
    (body
      (let na (len a))
      (if (ne na (len b)) (then (ret false)))
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i na)))
        (decreases (sub na i))
        (lt i na)
        (if (ne (load_u8 a i) (load_u8 b i)) (then (ret false)))
        (set i (add i 1)))
      (ret true)))

  (fn verify_roundtrip
    (params (ref msg bytes))
    (eff alloc)
    (req (le (len msg) 128))
    (ens (and (ge result 0) (le result 1)))
    (ret i64)
    (body
      (let doc (call build_complex msg))
      (let n (len doc))
      (if (not (call std/json/parser::validate doc)) (then (ret 0)))
      (if (ne (call std/json/parser::value_kind doc 0 n) 6) (then (ret 0)))
      (if (not (call std/json/parser::has_key doc "empty")) (then (ret 0)))
      (if (call std/json/parser::has_key doc "nope") (then (ret 0)))
      (if (ne (call std/json/parser::get_i64_or doc "min" 0) -9223372036854775808) (then (ret 0)))
      (if (ne (call std/json/parser::get_i64_or doc "max" 0) 9223372036854775807) (then (ret 0)))
      (if (not (call std/json/parser::get_bool_or doc "ok" false)) (then (ret 0)))
      (if (call std/json/parser::get_bool_or doc "flag" true) (then (ret 0)))
      (let decoded (call std/json/parser::get_string_or doc "msg" "FALLBACK"))
      (if (not (call bytes_match decoded msg)) (then (ret 0)))

      (let span (alloc 2))
      (if (ne (call std/json/parser::object_find_span doc 0 n "empty" span) 1) (then (ret 0)))
      (let es (load span 0))
      (let ee (load span 1))
      (if (or (lt es 0) (lt ee es) (gt ee n)) (then (ret 0)))
      (if (not (call std/json/parser::is_null_span doc es ee)) (then (ret 0)))

      (if (ne (call std/json/parser::object_find_span doc 0 n "items" span) 1) (then (ret 0)))
      (let is0 (load span 0))
      (let ie0 (load span 1))
      (if (or (lt is0 0) (lt ie0 is0) (gt ie0 n)) (then (ret 0)))
      (if (ne (call std/json/parser::array_len doc is0 ie0) 5) (then (ret 0)))

      (if (ne (call std/json/parser::array_get_span doc is0 ie0 2 span) 1) (then (ret 0)))
      (let e2s (load span 0))
      (let e2e (load span 1))
      (if (or (lt e2s 0) (lt e2e e2s) (gt e2e n)) (then (ret 0)))
      (if (ne (call std/json/parser::parse_i64_span doc e2s e2e 0) -42) (then (ret 0)))

      (if (ne (call std/json/parser::array_get_span doc is0 ie0 4 span) 1) (then (ret 0)))
      (let e4s (load span 0))
      (let e4e (load span 1))
      (if (or (lt e4s 0) (lt e4e e4s) (gt e4e n)) (then (ret 0)))
      (if (ne (call std/json/parser::object_find_span doc e4s e4e "k" span) 1) (then (ret 0)))
      (let ks (load span 0))
      (let ke (load span 1))
      (if (or (lt ks 0) (lt ke ks) (gt ke n)) (then (ret 0)))
      (if (ne (call std/json/parser::parse_i64_span doc ks ke 0) 7) (then (ret 0)))

      (ret 1))))
"#;

#[test]
fn std_json_builder_and_parser_full_roundtrip() {
    let plates_dir = repo_root().join("plates");
    let parsed_spec = parse_spec(ROUNDTRIP_SPEC).expect("parse spec");
    let parsed_mod = parse_module(ROUNDTRIP_MODULE).expect("parse module");
    let cfg = VerifyConfig {
        plate_search_roots: vec![plates_dir.clone()],
        ..VerifyConfig::default()
    };
    let report = verify_module_against_spec(&parsed_spec, &parsed_mod, &cfg);
    assert!(
        report.passed,
        "roundtrip verify failed: {:?}",
        report.failures
    );

    // Also link & run compiled Wasm directly on all 32 ASCII control bytes 0x00..=0x1F!
    let linked = resolve_and_link(&parsed_spec, &parsed_mod, &[plates_dir]).expect("link");
    let wasm = emit_wasm(&linked.module).expect("emit linked wasm");
    let all_ctrl: Vec<u8> = (0u8..32u8).collect();
    let res = run_wasm_with_bytes(
        &wasm,
        "verify_roundtrip",
        &all_ctrl,
        &[],
        OutputKind::Scalar,
        &RunConfig::default(),
    )
    .expect("run control-byte roundtrip");
    assert_eq!(
        res.return_i64, 1,
        "all 32 control bytes must roundtrip cleanly"
    );
}

#[test]
fn std_json_parser_nesting_depth_64_cap_and_rfc8259_edges() {
    let parser_src = fs::read_to_string(repo_root().join("plates/std/json/.trn/parser.trn"))
        .expect("read parser.trn");
    let wasm = emit_wasm(&parse_module(&parser_src).expect("parse")).expect("emit");

    let check_valid = |input: &[u8]| -> bool {
        let r = run_wasm_with_bytes(
            &wasm,
            "validate",
            input,
            &[],
            OutputKind::Scalar,
            &RunConfig::default(),
        )
        .expect("run validate");
        r.return_i64 == 1
    };

    // Exact 64-level array nesting is accepted; 65-level is rejected.
    let arr64 = format!("{}{}", "[".repeat(64), "]".repeat(64));
    let arr65 = format!("{}{}", "[".repeat(65), "]".repeat(65));
    assert!(check_valid(arr64.as_bytes()), "depth 64 arrays must pass");
    assert!(!check_valid(arr65.as_bytes()), "depth 65 arrays must fail");

    // Exact 64-level object nesting is accepted; 65-level is rejected.
    let obj64 = format!("{}1{}", "{\"a\":".repeat(64), "}".repeat(64));
    let obj65 = format!("{}1{}", "{\"a\":".repeat(65), "}".repeat(65));
    assert!(check_valid(obj64.as_bytes()), "depth 64 objects must pass");
    assert!(!check_valid(obj65.as_bytes()), "depth 65 objects must fail");

    // Strict RFC 8259 rejections.
    for bad in [
        &b"\"raw\x01ctrl\""[..],
        &b"-01"[..],
        &b".5"[..],
        &b"1e"[..],
        &b"1e-"[..],
        &b"\"\\u123\""[..],
        &b"\"\\u123g\""[..],
        &b"{\"a\":1, \"b\":}"[..],
        &b"[1 2]"[..],
    ] {
        assert!(
            !check_valid(bad),
            "expected invalid JSON: {:?}",
            String::from_utf8_lossy(bad)
        );
    }

    // Lone high & low surrogates fail unescape_string (return empty bytes).
    for bad_surrogate in [b"\"\\uD800\"".as_slice(), b"\"\\uDC00\"".as_slice()] {
        let r = run_wasm_with_bytes(
            &wasm,
            "unescape_string",
            bad_surrogate,
            &[0, i64::try_from(bad_surrogate.len()).expect("len fits i64")],
            OutputKind::Bytes,
            &RunConfig::default(),
        )
        .expect("run unescape_string");
        assert!(
            r.output_bytes.as_deref().unwrap_or_default().is_empty(),
            "lone surrogate should return empty bytes, got {:?}",
            r.output_bytes
        );
    }
}

#[test]
fn std_catalog_lists_std_json_live_and_embedded() {
    // 1. Live workspace plates/std
    let live = Command::new(terrane_bin())
        .args(["std", "list", "json", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("run live std list");
    assert!(
        live.status.success(),
        "live std list json failed: {}",
        String::from_utf8_lossy(&live.stderr)
    );
    let live_json: serde_json::Value =
        serde_json::from_slice(&live.stdout).expect("parse live JSON");
    let mods = live_json["modules"].as_array().expect("modules array");
    let names: Vec<&str> = mods.iter().filter_map(|m| m["module"].as_str()).collect();
    assert!(
        names.contains(&"std/json/parser") && names.contains(&"std/json/builder"),
        "expected std/json/parser & std/json/builder in live catalog, got {names:?}"
    );

    // 2. Embedded fallback (directory with no plates/std)
    let isolated = std::env::temp_dir().join(format!(
        "terrane_std_json_cat_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&isolated);
    fs::create_dir_all(&isolated).expect("mkdir");

    let emb = Command::new(terrane_bin())
        .args(["std", "list", "json", "--json"])
        .current_dir(&isolated)
        .output()
        .expect("run embedded std list");
    assert!(
        emb.status.success(),
        "embedded std list json failed: {}",
        String::from_utf8_lossy(&emb.stderr)
    );
    let emb_json: serde_json::Value =
        serde_json::from_slice(&emb.stdout).expect("parse embedded JSON");
    let emb_names: Vec<&str> = emb_json["modules"]
        .as_array()
        .expect("modules array")
        .iter()
        .filter_map(|m| m["module"].as_str())
        .collect();
    assert!(
        emb_names.contains(&"std/json/parser") && emb_names.contains(&"std/json/builder"),
        "expected std/json/parser & std/json/builder in embedded catalog, got {emb_names:?}"
    );

    let _ = fs::remove_dir_all(&isolated);
}
