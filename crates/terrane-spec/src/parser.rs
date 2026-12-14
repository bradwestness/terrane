//! Token cursor and error type shared by the `.trn.md` inline expression parser.

use crate::lexer::{Token, TokenKind};
use terrane_ir::Span;
use thiserror::Error;

/// Error returned while parsing a `.trn.md` specification document.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("spec parse error at {line}:{col}: {message}")]
pub struct SpecParseError {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub col: usize,
    /// Explanation of the syntax failure.
    pub message: String,
}

pub(crate) struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub(crate) fn from_tokens(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub(crate) fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    pub(crate) fn bump(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    pub(crate) fn err(span: Span, msg: impl Into<String>) -> SpecParseError {
        SpecParseError {
            line: span.line,
            col: span.col,
            message: msg.into(),
        }
    }

    pub(crate) fn expect_kind(
        &mut self,
        expected: &TokenKind,
        label: &str,
    ) -> Result<Span, SpecParseError> {
        let tok = self.bump();
        if &tok.kind == expected {
            Ok(tok.span)
        } else {
            Err(Self::err(
                tok.span,
                format!("expected {label}, got {:?}", tok.kind),
            ))
        }
    }

    pub(crate) fn expect_keyword(&mut self, kw: &str) -> Result<Span, SpecParseError> {
        let tok = self.bump();
        match tok.kind {
            TokenKind::Ident(ref s) if s == kw => Ok(tok.span),
            _ => Err(Self::err(tok.span, format!("expected keyword '{kw}'"))),
        }
    }
}
