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
