//! S-expression AST data types shared between Terrane's self-hosted WebAssembly
//! lexer/parser (`compiler/bootstrap/{sexpr_lexer,sexpr_parser}.wasm`) and `terrane-ir`.

use crate::ast::Span;
use thiserror::Error;

/// A parsed S-expression node with source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SExpr {
    /// Atomic token (identifier, number, keyword, or `?hole`).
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
