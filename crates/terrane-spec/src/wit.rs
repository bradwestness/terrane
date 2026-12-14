//! Exports a `.trn.md` boundary specification as a standard
//! WebAssembly Interface Types (`.wit`) world, mapping hierarchical namespaces
//! (`compiler/sexpr/lexer`) cleanly to WIT `package compiler:sexpr-lexer@0.1.0;`.

use crate::ast::Spec;
use std::fmt::Write;
use terrane_ir::{Effect, Type};

/// Formats `spec` as a WebAssembly Component Model `.wit` package + world definition.
#[must_use]
pub fn export_wit(spec: &Spec) -> String {
    let mut out = String::new();
    let (wit_ns, wit_pkg) = split_wit_namespace(&spec.name);
    let _ = writeln!(out, "package {wit_ns}:{wit_pkg}@0.1.0;\n");

    if let Some(doc) = &spec.doc {
        write_wit_doc(&mut out, "", doc);
    }
    let _ = writeln!(out, "world {wit_pkg} {{");
    for eff in &spec.capabilities.allow {
        if spec.capabilities.deny.contains(eff) {
            continue;
        }
        match eff {
            Effect::Io => {
                let _ = writeln!(out, "  import io-write-i64: func(value: s64);");
                let _ = writeln!(out, "  import io-write-bytes: func(data: list<u8>);");
            }
            Effect::Clock => {
                let _ = writeln!(out, "  import clock-now: func() -> s64;");
            }
            Effect::Rng => {
                let _ = writeln!(out, "  import rng-next-i64: func() -> s64;");
            }
            Effect::Alloc => {
                let _ = writeln!(
                    out,
                    "  // capability: linear-memory arena allocation enabled"
                );
            }
            Effect::Async => {
                let _ = writeln!(out, "  // capability: WASI 0.3 structured async enabled");
                let _ = writeln!(out, "  import async-sleep-ms: func(ms: s64);");
                let _ = writeln!(out, "  import async-yield: func();");
            }
        }
    }

    for exp in &spec.exports {
        if let Some(doc) = &exp.doc {
            write_wit_doc(&mut out, "  ", doc);
        }
        let fn_name = sanitize_wit_ident(&exp.name);
        let params: Vec<String> = exp
            .params
            .iter()
            .map(|p| format!("{}: {}", sanitize_wit_ident(&p.name), wit_type(&p.ty)))
            .collect();
        if exp.ret == Type::Unit {
            let _ = writeln!(out, "  export {fn_name}: func({});", params.join(", "));
        } else {
            let _ = writeln!(
                out,
                "  export {fn_name}: func({}) -> {};",
                params.join(", "),
                wit_type(&exp.ret)
            );
        }
    }
    out.push_str("}\n");
    out
}

fn write_wit_doc(out: &mut String, indent: &str, doc: &str) {
    for line in doc.lines() {
        let t = line.trim();
        if t.is_empty() {
            let _ = writeln!(out, "{indent}///");
        } else {
            let _ = writeln!(out, "{indent}/// {t}");
        }
    }
}

fn split_wit_namespace(name: &str) -> (String, String) {
    if let Some((first, rest)) = name.split_once('/') {
        let ns = sanitize_wit_ident(first);
        let pkg = rest
            .split('/')
            .map(sanitize_wit_ident)
            .collect::<Vec<_>>()
            .join("-");
        (ns, pkg)
    } else {
        ("terrane".to_owned(), sanitize_wit_ident(name))
    }
}

fn wit_type(ty: &Type) -> String {
    match ty {
        Type::I32 => "s32".to_owned(),
        Type::I64 => "s64".to_owned(),
        Type::F64 => "f64".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Unit => "tuple<>".to_owned(),
        Type::Buf => "list<s64>".to_owned(),
        Type::Bytes => "list<u8>".to_owned(),
        Type::Named(name) => sanitize_wit_ident(name),
    }
}

fn sanitize_wit_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch == '_' || ch == '-' {
            if !out.is_empty() && !prev_dash {
                out.push('-');
                prev_dash = true;
            }
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "mod".to_owned()
    } else {
        out
    }
}
