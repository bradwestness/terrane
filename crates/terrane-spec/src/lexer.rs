//! Tokenizer for inline contract and property expressions in `.trn.md` files.

use terrane_ir::Span;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Ident(String),
    Int(i64),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
    Colon,
    Comma,
    Arrow,
    FatArrow,
    DotDotEq,
    DotDot,
    Dot,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AndAnd,
    OrOr,
    Bang,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) span: Span,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("lex error at {line}:{col}: {message}")]
pub(crate) struct LexError {
    pub(crate) line: usize,
    pub(crate) col: usize,
    pub(crate) message: String,
}

pub(crate) fn tokenize(input: &str) -> Result<Vec<Token>, LexError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '\n' {
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            col += 1;
            continue;
        }
        if ch == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                col += 1;
            }
            continue;
        }

        let span = Span { line, col };
        if let Some((kind, advance)) = match_punct(&chars, i) {
            tokens.push(Token { kind, span });
            i += advance;
            col += advance;
            continue;
        }

        if ch.is_ascii_digit() {
            let mut raw = String::new();
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                if chars[i] != '_' {
                    raw.push(chars[i]);
                }
                i += 1;
                col += 1;
            }
            let val = raw.parse::<i64>().map_err(|_| LexError {
                line: span.line,
                col: span.col,
                message: format!("invalid integer literal '{raw}'"),
            })?;
            tokens.push(Token {
                kind: TokenKind::Int(val),
                span,
            });
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            let mut ident = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                ident.push(chars[i]);
                i += 1;
                col += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Ident(ident),
                span,
            });
            continue;
        }

        return Err(LexError {
            line,
            col,
            message: format!("unexpected character '{ch}'"),
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span { line, col },
    });
    Ok(tokens)
}

fn match_punct(chars: &[char], i: usize) -> Option<(TokenKind, usize)> {
    let c0 = chars[i];
    let c1 = chars.get(i + 1).copied();
    let c2 = chars.get(i + 2).copied();

    match (c0, c1, c2) {
        ('.', Some('.'), Some('=')) => Some((TokenKind::DotDotEq, 3)),
        ('.', Some('.'), _) => Some((TokenKind::DotDot, 2)),
        ('.', _, _) => Some((TokenKind::Dot, 1)),
        ('-', Some('>'), _) => Some((TokenKind::Arrow, 2)),
        ('=', Some('>'), _) => Some((TokenKind::FatArrow, 2)),
        ('=', Some('='), _) => Some((TokenKind::EqEq, 2)),
        ('!', Some('='), _) => Some((TokenKind::BangEq, 2)),
        ('<', Some('='), _) => Some((TokenKind::LtEq, 2)),
        ('>', Some('='), _) => Some((TokenKind::GtEq, 2)),
        ('&', Some('&'), _) => Some((TokenKind::AndAnd, 2)),
        ('|', Some('|'), _) => Some((TokenKind::OrOr, 2)),
        ('{', _, _) => Some((TokenKind::LBrace, 1)),
        ('}', _, _) => Some((TokenKind::RBrace, 1)),
        ('[', _, _) => Some((TokenKind::LBracket, 1)),
        (']', _, _) => Some((TokenKind::RBracket, 1)),
        ('(', _, _) => Some((TokenKind::LParen, 1)),
        (')', _, _) => Some((TokenKind::RParen, 1)),
        (':', _, _) => Some((TokenKind::Colon, 1)),
        (',', _, _) => Some((TokenKind::Comma, 1)),
        ('<', _, _) => Some((TokenKind::Lt, 1)),
        ('>', _, _) => Some((TokenKind::Gt, 1)),
        ('!', _, _) => Some((TokenKind::Bang, 1)),
        ('+', _, _) => Some((TokenKind::Plus, 1)),
        ('-', _, _) => Some((TokenKind::Minus, 1)),
        ('*', _, _) => Some((TokenKind::Star, 1)),
        ('/', _, _) => Some((TokenKind::Slash, 1)),
        ('%', _, _) => Some((TokenKind::Percent, 1)),
        _ => None,
    }
}
