//! Expression parser for Terrane prefix S-expressions.

use crate::ast::{BinOp, Expr, HostOp, Span, Type, UnOp};
use crate::parser::{ParseError, syntax_err};
use crate::parser_util::{expect_atom_str, expect_callee, expect_ident};
use crate::sexpr::SExpr;

pub(crate) fn parse_type(sexpr: &SExpr) -> Result<Type, ParseError> {
    match expect_atom_str(sexpr, "type")? {
        "i32" => Ok(Type::I32),
        "i64" => Ok(Type::I64),
        "f64" => Ok(Type::F64),
        "bool" => Ok(Type::Bool),
        "unit" => Ok(Type::Unit),
        "buf" => Ok(Type::Buf),
        "bytes" => Ok(Type::Bytes),
        other if other.starts_with(|c: char| c.is_ascii_uppercase()) => {
            let valid = other.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if valid {
                Ok(Type::Named(other.to_owned()))
            } else {
                Err(syntax_err(
                    sexpr.span(),
                    format!("invalid type name '{other}'"),
                ))
            }
        }
        other => Err(syntax_err(
            sexpr.span(),
            format!(
                "unknown type '{other}'; expected i32/i64/f64/bool/unit/buf/bytes or Struct/Enum name"
            ),
        )),
    }
}

pub(crate) fn parse_expr(sexpr: &SExpr) -> Result<Expr, ParseError> {
    match sexpr {
        SExpr::Atom(text, span) => parse_atom_expr(text, *span),
        SExpr::List(items, span) => parse_list_expr(items, *span),
    }
}

fn parse_atom_expr(text: &str, span: Span) -> Result<Expr, ParseError> {
    if text.starts_with('"') {
        return parse_string_literal(text, span).map(Expr::Str);
    }
    if text == "true" {
        return Ok(Expr::Bool(true));
    }
    if text == "false" {
        return Ok(Expr::Bool(false));
    }
    if text == "unit" {
        return Ok(Expr::Unit);
    }
    if let Some(hole) = text.strip_prefix('?') {
        return Ok(Expr::Hole(hole.to_owned()));
    }
    if let Ok(v) = text.parse::<i64>() {
        return Ok(Expr::Int(v));
    }
    if text.contains('.')
        && let Ok(v) = text.parse::<f64>()
    {
        return Ok(Expr::Float(v));
    }
    Ok(Expr::Var(text.to_owned()))
}

fn parse_string_literal(raw: &str, span: Span) -> Result<String, ParseError> {
    if raw.len() < 2 || !raw.ends_with('"') {
        return Err(syntax_err(span, "unterminated string literal"));
    }
    let inner = &raw[1..raw.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(other) => {
                    return Err(syntax_err(
                        span,
                        format!("unknown string escape '\\{other}'"),
                    ));
                }
                None => return Err(syntax_err(span, "unterminated string escape")),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn parse_list_expr(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    let head = expect_atom_str(
        items
            .first()
            .ok_or_else(|| syntax_err(span, "empty expression"))?,
        "expression operator",
    )?;
    match head {
        "i32" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(i32 <lit>) expects 1 arg"));
            }
            let raw = expect_atom_str(&items[1], "i32 literal")?;
            let val = raw
                .parse::<i32>()
                .map_err(|_| syntax_err(items[1].span(), format!("invalid i32 literal '{raw}'")))?;
            Ok(Expr::Int32(val))
        }
        "hole" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(hole ?name) expects 1 arg"));
            }
            let raw = expect_atom_str(&items[1], "hole name")?;
            let name = raw.strip_prefix('?').unwrap_or(raw).to_owned();
            Ok(Expr::Hole(name))
        }
        "not" => parse_unary(UnOp::Not, items, span),
        "neg" => parse_unary(UnOp::Neg, items, span),
        "and" => parse_variadic_binop(BinOp::And, items, span),
        "or" => parse_variadic_binop(BinOp::Or, items, span),
        "select" => {
            if items.len() != 4 {
                return Err(syntax_err(span, "(select <cond> <t> <f>) expects 3 args"));
            }
            Ok(Expr::Select {
                cond: Box::new(parse_expr(&items[1])?),
                then_val: Box::new(parse_expr(&items[2])?),
                else_val: Box::new(parse_expr(&items[3])?),
            })
        }
        "call" => {
            if items.len() < 2 {
                return Err(syntax_err(span, "(call <fn> args...) requires callee name"));
            }
            let callee = expect_callee(&items[1], "callee")?.to_owned();
            let args = items[2..]
                .iter()
                .map(parse_expr)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Call { callee, args })
        }
        "host" => parse_host_expr(items, span),
        "alloc" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(alloc <count>) expects 1 arg"));
            }
            Ok(Expr::Alloc {
                count: Box::new(parse_expr(&items[1])?),
            })
        }
        "alloc_bytes" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(alloc_bytes <count>) expects 1 arg"));
            }
            Ok(Expr::AllocBytes {
                count: Box::new(parse_expr(&items[1])?),
            })
        }
        "load" => {
            if items.len() != 3 {
                return Err(syntax_err(span, "(load <buf> <idx>) expects 2 args"));
            }
            Ok(Expr::Load {
                buf: Box::new(parse_expr(&items[1])?),
                index: Box::new(parse_expr(&items[2])?),
            })
        }
        "load_u8" => {
            if items.len() != 3 {
                return Err(syntax_err(span, "(load_u8 <bytes> <idx>) expects 2 args"));
            }
            Ok(Expr::LoadU8 {
                buf: Box::new(parse_expr(&items[1])?),
                index: Box::new(parse_expr(&items[2])?),
            })
        }
        "len" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(len <buf>) expects 1 arg"));
            }
            Ok(Expr::BufLen {
                buf: Box::new(parse_expr(&items[1])?),
            })
        }
        "new" => parse_new_struct(items, span),
        "get" => parse_get_field(items, span),
        "make" => parse_make_enum(items, span),
        "is" => parse_is_variant(items, span),
        "tag" => parse_enum_tag(items, span),
        op => parse_binary(op, items, span),
    }
}

