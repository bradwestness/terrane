//! Recursive-descent parser for human-readable `.trnspec` specifications.

use crate::ast::{
    Budget, CapabilityPolicy, ExportSpec, ParamSpec, PropertyScenario, Scenario, Spec,
};
use crate::lexer::{Token, TokenKind, tokenize};
use std::collections::BTreeSet;
use terrane_ir::{Effect, Span, Type};
use thiserror::Error;

/// Error returned while parsing a `.trnspec` document.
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

/// Parses a compact `.trnspec` DSL source string into a [`Spec`].
pub fn parse_trnspec(input: &str) -> Result<Spec, SpecParseError> {
    let tokens = tokenize(input).map_err(|e| SpecParseError {
        line: e.line,
        col: e.col,
        message: e.message,
    })?;
    let mut parser = Parser::from_tokens(tokens);
    parser.parse_spec()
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

    fn expect_ident(&mut self, label: &str) -> Result<(String, Span), SpecParseError> {
        let tok = self.bump();
        match tok.kind {
            TokenKind::Ident(s) => Ok((s, tok.span)),
            _ => Err(Self::err(tok.span, format!("expected {label}"))),
        }
    }

    fn expect_int(&mut self, label: &str) -> Result<i64, SpecParseError> {
        if self.peek().kind == TokenKind::Minus {
            self.bump();
            let tok = self.bump();
            return match tok.kind {
                TokenKind::Int(v) => v
                    .checked_neg()
                    .ok_or_else(|| Self::err(tok.span, format!("integer overflow for {label}"))),
                _ => Err(Self::err(tok.span, format!("expected integer for {label}"))),
            };
        }
        let tok = self.bump();
        match tok.kind {
            TokenKind::Int(v) => Ok(v),
            _ => Err(Self::err(tok.span, format!("expected integer for {label}"))),
        }
    }

    fn peek_ident(&self, kw: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Ident(s) if s == kw)
    }

    fn parse_spec(&mut self) -> Result<Spec, SpecParseError> {
        self.expect_keyword("spec")?;
        let (mut name, _) = self.expect_ident("spec name")?;
        while self.peek().kind == TokenKind::Slash {
            self.bump();
            let (seg, _) = self.expect_ident("namespace segment")?;
            name.push('/');
            name.push_str(&seg);
        }
        let version = if matches!(self.peek().kind, TokenKind::Ident(_)) {
            self.expect_ident("spec version")?.0
        } else {
            "v1".to_owned()
        };
        self.expect_kind(&TokenKind::LBrace, "'{'")?;

        let mut capabilities = CapabilityPolicy::default();
        let mut has_capabilities = false;
        let mut exports = Vec::new();
        let mut export_names = BTreeSet::new();
        let mut budget = Budget::default();
        let mut has_budget = false;
        let mut scenarios = Vec::new();

        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            let (kw, span) = self.expect_ident("spec item")?;
            match kw.as_str() {
                "capabilities" => {
                    if has_capabilities {
                        return Err(Self::err(span, "duplicate 'capabilities' section"));
                    }
                    has_capabilities = true;
                    capabilities = self.parse_capabilities()?;
                }
                "export" => {
                    let exp = self.parse_export_fn()?;
                    if !export_names.insert(exp.name.clone()) {
                        return Err(Self::err(
                            span,
                            format!("duplicate export function '{}'", exp.name),
                        ));
                    }
                    exports.push(exp);
                }
                "budget" => {
                    if has_budget {
                        return Err(Self::err(span, "duplicate 'budget' section"));
                    }
                    has_budget = true;
                    budget = self.parse_budget()?;
                }
                "scenarios" => scenarios.extend(self.parse_scenarios()?),
                other => {
                    return Err(Self::err(
                        span,
                        format!(
                            "unknown spec section '{other}'; expected capabilities/export/budget/scenarios"
                        ),
                    ));
                }
            }
        }

        self.expect_kind(&TokenKind::RBrace, "'}'")?;
        if self.peek().kind != TokenKind::Eof {
            let span = self.peek().span;
            return Err(Self::err(span, "unexpected trailing tokens after spec"));
        }
        Ok(Spec {
            name,
            version,
            capabilities,
            deps: Vec::new(),
            constants: std::collections::BTreeMap::new(),
            exports,
            budget,
            scenarios,
        })
    }
    fn parse_capabilities(&mut self) -> Result<CapabilityPolicy, SpecParseError> {
        self.expect_kind(&TokenKind::LBrace, "'{'")?;
        let mut policy = CapabilityPolicy::default();
        while self.peek().kind != TokenKind::RBrace {
            let (field, span) = self.expect_ident("capabilities field")?;
            self.expect_kind(&TokenKind::Colon, "':'")?;
            let set = self.parse_effect_list()?;
            match field.as_str() {
                "allow" => {
                    policy.has_allowlist = true;
                    policy.allow.extend(set);
                }
                "deny" => policy.deny.extend(set),
                other => {
                    return Err(Self::err(
                        span,
                        format!("unknown capabilities field '{other}'; expected 'allow' or 'deny'"),
                    ));
                }
            }
            if self.peek().kind == TokenKind::Comma {
                self.bump();
            }
        }
        self.expect_kind(&TokenKind::RBrace, "'}'")?;
        Ok(policy)
    }

    fn parse_effect_list(&mut self) -> Result<BTreeSet<Effect>, SpecParseError> {
        self.expect_kind(&TokenKind::LBracket, "'['")?;
        let mut set = BTreeSet::new();
        while self.peek().kind != TokenKind::RBracket {
            let (name, span) = self.expect_ident("capability name")?;
            let eff = match name.as_str() {
                "io" => Effect::Io,
                "clock" => Effect::Clock,
                "rng" => Effect::Rng,
                "alloc" => Effect::Alloc,
                "async" => Effect::Async,
                other => {
                    let msg =
                        format!("unknown capability '{other}'; expected io/clock/rng/alloc/async");
                    return Err(Self::err(span, msg));
                }
            };
            set.insert(eff);
            if self.peek().kind == TokenKind::Comma {
                self.bump();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RBracket, "']'")?;
        Ok(set)
    }

    fn parse_export_fn(&mut self) -> Result<ExportSpec, SpecParseError> {
        self.expect_keyword("fn")?;
        let (name, _) = self.expect_ident("function name")?;
        self.expect_kind(&TokenKind::LParen, "'('")?;
        let mut params = Vec::new();
        let mut seen_params = BTreeSet::new();
        while self.peek().kind != TokenKind::RParen {
            let (pname, pspan) = self.expect_ident("parameter name")?;
            if pname == "result" {
                return Err(Self::err(
                    pspan,
                    "parameter name 'result' is reserved for postconditions",
                ));
            }
            if !seen_params.insert(pname.clone()) {
                return Err(Self::err(
                    pspan,
                    format!("duplicate parameter name '{pname}' in export '{name}'"),
                ));
            }
            self.expect_kind(&TokenKind::Colon, "':'")?;
            let ty = self.parse_type()?;
            params.push(ParamSpec { name: pname, ty });
            if self.peek().kind == TokenKind::Comma {
                self.bump();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, "')'")?;
        let ret = if self.peek().kind == TokenKind::Arrow {
            self.bump();
            self.parse_type()?
        } else {
            Type::Unit
        };

        let mut requires = Vec::new();
        let mut ensures = Vec::new();
        loop {
            if self.peek_ident("requires") {
                self.bump();
                requires.push(self.parse_expr()?);
            } else if self.peek_ident("ensures") {
                self.bump();
                ensures.push(self.parse_expr()?);
            } else {
                break;
            }
        }

        Ok(ExportSpec {
            name,
            params,
            ret,
            requires,
            ensures,
        })
    }

    fn parse_type(&mut self) -> Result<Type, SpecParseError> {
        let (name, span) = self.expect_ident("type name")?;
        match name.as_str() {
            "i32" => Ok(Type::I32),
            "i64" => Ok(Type::I64),
            "f64" => Ok(Type::F64),
            "bool" => Ok(Type::Bool),
            "unit" => Ok(Type::Unit),
            "buf" => Ok(Type::Buf),
            "bytes" => Ok(Type::Bytes),
            other => Err(Self::err(
                span,
                format!("unknown type '{other}'; expected i32/i64/f64/bool/unit/buf/bytes"),
            )),
        }
    }

    fn parse_budget(&mut self) -> Result<Budget, SpecParseError> {
        self.expect_kind(&TokenKind::LBrace, "'{'")?;
        let mut budget = Budget::default();
        while self.peek().kind != TokenKind::RBrace {
            let (field, span) = self.expect_ident("budget field")?;
            self.expect_kind(&TokenKind::Colon, "':'")?;
            let raw = self.expect_int("budget value")?;
            if raw < 0 {
                return Err(Self::err(
                    span,
                    format!("budget '{field}' must be non-negative"),
                ));
            }
            match field.as_str() {
                "max_wasm_bytes" => {
                    if budget.max_wasm_bytes.is_some() {
                        return Err(Self::err(span, "duplicate budget field 'max_wasm_bytes'"));
                    }
                    let val = usize::try_from(raw).map_err(|_| {
                        Self::err(
                            span,
                            format!("budget 'max_wasm_bytes' value {raw} out of range"),
                        )
                    })?;
                    budget.max_wasm_bytes = Some(val);
                }
                "max_arena_bytes" => {
                    if budget.max_arena_bytes.is_some() {
                        return Err(Self::err(span, "duplicate budget field 'max_arena_bytes'"));
                    }
                    let val = u32::try_from(raw).map_err(|_| {
                        Self::err(
                            span,
                            format!("budget 'max_arena_bytes' value {raw} out of range for u32"),
                        )
                    })?;
                    budget.max_arena_bytes = Some(val);
                }
                "max_fuel" => {
                    if budget.max_fuel.is_some() {
                        return Err(Self::err(span, "duplicate budget field 'max_fuel'"));
                    }
                    let val = u64::try_from(raw).map_err(|_| {
                        Self::err(
                            span,
                            format!("budget 'max_fuel' value {raw} out of range for u64"),
                        )
                    })?;
                    budget.max_fuel = Some(val);
                }
                other => {
                    return Err(Self::err(
                        span,
                        format!(
                            "unknown budget field '{other}'; expected max_wasm_bytes/max_arena_bytes/max_fuel"
                        ),
                    ));
                }
            }
            if self.peek().kind == TokenKind::Comma {
                self.bump();
            }
        }
        self.expect_kind(&TokenKind::RBrace, "'}'")?;
        Ok(budget)
    }

    fn parse_scenarios(&mut self) -> Result<Vec<Scenario>, SpecParseError> {
        self.expect_kind(&TokenKind::LBrace, "'{'")?;
        let mut out = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            let (kw, span) = self.expect_ident("scenario kind")?;
            match kw.as_str() {
                "assert" => out.push(self.parse_assert_scenario()?),
                "property" => out.push(self.parse_property_scenario()?),
                other => {
                    return Err(Self::err(
                        span,
                        format!("unknown scenario '{other}'; expected 'assert' or 'property'"),
                    ));
                }
            }
        }
        self.expect_kind(&TokenKind::RBrace, "'}'")?;
        Ok(out)
    }

    fn parse_assert_scenario(&mut self) -> Result<Scenario, SpecParseError> {
        let (callee, _) = self.expect_ident("function name")?;
        self.expect_kind(&TokenKind::LParen, "'('")?;
        let mut args = Vec::new();
        while self.peek().kind != TokenKind::RParen {
            args.push(self.expect_int("scenario arg")?);
            if self.peek().kind == TokenKind::Comma {
                self.bump();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, "')'")?;
        self.expect_kind(&TokenKind::EqEq, "'=='")?;
        let expected = self.expect_int("expected return value")?;
        Ok(Scenario::AssertEq {
            callee,
            args,
            expected,
        })
    }

    fn parse_property_scenario(&mut self) -> Result<Scenario, SpecParseError> {
        let mut seeds = 50u32;
        if self.peek().kind == TokenKind::LParen {
            self.bump();
            self.expect_keyword("seeds")?;
            self.expect_kind(&TokenKind::Colon, "':'")?;
            let raw = self.expect_int("seed count")?;
            seeds = u32::try_from(raw)
                .map_err(|_| Self::err(self.peek().span, "seeds must be a non-negative u32"))?;
            self.expect_kind(&TokenKind::RParen, "')'")?;
        }
        self.expect_keyword("forall")?;
        let (var, _) = self.expect_ident("quantified variable")?;
        self.expect_keyword("in")?;
        let lo = self.expect_int("range start")?;
        let inclusive = match self.bump() {
            Token {
                kind: TokenKind::DotDotEq,
                ..
            } => true,
            Token {
                kind: TokenKind::DotDot,
                ..
            } => false,
            tok => return Err(Self::err(tok.span, "expected '..=' or '..' in range")),
        };
        let raw_hi = self.expect_int("range end")?;
        let hi = if inclusive { raw_hi } else { raw_hi - 1 };
        if lo > hi {
            return Err(Self::err(
                self.peek().span,
                format!("empty range {lo}..={hi}"),
            ));
        }

        self.expect_kind(&TokenKind::LBrace, "'{'")?;
        let (callee, _) = self.expect_ident("property callee")?;
        self.expect_kind(&TokenKind::LParen, "'('")?;
        let mut args = Vec::new();
        while self.peek().kind != TokenKind::RParen {
            args.push(self.parse_expr()?);
            if self.peek().kind == TokenKind::Comma {
                self.bump();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, "')'")?;
        self.expect_kind(&TokenKind::EqEq, "'=='")?;
        let expected = self.parse_expr()?;
        self.expect_kind(&TokenKind::RBrace, "'}'")?;

        Ok(Scenario::Property(PropertyScenario {
            seeds,
            var,
            lo,
            hi,
            callee,
            args,
            expected,
        }))
    }
}
