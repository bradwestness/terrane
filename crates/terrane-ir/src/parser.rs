//! S-expression to Terrane IR parser (modules, functions, clauses, and statements).

use crate::ast::{Effect, Function, Module, Param, ParamMode, Span, Stmt, Type};
use crate::expr_parser::parse_expr;
use crate::sexpr::{SExpr, SExprError, parse_sexprs};
use std::collections::BTreeSet;
use thiserror::Error;

/// Error raised when parsing Terrane source text into IR.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Underlying S-expression lex/syntax failure.
    #[error("{0}")]
    SExpr(#[from] SExprError),
    /// Structural IR error at a specific span.
    #[error("parse error at {line}:{col}: {message}")]
    Syntax {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        col: usize,
        /// Human- and agent-readable explanation.
        message: String,
    },
}

pub(crate) fn syntax_err(span: Span, msg: impl Into<String>) -> ParseError {
    ParseError::Syntax {
        line: span.line,
        col: span.col,
        message: msg.into(),
    }
}

/// Parses a complete `(module <name> (fn ...) ...)` source string.
pub fn parse_module(input: &str) -> Result<Module, ParseError> {
    let forms = parse_sexprs(input)?;
    if forms.len() != 1 {
        let span = forms.first().map_or_else(Span::default, SExpr::span);
        return Err(syntax_err(
            span,
            format!(
                "expected exactly 1 top-level (module ...) form, found {}",
                forms.len()
            ),
        ));
    }
    parse_module_form(&forms[0])
}

/// Parses a single standalone `(fn ...)` form (used for atomic graph-node patches).
pub fn parse_function(input: &str) -> Result<Function, ParseError> {
    let forms = parse_sexprs(input)?;
    if forms.len() != 1 {
        let span = forms.first().map_or_else(Span::default, SExpr::span);
        return Err(syntax_err(
            span,
            format!(
                "expected exactly 1 top-level (fn ...) form, found {}",
                forms.len()
            ),
        ));
    }
    parse_fn_form(&forms[0])
}

fn parse_module_form(sexpr: &SExpr) -> Result<Module, ParseError> {
    let (items, span) = expect_list(sexpr, "module")?;
    if items.len() < 2 {
        return Err(syntax_err(span, "module requires a name"));
    }
    expect_keyword(&items[0], "module")?;
    let name = expect_namespace(&items[1], "module name")?.to_owned();
    let mut functions = Vec::new();
    for item in &items[2..] {
        functions.push(parse_fn_form(item)?);
    }
    Ok(Module { name, functions })
}

fn parse_fn_form(sexpr: &SExpr) -> Result<Function, ParseError> {
    let (items, span) = expect_list(sexpr, "fn")?;
    if items.len() < 3 {
        return Err(syntax_err(span, "fn requires a name and clauses"));
    }
    expect_keyword(&items[0], "fn")?;
    let name = expect_ident(&items[1], "function name")?.to_owned();

    let mut params = Vec::new();
    let mut effects = BTreeSet::new();
    let mut requires = Vec::new();
    let mut ensures = Vec::new();
    let mut ret = None;
    let mut body = None;

    for clause in &items[2..] {
        let (c_items, c_span) = expect_list(clause, "fn clause")?;
        let head = expect_atom_str(
            c_items
                .first()
                .ok_or_else(|| syntax_err(c_span, "empty fn clause"))?,
            "fn clause keyword",
        )?;
        match head {
            "params" => params = parse_params(&c_items[1..])?,
            "eff" => effects = parse_effects(&c_items[1..])?,
            "req" => {
                if c_items.len() != 2 {
                    return Err(syntax_err(c_span, "(req <expr>) expects 1 argument"));
                }
                requires.push(parse_expr(&c_items[1])?);
            }
            "ens" => {
                if c_items.len() != 2 {
                    return Err(syntax_err(c_span, "(ens <expr>) expects 1 argument"));
                }
                ensures.push(parse_expr(&c_items[1])?);
            }
            "ret" => {
                if c_items.len() != 2 {
                    return Err(syntax_err(c_span, "(ret <type>) expects 1 argument"));
                }
                ret = Some(parse_type(&c_items[1])?);
            }
            "body" => {
                let mut stmts = Vec::new();
                for s in &c_items[1..] {
                    stmts.push(parse_stmt(s)?);
                }
                body = Some(stmts);
            }
            other => {
                return Err(syntax_err(
                    c_span,
                    format!("unknown fn clause '{other}'; expected params/eff/req/ens/ret/body"),
                ));
            }
        }
    }

    Ok(Function {
        name,
        params,
        effects,
        requires,
        ensures,
        ret: ret.ok_or_else(|| syntax_err(span, "fn missing (ret <type>) clause"))?,
        body: body.ok_or_else(|| syntax_err(span, "fn missing (body ...) clause"))?,
        span,
    })
}

