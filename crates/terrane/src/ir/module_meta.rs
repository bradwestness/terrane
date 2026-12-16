//! Minimal S-expression metadata decoder and canonical module printer for Terrane IR.
//!
//! Full semantic validation runs inside `compiler/bootstrap/ir_checker.wasm`. This module
//! extracts only the lightweight signature metadata (`Module`, `Function`, `StructDef`, `EnumDef`,
//! `ConstDef`) needed by the Wasmtime typed host bridge, BLAKE3 semantic graph, and Plate linker.

use crate::ir::ast::{
    ConstDef, Effect, EnumDef, FieldDef, Function, Module, Param, ParamMode, Span, StructDef, Type,
    VariantDef,
};
use crate::ir::sexpr::{SExpr, SExprError, format_sexpr, unescape_string_atom};
use std::collections::BTreeSet;
use thiserror::Error;

/// Errors produced when decoding module/function metadata from parsed S-expressions.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// S-expression lexing or bracket-matching error.
    #[error(transparent)]
    SExpr(#[from] SExprError),
    /// Structural IR metadata error at a specific source location.
    #[error("parse error at {line}:{col}: {message}")]
    Syntax {
        /// 1-based line.
        line: usize,
        /// 1-based column.
        col: usize,
        /// Diagnostic message.
        message: String,
    },
}

fn err(span: Span, msg: impl Into<String>) -> ParseError {
    ParseError::Syntax {
        line: span.line,
        col: span.col,
        message: msg.into(),
    }
}

fn expect_atom(expr: &SExpr, what: &str) -> Result<String, ParseError> {
    match expr {
        SExpr::Atom(s, _) => Ok(s.clone()),
        SExpr::List(_, sp) => Err(err(*sp, format!("expected {what}, found list"))),
    }
}

fn expect_list<'a>(expr: &'a SExpr, what: &str) -> Result<(&'a [SExpr], Span), ParseError> {
    match expr {
        SExpr::List(items, sp) => Ok((items.as_slice(), *sp)),
        SExpr::Atom(s, sp) => Err(err(*sp, format!("expected {what}, found '{s}'"))),
    }
}

fn parse_type(expr: &SExpr) -> Result<Type, ParseError> {
    let tok = expect_atom(expr, "type")?;
    Ok(match tok.as_str() {
        "i32" => Type::I32,
        "i64" => Type::I64,
        "f64" => Type::F64,
        "bool" => Type::Bool,
        "unit" => Type::Unit,
        "buf" => Type::Buf,
        "bytes" => Type::Bytes,
        _ => Type::Named(tok),
    })
}

fn parse_effect(expr: &SExpr) -> Result<Effect, ParseError> {
    let tok = expect_atom(expr, "effect")?;
    match tok.as_str() {
        "io" => Ok(Effect::Io),
        "clock" => Ok(Effect::Clock),
        "rng" => Ok(Effect::Rng),
        "alloc" => Ok(Effect::Alloc),
        "async" => Ok(Effect::Async),
        "fs" => Ok(Effect::Fs),
        "http" => Ok(Effect::Http),
        "db" => Ok(Effect::Db),
        "net" => Ok(Effect::Net),
        "smt" => Ok(Effect::Smt),
        "wasm" => Ok(Effect::Wasm),
        other => Err(err(expr.span(), format!("unknown effect '{other}'"))),
    }
}

fn parse_param_mode(expr: &SExpr) -> Result<ParamMode, ParseError> {
    let tok = expect_atom(expr, "param mode")?;
    match tok.as_str() {
        "val" => Ok(ParamMode::Val),
        "mv" => Ok(ParamMode::Mv),
        "mut" => Ok(ParamMode::Mut),
        "ref" => Ok(ParamMode::Ref),
        other => Err(err(expr.span(), format!("unknown param mode '{other}'"))),
    }
}