fn parse_new_struct(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() < 2 {
        return Err(syntax_err(
            span,
            "(new <Struct> args...) requires struct name",
        ));
    }
    let name = expect_ident(&items[1], "struct name")?.to_owned();
    let args = items[2..]
        .iter()
        .map(parse_expr)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Expr::NewStruct { name, args })
}

fn parse_get_field(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() != 3 {
        return Err(syntax_err(span, "(get <target> <field>) expects 2 args"));
    }
    Ok(Expr::GetField {
        target: Box::new(parse_expr(&items[1])?),
        field: expect_ident(&items[2], "field name")?.to_owned(),
    })
}

fn parse_make_enum(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() < 3 {
        return Err(syntax_err(
            span,
            "(make <Enum> <Variant> args...) requires enum and variant names",
        ));
    }
    let enum_name = expect_ident(&items[1], "enum name")?.to_owned();
    let variant = expect_ident(&items[2], "variant name")?.to_owned();
    let args = items[3..]
        .iter()
        .map(parse_expr)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Expr::MakeEnum {
        enum_name,
        variant,
        args,
    })
}

fn parse_is_variant(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() != 3 {
        return Err(syntax_err(span, "(is <target> <Variant>) expects 2 args"));
    }
    Ok(Expr::IsVariant {
        target: Box::new(parse_expr(&items[1])?),
        variant: expect_ident(&items[2], "variant name")?.to_owned(),
    })
}

fn parse_enum_tag(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() != 2 {
        return Err(syntax_err(span, "(tag <target>) expects 1 arg"));
    }
    Ok(Expr::EnumTag {
        target: Box::new(parse_expr(&items[1])?),
    })
}

fn parse_unary(op: UnOp, items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() != 2 {
        return Err(syntax_err(span, format!("({op} <arg>) expects 1 arg")));
    }
    Ok(Expr::Unary {
        op,
        arg: Box::new(parse_expr(&items[1])?),
    })
}

fn parse_variadic_binop(op: BinOp, items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() < 3 {
        return Err(syntax_err(
            span,
            format!("({op} ...) expects at least 2 args"),
        ));
    }
    let mut acc = parse_expr(&items[1])?;
    for arg in &items[2..] {
        acc = Expr::Binary {
            op,
            lhs: Box::new(acc),
            rhs: Box::new(parse_expr(arg)?),
        };
    }
    Ok(acc)
}

fn parse_binary(head: &str, items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    let op = match head {
        "add" => BinOp::Add,
        "sub" => BinOp::Sub,
        "mul" => BinOp::Mul,
        "div" => BinOp::Div,
        "rem" => BinOp::Rem,
        "band" => BinOp::Band,
        "bor" => BinOp::Bor,
        "bxor" => BinOp::Bxor,
        "shl" => BinOp::Shl,
        "shr" => BinOp::Shr,
        "shr_u" => BinOp::ShrU,
        "eq" => BinOp::Eq,
        "ne" => BinOp::Ne,
        "lt" => BinOp::Lt,
        "le" => BinOp::Le,
        "gt" => BinOp::Gt,
        "ge" => BinOp::Ge,
        "implies" => BinOp::Implies,
        other => {
            return Err(syntax_err(
                span,
                format!("unknown expression operator '{other}'"),
            ));
        }
    };
    if items.len() != 3 {
        return Err(syntax_err(
            span,
            format!("({op} <lhs> <rhs>) expects 2 args"),
        ));
    }
    Ok(Expr::Binary {
        op,
        lhs: Box::new(parse_expr(&items[1])?),
        rhs: Box::new(parse_expr(&items[2])?),
    })
}

fn parse_host_expr(items: &[SExpr], span: Span) -> Result<Expr, ParseError> {
    if items.len() < 2 {
        return Err(syntax_err(
            span,
            "(host <cap.op> args...) requires operation name",
        ));
    }
    let op = match expect_atom_str(&items[1], "host op")? {
        "io.write_i64" => HostOp::IoWriteI64,
        "io.write_bytes" => HostOp::IoWriteBytes,
        "clock.now" => HostOp::ClockNow,
        "rng.next_i64" => HostOp::RngNextI64,
        other => {
            return Err(syntax_err(
                items[1].span(),
                format!("unknown host op '{other}'"),
            ));
        }
    };
    let args = items[2..]
        .iter()
        .map(parse_expr)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Expr::Host { op, args })
}