fn parse_params(items: &[SExpr]) -> Result<Vec<Param>, ParseError> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let (p, span) = expect_list(item, "param")?;
        if p.len() != 3 {
            return Err(syntax_err(span, "param must be (<mode> <name> <type>)"));
        }
        let mode = match expect_atom_str(&p[0], "param mode")? {
            "val" => ParamMode::Val,
            "mv" => ParamMode::Mv,
            "mut" => ParamMode::Mut,
            "ref" => ParamMode::Ref,
            other => {
                return Err(syntax_err(
                    p[0].span(),
                    format!("unknown param mode '{other}'; expected val/mv/mut/ref"),
                ));
            }
        };
        let name = expect_ident(&p[1], "param name")?.to_owned();
        let ty = parse_type(&p[2])?;
        out.push(Param { mode, name, ty });
    }
    Ok(out)
}

fn parse_effects(items: &[SExpr]) -> Result<BTreeSet<Effect>, ParseError> {
    let mut set = BTreeSet::new();
    for item in items {
        let eff = match expect_atom_str(item, "effect")? {
            "io" => Effect::Io,
            "clock" => Effect::Clock,
            "rng" => Effect::Rng,
            "alloc" => Effect::Alloc,
            other => {
                return Err(syntax_err(
                    item.span(),
                    format!("unknown effect '{other}'; expected io/clock/rng/alloc"),
                ));
            }
        };
        set.insert(eff);
    }
    Ok(set)
}

fn parse_type(sexpr: &SExpr) -> Result<Type, ParseError> {
    match expect_atom_str(sexpr, "type")? {
        "i32" => Ok(Type::I32),
        "i64" => Ok(Type::I64),
        "f64" => Ok(Type::F64),
        "bool" => Ok(Type::Bool),
        "unit" => Ok(Type::Unit),
        "buf" => Ok(Type::Buf),
        "bytes" => Ok(Type::Bytes),
        other => Err(syntax_err(
            sexpr.span(),
            format!("unknown type '{other}'; expected i32/i64/f64/bool/unit/buf/bytes"),
        )),
    }
}

fn parse_stmt(sexpr: &SExpr) -> Result<Stmt, ParseError> {
    let (items, span) = expect_list(sexpr, "statement")?;
    let head = expect_atom_str(
        items
            .first()
            .ok_or_else(|| syntax_err(span, "empty statement"))?,
        "statement head",
    )?;
    match head {
        "let" | "let_mut" => {
            if items.len() != 3 {
                return Err(syntax_err(
                    span,
                    format!("({head} <name> <expr>) expects 2 args"),
                ));
            }
            let name = expect_ident(&items[1], "binding name")?.to_owned();
            let value = parse_expr(&items[2])?;
            Ok(if head == "let" {
                Stmt::Let { name, value, span }
            } else {
                Stmt::LetMut { name, value, span }
            })
        }
        "set" => {
            if items.len() != 3 {
                return Err(syntax_err(span, "(set <name> <expr>) expects 2 args"));
            }
            Ok(Stmt::Set {
                name: expect_ident(&items[1], "set target")?.to_owned(),
                value: parse_expr(&items[2])?,
                span,
            })
        }
        "store" => parse_store_stmt(items, span, false),
        "store_u8" => parse_store_stmt(items, span, true),
        "break" => {
            if items.len() != 1 {
                return Err(syntax_err(span, "(break) takes no arguments"));
            }
            Ok(Stmt::Break { span })
        }
        "continue" => {
            if items.len() != 1 {
                return Err(syntax_err(span, "(continue) takes no arguments"));
            }
            Ok(Stmt::Continue { span })
        }
        "if" => parse_if_stmt(items, span),
        "while" => parse_while_stmt(items, span),
        "assert" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(assert <pred>) expects 1 arg"));
            }
            Ok(Stmt::Assert {
                pred: parse_expr(&items[1])?,
                span,
            })
        }
        "ret" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(ret <expr>) expects 1 arg"));
            }
            Ok(Stmt::Ret {
                value: parse_expr(&items[1])?,
                span,
            })
        }
        "do" => {
            if items.len() != 2 {
                return Err(syntax_err(span, "(do <expr>) expects 1 arg"));
            }
            Ok(Stmt::Expr {
                expr: parse_expr(&items[1])?,
                span,
            })
        }
        _ => Ok(Stmt::Expr {
            expr: parse_expr(sexpr)?,
            span,
        }),
    }
}

