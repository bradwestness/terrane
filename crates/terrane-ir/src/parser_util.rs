//! Shared S-expression expectation and struct-definition helpers for the IR parser.

use crate::ast::{
    ConstDef, ConstVal, EnumDef, Expr, FieldDef, MatchArm, MatchPattern, Span, Stmt, StructDef,
    Type, VariantDef,
};
use crate::expr_parser::{
    parse_expr, parse_i32_literal, parse_i64_literal, parse_string_literal, parse_type,
};
use crate::parser::{ParseError, parse_stmt, syntax_err};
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

pub(crate) fn parse_enum_form(items: &[SExpr], span: Span) -> Result<EnumDef, ParseError> {
    if items.len() < 3 {
        return Err(syntax_err(
            span,
            "(enum <Name> (variant <V> <type>...) ...) requires a name and at least 1 variant",
        ));
    }
    let name = expect_ident(&items[1], "enum name")?.to_owned();
    if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
        return Err(syntax_err(
            items[1].span(),
            format!("enum name '{name}' must start with an uppercase ASCII letter"),
        ));
    }
    let mut variants = Vec::with_capacity(items.len() - 2);
    for v_sexpr in &items[2..] {
        let (v_items, v_span) = expect_list(v_sexpr, "enum variant")?;
        if v_items.len() < 2 {
            return Err(syntax_err(
                v_span,
                "(variant <Name> <type>...) requires a variant name",
            ));
        }
        expect_keyword(&v_items[0], "variant")?;
        let vname = expect_ident(&v_items[1], "variant name")?.to_owned();
        if !vname.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(syntax_err(
                v_items[1].span(),
                format!("variant name '{vname}' must start with an uppercase ASCII letter"),
            ));
        }
        let mut fields = Vec::with_capacity(v_items.len() - 2);
        for fty in &v_items[2..] {
            fields.push(parse_type(fty)?);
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

pub(crate) fn parse_const_form(items: &[SExpr], span: Span) -> Result<ConstDef, ParseError> {
    if items.len() != 4 {
        return Err(syntax_err(
            span,
            "(const <NAME> <type> <literal>) expects 3 arguments",
        ));
    }
    let name = expect_ident(&items[1], "const name")?.to_owned();
    let ty = parse_type(&items[2])?;
    let raw = expect_atom_str(&items[3], "const literal")?;
    let val_span = items[3].span();
    let value =
        match ty {
            Type::I64 => ConstVal::I64(parse_i64_literal(raw).ok_or_else(|| {
                syntax_err(val_span, format!("invalid i64 const literal '{raw}'"))
            })?),
            Type::I32 => ConstVal::I32(parse_i32_literal(raw).ok_or_else(|| {
                syntax_err(val_span, format!("invalid i32 const literal '{raw}'"))
            })?),
            Type::F64 => ConstVal::F64(
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| {
                        syntax_err(val_span, format!("invalid f64 const literal '{raw}'"))
                    })?,
            ),
            Type::Bool => match raw {
                "true" => ConstVal::Bool(true),
                "false" => ConstVal::Bool(false),
                _ => {
                    return Err(syntax_err(
                        val_span,
                        format!("invalid bool const literal '{raw}'; expected 'true' or 'false'"),
                    ));
                }
            },
            Type::Bytes => {
                if !raw.starts_with('"') {
                    return Err(syntax_err(
                        val_span,
                        format!("invalid bytes const literal '{raw}'; expected quoted string"),
                    ));
                }
                ConstVal::Bytes(parse_string_literal(raw, val_span)?)
            }
            _ => {
                return Err(syntax_err(
                    items[2].span(),
                    format!(
                        "unsupported const type '{ty}'; expected i64, i32, f64, bool, or bytes"
                    ),
                ));
            }
        };
    Ok(ConstDef {
        name,
        ty,
        value,
        span,
    })
}

pub(crate) fn parse_match_stmt(items: &[SExpr], span: Span) -> Result<Stmt, ParseError> {
    if items.len() < 3 {
        return Err(syntax_err(
            span,
            "(match <scrutinee> (case <pat> <stmt>...) ...) requires a scrutinee and at least 1 case",
        ));
    }
    let scrutinee = parse_expr(&items[1])?;
    let mut arms = Vec::with_capacity(items.len() - 2);
    for arm_sexpr in &items[2..] {
        let (c_items, c_span) = expect_list(arm_sexpr, "match case")?;
        if c_items.len() < 2 {
            return Err(syntax_err(
                c_span,
                "(case <pattern> <stmt>...) requires a pattern",
            ));
        }
        expect_keyword(&c_items[0], "case")?;
        let pattern = parse_match_pattern(&c_items[1])?;
        let mut body = Vec::with_capacity(c_items.len() - 2);
        for s in &c_items[2..] {
            body.push(parse_stmt(s)?);
        }
        arms.push(MatchArm {
            pattern,
            body,
            span: c_span,
        });
    }
    Ok(Stmt::Match {
        scrutinee,
        arms,
        span,
    })
}

fn parse_match_pattern(sexpr: &SExpr) -> Result<MatchPattern, ParseError> {
    match sexpr {
        SExpr::Atom(atom, span) => {
            if atom == "_" {
                Ok(MatchPattern::Wildcard)
            } else if atom.starts_with(|c: char| c.is_ascii_uppercase()) {
                let v = expect_ident(sexpr, "variant pattern")?.to_owned();
                Ok(MatchPattern::Variant {
                    variant: v,
                    bindings: Vec::new(),
                })
            } else {
                Err(syntax_err(
                    *span,
                    format!(
                        "invalid match pattern '{atom}'; expected '_', Variant, or (Variant bindings...)"
                    ),
                ))
            }
        }
        SExpr::List(items, span) => {
            if items.is_empty() {
                return Err(syntax_err(*span, "empty match pattern list"));
            }
            let variant = expect_ident(&items[0], "variant pattern")?.to_owned();
            let mut bindings = Vec::with_capacity(items.len() - 1);
            for b in &items[1..] {
                bindings.push(expect_ident(b, "pattern binding")?.to_owned());
            }
            Ok(MatchPattern::Variant { variant, bindings })
        }
    }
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

pub(crate) fn parse_scope_stmt(items: &[SExpr], span: Span) -> Result<Stmt, ParseError> {
    let mut body = Vec::with_capacity(items.len().saturating_sub(1));
    for item in &items[1..] {
        body.push(parse_stmt(item)?);
    }
    Ok(Stmt::Scope { body, span })
}

pub(crate) fn parse_join_stmt(items: &[SExpr], span: Span) -> Result<Stmt, ParseError> {
    if items.len() != 3 {
        return Err(syntax_err(
            span,
            "(join (let <a_name> <expr_a>) (let <b_name> <expr_b>)) expects 2 let-branches",
        ));
    }
    let (lhs_name, lhs_expr) = parse_join_branch(&items[1])?;
    let (rhs_name, rhs_expr) = parse_join_branch(&items[2])?;
    Ok(Stmt::Join {
        lhs_name,
        lhs_expr,
        rhs_name,
        rhs_expr,
        span,
    })
}

fn parse_join_branch(sexpr: &SExpr) -> Result<(String, Expr), ParseError> {
    let (branch, span) = expect_list(sexpr, "join branch")?;
    if branch.len() != 3 {
        return Err(syntax_err(span, "join branch must be (let <name> <expr>)"));
    }
    expect_keyword(&branch[0], "let")?;
    let name = expect_ident(&branch[1], "join binding name")?.to_owned();
    let expr = parse_expr(&branch[2])?;
    Ok((name, expr))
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
