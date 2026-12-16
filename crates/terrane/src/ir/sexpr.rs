//! S-expression AST data types shared between Terrane's self-hosted WebAssembly
//! lexer/parser (`plates/compiler/.trn/bootstrap/{sexpr_lexer,sexpr_parser}.wasm`),
//! `terrane::ir`, and `terrane::spec`.

use crate::ir::ast::Span;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A parsed S-expression node with source span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SExpr {
    /// Atomic token (identifier, number, string literal, keyword, or `?hole`).
    Atom(String, Span),
    /// Parenthesized list `(head arg1 arg2 ...)`.
    List(Vec<SExpr>, Span),
}

impl SExpr {
    /// Returns the starting source span of this node.
    #[must_use]
    pub const fn span(&self) -> Span {
        match self {
            Self::Atom(_, span) | Self::List(_, span) => *span,
        }
    }

    /// Returns the inner atom string if this node is an [`SExpr::Atom`].
    #[must_use]
    pub fn as_atom(&self) -> Option<&str> {
        match self {
            Self::Atom(s, _) => Some(s.as_str()),
            Self::List(..) => None,
        }
    }

    /// Returns the inner slice if this node is an [`SExpr::List`].
    #[must_use]
    pub fn as_list(&self) -> Option<&[Self]> {
        match self {
            Self::List(items, _) => Some(items.as_slice()),
            Self::Atom(..) => None,
        }
    }
}

/// Formats an [`SExpr`] canonically into single-space-separated Terrane S-expression syntax.
#[must_use]
pub fn format_sexpr(expr: &SExpr) -> String {
    let mut out = String::new();
    write_sexpr(expr, &mut out);
    out
}

fn write_sexpr(expr: &SExpr, out: &mut String) {
    match expr {
        SExpr::Atom(tok, _) => out.push_str(tok),
        SExpr::List(items, _) => {
            out.push('(');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_sexpr(item, out);
            }
            out.push(')');
        }
    }
}

/// Formats a UTF-8 string as an escaped Terrane S-expression `"..."` literal token.
#[must_use]
pub fn format_string_atom(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Validates and unescapes a Terrane `"..."` string literal token into raw UTF-8 bytes.
pub fn unescape_string_atom(tok: &str) -> Result<Vec<u8>, String> {
    let inner = tok
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| "unterminated string literal".to_owned())?;
    let bytes = inner.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let Some(&esc) = bytes.get(i + 1) else {
                return Err("unterminated escape in string literal".to_owned());
            };
            match esc {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'\\' => out.push(b'\\'),
                b'"' => out.push(b'"'),
                b'0' => out.push(0),
                other => return Err(format!("unknown string escape '\\{}'", other as char)),
            }
            i += 2;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// Parses a signed decimal or `0x` hex Terrane integer atom (allowing `_` separators).
#[must_use]
pub fn parse_int_atom(tok: &str) -> Option<i64> {
    let clean: String = tok.chars().filter(|&c| c != '_').collect();
    if let Some(hex) = clean
        .strip_prefix("0x")
        .or_else(|| clean.strip_prefix("0X"))
    {
        return i64::from_str_radix(hex, 16).ok();
    }
    if let Some(hex) = clean
        .strip_prefix("-0x")
        .or_else(|| clean.strip_prefix("-0X"))
    {
        return i64::from_str_radix(hex, 16).ok().and_then(i64::checked_neg);
    }
    clean.parse::<i64>().ok()
}

/// Errors produced while lexing or parsing raw S-expressions.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SExprError {
    /// Unexpected closing parenthesis.
    #[error("unexpected ')' at {line}:{col}")]
    UnexpectedClose {
        /// 1-based line.
        line: usize,
        /// 1-based column.
        col: usize,
    },
    /// Missing closing parenthesis before end of input.
    #[error("unclosed '(' opened at {line}:{col}")]
    UnclosedList {
        /// 1-based opening line.
        line: usize,
        /// 1-based opening column.
        col: usize,
    },
}
