//! End-to-end IR S-expression parsing and BLAKE3 semantic graph tests backed by
//! Terrane's embedded self-hosted `sexpr_lexer.wasm` + `sexpr_parser.wasm`.

use terrane::ir::{GraphStore, NodeHash, SExprError, format_module};
use terrane::wasm::{parse_function, parse_module, parse_sexpr_summary};

#[test]
fn parses_nested_sexpr_with_comments() {
    let src = "; header comment\n(fn add (ret 42)) ; inline\n";
    let parsed = parse_sexpr_summary(src)
        .expect("wasm run")
        .expect("should parse");
    assert_eq!(parsed.top_level_forms, 1);
}

#[test]
fn rejects_unclosed_paren() {
    let err = parse_sexpr_summary("(module a (fn f")
        .expect("wasm run")
        .expect_err("must fail");
    assert!(matches!(err, SExprError::UnclosedList { .. }));
}

#[test]
fn parses_string_literals_escapes_and_rejects_unterminated() {
    let src = r#"(module s
      (fn f
        (params)
        (eff)
        (ret bytes)
        (body (ret "hi\t\"there\"\\\n"))))"#;
    let m = parse_module(src).expect("valid string literal");
    let printed = format_module(&m);
    let reparsed = parse_module(&printed).expect("roundtrip formatted string");
    assert_eq!(format_module(&reparsed), printed);

    let empty = r#"(module s (fn f (params) (eff) (ret bytes) (body (ret ""))))"#;
    assert!(parse_module(empty).is_ok());

    let unterminated = r#"(module s (fn f (params) (eff) (ret bytes) (body (ret "oops))))"#;
    assert!(parse_module(unterminated).is_err());

    let bad_escape = r#"(module s (fn f (params) (eff) (ret bytes) (body (ret "bad\q"))))"#;
    assert!(parse_module(bad_escape).is_err());
}

#[test]
fn canonical_hash_ignores_whitespace_and_comments() {
    let a = parse_function(
        "; comment\n(fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 1))))",
    )
    .expect("parse a");
    let b = parse_function(
        "(fn   inc\n  (params (val x i64))\n  (eff)\n  (ret i64)\n  (body\n    (ret (add x 1))))",
    )
    .expect("parse b");
    assert_eq!(NodeHash::of_function(&a), NodeHash::of_function(&b));
}

#[test]
fn graph_tracks_transitive_invalidation() {
    let m = parse_module(
        "(module demo
           (fn leaf (params (val x i64)) (eff) (ret i64) (body (ret (add x 1))))
           (fn mid (params (val x i64)) (eff) (ret i64) (body (ret (call leaf x))))
           (fn top (params (val x i64)) (eff) (ret i64) (body (ret (call mid x)))))",
    )
    .expect("parse module");
    let mut store = GraphStore::from_module(&m);

    let updated_leaf =
        parse_function("(fn leaf (params (val x i64)) (eff) (ret i64) (body (ret (add x 2))))")
            .expect("parse leaf");
    let patch = store.upsert_function(updated_leaf);
    assert_eq!(patch.changed, vec!["leaf"]);
    assert!(patch.invalidated.contains("leaf"));
    assert!(patch.invalidated.contains("mid"));
    assert!(patch.invalidated.contains("top"));

    let snap = store.snapshot();
    assert_eq!(snap.root_hash.0.len(), 16);
    let mid_node = snap
        .nodes
        .iter()
        .find(|n| n.name == "mid")
        .expect("mid node");
    assert!(mid_node.callers.contains("top"));
    assert!(mid_node.callees.contains("leaf"));
}

#[test]
fn invalid_use_declaration_reports_source_line_and_col() {
    let bad = "(module demo\n  (use std/core/cursor cur)\n  (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))";
    let err = parse_module(bad).expect_err("missing `as` in (use ...) must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("at 2:3:") && msg.contains("invalid (use <module> as <alias>)"),
        "expected exact 2:3 span, got: {msg}"
    );
}