fn validate_string_literals(expr: &SExpr) -> Result<(), ParseError> {
    match expr {
        SExpr::Atom(tok, sp) if tok.starts_with('"') => unescape_string_atom(tok)
            .map(|_| ())
            .map_err(|m| err(*sp, m)),
        SExpr::Atom(..) => Ok(()),
        SExpr::List(items, _) => {
            for item in items {
                validate_string_literals(item)?;
            }
            Ok(())
        }
    }
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_valid_namespace(s: &str) -> bool {
    !s.is_empty() && s.split('/').all(is_valid_ident)
}

fn is_valid_callee(s: &str) -> bool {
    match s.split_once("::") {
        Some((ns, fname)) => {
            !fname.contains("::") && is_valid_namespace(ns) && is_valid_ident(fname)
        }
        None => is_valid_ident(s),
    }
}

fn collect_sexpr_callees(expr: &SExpr, out: &mut BTreeSet<String>) -> Result<(), ParseError> {
    let SExpr::List(items, _) = expr else {
        return Ok(());
    };
    if items.len() >= 2
        && items[0].as_atom() == Some("call")
        && let Some(callee) = items[1].as_atom()
    {
        if !is_valid_callee(callee) {
            return Err(err(
                items[1].span(),
                format!("invalid callee identifier '{callee}'"),
            ));
        }
        out.insert(callee.to_owned());
    }
    for item in items {
        collect_sexpr_callees(item, out)?;
    }
    Ok(())
}

fn parse_struct_def(items: &[SExpr], span: Span) -> Result<StructDef, ParseError> {
    if items.len() < 2 {
        return Err(err(span, "(struct ...) requires a name"));
    }
    let name = expect_atom(&items[1], "struct name")?;
    let mut fields = Vec::with_capacity(items.len().saturating_sub(2));
    for f in &items[2..] {
        let (fl, fsp) = expect_list(f, "(field name type)")?;
        if fl.len() != 3 || fl[0].as_atom() != Some("field") {
            return Err(err(fsp, "expected (field <name> <type>)"));
        }
        fields.push(FieldDef {
            name: expect_atom(&fl[1], "field name")?,
            ty: parse_type(&fl[2])?,
        });
    }
    Ok(StructDef { name, fields, span })
}

fn parse_enum_def(items: &[SExpr], span: Span) -> Result<EnumDef, ParseError> {
    if items.len() < 2 {
        return Err(err(span, "(enum ...) requires a name"));
    }
    let name = expect_atom(&items[1], "enum name")?;
    let mut variants = Vec::with_capacity(items.len().saturating_sub(2));
    for v in &items[2..] {
        let (vl, vsp) = expect_list(v, "(variant Name ty...)")?;
        if vl.len() < 2 || vl[0].as_atom() != Some("variant") {
            return Err(err(vsp, "expected (variant <Name> <ty>...)"));
        }
        let vname = expect_atom(&vl[1], "variant name")?;
        let mut fields = Vec::with_capacity(vl.len().saturating_sub(2));
        for ty_expr in &vl[2..] {
            fields.push(parse_type(ty_expr)?);
        }
        variants.push(VariantDef {
            name: vname,
            fields,
        });
    }
    Ok(EnumDef {
        name,
        variants,
        span,
    })
}

fn parse_const_def(items: &[SExpr], span: Span) -> Result<ConstDef, ParseError> {
    if items.len() != 4 {
        return Err(err(span, "expected (const <NAME> <type> <literal>)"));
    }
    validate_string_literals(&items[3])?;
    Ok(ConstDef {
        name: expect_atom(&items[1], "const name")?,
        ty: parse_type(&items[2])?,
        raw_value: format_sexpr(&items[3]),
        span,
    })
}

fn parse_function_sexpr(expr: &SExpr) -> Result<Function, ParseError> {
    validate_string_literals(expr)?;
    let (items, span) = expect_list(expr, "(fn ...)")?;
    if items.len() < 2 || items[0].as_atom() != Some("fn") {
        return Err(err(span, "expected (fn <name> ...)"));
    }
    let name = expect_atom(&items[1], "function name")?;
    let mut params = Vec::new();
    let mut effects = BTreeSet::new();
    let mut ret = Type::Unit;
    let mut contract_count = 0usize;

    for clause in &items[2..] {
        let (cl, csp) = expect_list(clause, "function clause")?;
        let Some(head) = cl.first().and_then(SExpr::as_atom) else {
            return Err(err(csp, "empty function clause"));
        };
        match head {
            "params" => {
                for p in &cl[1..] {
                    let (pl, psp) = expect_list(p, "(mode name type)")?;
                    if pl.len() != 3 {
                        return Err(err(psp, "expected (<mode> <name> <type>)"));
                    }
                    params.push(Param {
                        mode: parse_param_mode(&pl[0])?,
                        name: expect_atom(&pl[1], "param name")?,
                        ty: parse_type(&pl[2])?,
                        span: psp,
                    });
                }
            }
            "eff" => {
                for e in &cl[1..] {
                    effects.insert(parse_effect(e)?);
                }
            }
            "ret" => {
                if cl.len() != 2 {
                    return Err(err(csp, "expected (ret <type>)"));
                }
                ret = parse_type(&cl[1])?;
            }
            "req" | "ens" => contract_count += 1,
            "body" => {}
            other => return Err(err(csp, format!("unknown function clause '{other}'"))),
        }
    }

    let mut callees = BTreeSet::new();
    collect_sexpr_callees(expr, &mut callees)?;
    Ok(Function {
        name,
        params,
        effects,
        ret,
        sexpr: expr.clone(),
        callees,
        contract_count,
        span,
    })
}

/// Decodes a Terrane [`Module`] from top-level S-expressions parsed by `sexpr_parser.wasm`.
pub fn parse_module_from_sexprs(exprs: &[SExpr]) -> Result<Module, ParseError> {
    if exprs.len() != 1 {
        let sp = exprs.first().map_or_else(Span::default, SExpr::span);
        return Err(err(sp, "expected a single top-level (module ...) form"));
    }
    let (items, span) = expect_list(&exprs[0], "(module ...)")?;
    if items.len() < 2 || items[0].as_atom() != Some("module") {
        return Err(err(span, "expected (module <name> ...)"));
    }
    let name = expect_atom(&items[1], "module name")?;
    if !is_valid_namespace(&name) {
        return Err(err(
            items[1].span(),
            format!("invalid module namespace '{name}'"),
        ));
    }
    let mut structs = Vec::new();
    let mut enums = Vec::new();
    let mut consts = Vec::new();
    let mut functions = Vec::new();
    for item in &items[2..] {
        let (il, isp) = expect_list(item, "module item")?;
        let Some(head) = il.first().and_then(SExpr::as_atom) else {
            return Err(err(isp, "empty module item"));
        };
        match head {
            "struct" => structs.push(parse_struct_def(il, isp)?),
            "enum" => enums.push(parse_enum_def(il, isp)?),
            "const" => consts.push(parse_const_def(il, isp)?),
            "fn" => functions.push(parse_function_sexpr(item)?),
            other => return Err(err(isp, format!("unknown module item '{other}'"))),
        }
    }
    Ok(Module {
        name,
        structs,
        enums,
        consts,
        functions,
    })
}

/// Decodes a standalone Terrane [`Function`] from top-level S-expressions.
pub fn parse_function_from_sexprs(exprs: &[SExpr]) -> Result<Function, ParseError> {
    if exprs.len() != 1 {
        let sp = exprs.first().map_or_else(Span::default, SExpr::span);
        return Err(err(sp, "expected a single top-level (fn ...) form"));
    }
    parse_function_sexpr(&exprs[0])
}

/// Formats a standalone [`Function`] canonically (comment- and whitespace-normalized).
#[must_use]
pub fn format_function(func: &Function) -> String {
    format_sexpr(&func.sexpr)
}

/// Formats an [`SExpr`] expression canonically.
#[must_use]
pub fn format_expr(expr: &SExpr) -> String {
    format_sexpr(expr)
}

/// Formats a complete [`Module`] canonically into Terrane S-expression source.
#[must_use]
pub fn format_module(module: &Module) -> String {
    let mut out = format!("(module {}", module.name);
    for c in &module.consts {
        out.push_str("\n  (const ");
        out.push_str(&c.name);
        out.push(' ');
        out.push_str(&c.ty.to_string());
        out.push(' ');
        out.push_str(&c.raw_value);
        out.push(')');
    }
    for s in &module.structs {
        out.push_str("\n  (struct ");
        out.push_str(&s.name);
        for f in &s.fields {
            out.push_str(" (field ");
            out.push_str(&f.name);
            out.push(' ');
            out.push_str(&f.ty.to_string());
            out.push(')');
        }
        out.push(')');
    }
    for e in &module.enums {
        out.push_str("\n  (enum ");
        out.push_str(&e.name);
        for v in &e.variants {
            out.push_str(" (variant ");
            out.push_str(&v.name);
            for ty in &v.fields {
                out.push(' ');
                out.push_str(&ty.to_string());
            }
            out.push(')');
        }
        out.push(')');
    }
    for f in &module.functions {
        out.push_str("\n  ");
        out.push_str(&format_function(f));
    }
    out.push(')');
    out
}
