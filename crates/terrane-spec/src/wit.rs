//! Exports a `.trnspec` boundary specification as a standard WebAssembly Interface Types (`.wit`) world.

use crate::ast::Spec;
use std::fmt::Write;
use terrane_ir::{Effect, Type};

/// Formats `spec` as a WebAssembly Component Model `.wit` package + world definition.
#[must_use]
pub fn export_wit(spec: &Spec) -> String {
    let mut out = String::new();
    let pkg_name = sanitize_wit_ident(&spec.name);
    let _ = writeln!(out, "package terrane:{pkg_name}@0.1.0;\n");

    let _ = writeln!(out, "world {pkg_name} {{");
    for eff in &spec.capabilities.allow {
        if spec.capabilities.deny.contains(eff) {
            continue;
        }
        match eff {
            Effect::Io => {
                let _ = writeln!(out, "  import io-write-i64: func(value: s64);");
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
        }
    }

    for exp in &spec.exports {
        let fn_name = sanitize_wit_ident(&exp.name);
        let params: Vec<String> = exp
            .params
            .iter()
            .map(|p| format!("{}: {}", sanitize_wit_ident(&p.name), wit_type(p.ty)))
            .collect();
        if exp.ret == Type::Unit {
            let _ = writeln!(out, "  export {fn_name}: func({});", params.join(", "));
        } else {
            let _ = writeln!(
                out,
                "  export {fn_name}: func({}) -> {};",
                params.join(", "),
                wit_type(exp.ret)
            );
        }
    }
    out.push_str("}\n");
    out
}

const fn wit_type(ty: Type) -> &'static str {
    match ty {
        Type::I32 => "s32",
        Type::I64 => "s64",
        Type::F64 => "f64",
        Type::Bool => "bool",
        Type::Unit => "tuple<>",
        Type::Buf => "list<s64>",
        Type::Bytes => "list<u8>",
    }
}

fn sanitize_wit_ident(raw: &str) -> String {
    raw.replace('_', "-")
}
