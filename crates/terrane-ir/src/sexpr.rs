//! Minimal, deterministic S-expression lexer and parser for Terrane's canonical wire syntax.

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

/// Raw token produced by the Stage-0 Rust S-expression lexer (used for self-hosted parity checks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawToken {
    /// Opening parenthesis `'('`.
    LParen(Span),
    /// Closing parenthesis `')'`.
    RParen(Span),
    /// Atom token with exact text and span.
    Atom(String, Span),
}

/// Tokenizes `input` using the Stage-0 Rust lexer.
#[must_use]
pub fn tokenize_stage0(input: &str) -> Vec<RawToken> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    let mut line = 1usize;
    let mut col = 1usize;

    while let Some(&ch) = chars.peek() {
        match ch {
            '\n' => {
                chars.next();
                line += 1;
                col = 1;
            }
            c if c.is_whitespace() => {
                chars.next();
                col += 1;
            }
            ';' => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        line += 1;
                        col = 1;
                        break;
                    }
                    col += 1;
                }
            }
            '(' => {
                tokens.push(RawToken::LParen(Span { line, col }));
                chars.next();
                col += 1;
            }
            ')' => {
                tokens.push(RawToken::RParen(Span { line, col }));
                chars.next();
                col += 1;
            }
            '"' => {
                let start = Span { line, col };
                let mut lit = String::new();
                lit.push('"');
                chars.next();
                col += 1;
                while let Some(c) = chars.next() {
                    lit.push(c);
                    if c == '\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                    if c == '\\' {
                        if let Some(esc) = chars.next() {
                            lit.push(esc);
                            if esc == '\n' {
                                line += 1;
                                col = 1;
                            } else {
                                col += 1;
                            }
                        }
                    } else if c == '"' {
                        break;
                    }
                }
                tokens.push(RawToken::Atom(lit, start));
            }
            _ => {
                let start = Span { line, col };
                let mut atom = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || c == '(' || c == ')' || c == ';' || c == '"' {
                        break;
                    }
                    atom.push(c);
                    chars.next();
                    col += 1;
                }
                tokens.push(RawToken::Atom(atom, start));
            }
        }
    }
    tokens
}

/// Parses all top-level S-expressions in `input`.
pub fn parse_sexprs(input: &str) -> Result<Vec<SExpr>, SExprError> {
    let tokens = tokenize_stage0(input);
    let mut idx = 0usize;
    let mut out = Vec::new();
    while idx < tokens.len() {
        out.push(parse_one(&tokens, &mut idx)?);
    }
    Ok(out)
}

fn parse_one(tokens: &[RawToken], idx: &mut usize) -> Result<SExpr, SExprError> {
    match &tokens[*idx] {
        RawToken::Atom(text, span) => {
            *idx += 1;
            Ok(SExpr::Atom(text.clone(), *span))
        }
        RawToken::RParen(span) => Err(SExprError::UnexpectedClose {
            line: span.line,
            col: span.col,
        }),
        RawToken::LParen(open_span) => {
            let start = *open_span;
            *idx += 1;
            let mut items = Vec::new();
            while *idx < tokens.len() {
                if matches!(tokens[*idx], RawToken::RParen(_)) {
                    *idx += 1;
                    return Ok(SExpr::List(items, start));
                }
                items.push(parse_one(tokens, idx)?);
            }
            Err(SExprError::UnclosedList {
                line: start.line,
                col: start.col,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_sexpr_with_comments() {
        let src = "; header comment\n(fn add (ret 42)) ; inline\n";
        let exprs = parse_sexprs(src).expect("should parse");
        assert_eq!(exprs.len(), 1);
    }

    #[test]
    fn rejects_unclosed_paren() {
        let err = parse_sexprs("(module a (fn f").expect_err("must fail");
        assert!(matches!(err, SExprError::UnclosedList { .. }));
    }

    #[test]
    fn parses_string_literals_escapes_and_rejects_unterminated() {
        let src = r#"(module s
          (fn f
            (params)
            (eff)
            (ret bytes)
            (body (ret "hi\t\"there\"\\\n"))))"#;
        let m = crate::parse_module(src).expect("valid string literal");
        let printed = crate::format_module(&m);
        let reparsed = crate::parse_module(&printed).expect("roundtrip formatted string");
        assert_eq!(crate::format_module(&reparsed), printed);

        let empty = r#"(module s (fn f (params) (eff) (ret bytes) (body (ret ""))))"#;
        assert!(crate::parse_module(empty).is_ok());

        let unterminated = r#"(module s (fn f (params) (eff) (ret bytes) (body (ret "oops))))"#;
        assert!(crate::parse_module(unterminated).is_err());

        let bad_escape = r#"(module s (fn f (params) (eff) (ret bytes) (body (ret "bad\q"))))"#;
        assert!(crate::parse_module(bad_escape).is_err());
    }
}