fn parse_store_stmt(items: &[SExpr], span: Span, is_u8: bool) -> Result<Stmt, ParseError> {
    if items.len() != 4 {
        let kw = if is_u8 { "store_u8" } else { "store" };
        return Err(syntax_err(
            span,
            format!("({kw} <buf> <idx> <val>) expects 3 args"),
        ));
    }
    let buf = parse_expr(&items[1])?;
    let index = parse_expr(&items[2])?;
    let value = parse_expr(&items[3])?;
    Ok(if is_u8 {
        Stmt::StoreU8 {
            buf,
            index,
            value,
            span,
        }
    } else {
        Stmt::Store {
            buf,
            index,
            value,
            span,
        }
    })
}

fn parse_if_stmt(items: &[SExpr], span: Span) -> Result<Stmt, ParseError> {
    if items.len() < 3 || items.len() > 4 {
        return Err(syntax_err(
            span,
            "(if <cond> (then ...) [(else ...)]) expects 2 or 3 args",
        ));
    }
    let cond = parse_expr(&items[1])?;
    let then_branch = parse_block(&items[2], "then")?;
    let else_branch = if items.len() == 4 {
        parse_block(&items[3], "else")?
    } else {
        Vec::new()
    };
    Ok(Stmt::If {
        cond,
        then_branch,
        else_branch,
        span,
    })
}

fn parse_while_stmt(items: &[SExpr], span: Span) -> Result<Stmt, ParseError> {
    if items.len() < 3 {
        return Err(syntax_err(
            span,
            "(while [(inv <pred>)...] <cond> <stmt>...) requires condition and body",
        ));
    }
    let mut idx = 1usize;
    let mut invariants = Vec::new();
    while idx < items.len() {
        if let SExpr::List(sub, sub_span) = &items[idx]
            && matches!(sub.first(), Some(SExpr::Atom(k, _)) if k == "inv")
        {
            if sub.len() != 2 {
                return Err(syntax_err(*sub_span, "(inv <pred>) expects 1 arg"));
            }
            invariants.push(parse_expr(&sub[1])?);
            idx += 1;
            continue;
        }
        break;
    }
    if idx >= items.len() {
        return Err(syntax_err(span, "while missing condition"));
    }
    let cond = parse_expr(&items[idx])?;
    let mut body = Vec::new();
    for stmt in &items[idx + 1..] {
        body.push(parse_stmt(stmt)?);
    }
    Ok(Stmt::While {
        invariants,
        cond,
        body,
        span,
    })
}

fn parse_block(sexpr: &SExpr, keyword: &str) -> Result<Vec<Stmt>, ParseError> {
    let (items, span) = expect_list(sexpr, keyword)?;
    if items.is_empty() {
        return Err(syntax_err(span, format!("expected ({keyword} ...)")));
    }
    expect_keyword(&items[0], keyword)?;
    let mut stmts = Vec::with_capacity(items.len() - 1);
    for item in &items[1..] {
        stmts.push(parse_stmt(item)?);
    }
    Ok(stmts)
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
