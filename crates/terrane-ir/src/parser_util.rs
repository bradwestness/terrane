//! Shared S-expression expectation and struct-definition helpers for the IR parser.

use crate::ast::{FieldDef, Span, StructDef, Type};
use crate::expr_parser::parse_type;
use crate::parser::{ParseError, syntax_err};
use crate::sexpr::SExpr;

pub(crate) fn parse_struct_form(items: &[SExpr], span: Span) -> Result<StructDef, ParseError> {
    if items.len() < 3 {
        return Err(syntax_err(
            span,
            "(struct <Name> (field <name> <type>) ...) requires a name and at least 1 field",
        ));
    }
    let name = expect_ident(&items[1], "struct name")?.to_owned();
    if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
        return Err(syntax_err(
            items[1].span(),
            format!("struct name '{name}' must start with an uppercase ASCII letter"),
        ));
    }
    let mut fields = Vec::with_capacity(items.len() - 2);
    for f_sexpr in &items[2..] {
        let (f_items, f_span) = expect_list(f_sexpr, "struct field")?;
        if f_items.len() != 3 {
            return Err(syntax_err(f_span, "(field <name> <type>) expects 2 args"));
        }
        expect_keyword(&f_items[0], "field")?;
        let fname = expect_ident(&f_items[1], "field name")?.to_owned();
        let fty: Type = parse_type(&f_items[2])?;
        fields.push(FieldDef {
            name: fname,
            ty: fty,
        });
    }
    Ok(StructDef { name, fields, span })
}

pub(crate) fn expect_list<'a>(
    sexpr: &'a SExpr,
    ctx: &str,
) -> Result<(&'a [SExpr], Span), ParseError> {
    match sexpr {
        SExpr::List(items, span) => Ok((items.as_slice(), *span)),
        SExpr::Atom(a, span) => Err(syntax_err(
            *span,
            format!("expected list for {ctx}, got '{a}'"),
        )),
    }
}

pub(crate) fn expect_atom_str<'a>(sexpr: &'a SExpr, ctx: &str) -> Result<&'a str, ParseError> {
    match sexpr {
        SExpr::Atom(s, _) => Ok(s.as_str()),
        SExpr::List(_, span) => Err(syntax_err(
            *span,
            format!("expected atom for {ctx}, got list"),
        )),
    }
}

pub(crate) fn expect_keyword(sexpr: &SExpr, kw: &str) -> Result<(), ParseError> {
    let actual = expect_atom_str(sexpr, kw)?;
    if actual == kw {
        Ok(())
    } else {
        Err(syntax_err(
            sexpr.span(),
            format!("expected '{kw}', got '{actual}'"),
        ))
    }
}

pub(crate) fn expect_ident<'a>(sexpr: &'a SExpr, ctx: &str) -> Result<&'a str, ParseError> {
    let s = expect_atom_str(sexpr, ctx)?;
    if !is_valid_segment(s) {
        return Err(syntax_err(
            sexpr.span(),
            format!("invalid identifier '{s}' for {ctx}"),
        ));
    }
    Ok(s)
}

pub(crate) fn expect_namespace<'a>(sexpr: &'a SExpr, ctx: &str) -> Result<&'a str, ParseError> {
    let s = expect_atom_str(sexpr, ctx)?;
    if s.is_empty() || !s.split('/').all(is_valid_segment) {
        return Err(syntax_err(
            sexpr.span(),
            format!("invalid namespace '{s}' for {ctx}"),
        ));
    }
    Ok(s)
}

pub(crate) fn expect_callee<'a>(sexpr: &'a SExpr, ctx: &str) -> Result<&'a str, ParseError> {
    let s = expect_atom_str(sexpr, ctx)?;
    let valid = if let Some((ns, fn_name)) = s.split_once("::") {
        !ns.is_empty() && ns.split('/').all(is_valid_segment) && is_valid_segment(fn_name)
    } else {
        is_valid_segment(s)
    };
    if !valid {
        return Err(syntax_err(
            sexpr.span(),
            format!("invalid callee '{s}' for {ctx}"),
        ));
    }
    Ok(s)
}

fn is_valid_segment(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
