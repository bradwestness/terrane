//! Infix expression parser for `.trn.md` contracts and property oracles, lowering directly
//! into `terrane_ir::Expr`.

use crate::lexer::{TokenKind, tokenize};
use crate::parser::{Parser, SpecParseError};
use terrane_ir::{BinOp, Expr, UnOp};

/// Parses a single standalone infix expression (used by `.trn.md` contract & fuzz directives).
pub(crate) fn parse_inline_expr(input: &str, base_line: usize) -> Result<Expr, SpecParseError> {
    let offset = base_line.saturating_sub(1);
    let tokens = tokenize(input).map_err(|e| SpecParseError {
        line: e.line + offset,
        col: e.col,
        message: e.message,
    })?;
    let mut parser = Parser::from_tokens(tokens);
    let expr = parser.parse_expr().map_err(|e| SpecParseError {
        line: e.line + offset,
        col: e.col,
        message: e.message,
    })?;
    if parser.peek().kind != TokenKind::Eof {
        let tok = parser.peek();
        return Err(SpecParseError {
            line: tok.span.line + offset,
            col: tok.span.col,
            message: format!("unexpected trailing token {:?} in expression", tok.kind),
        });
    }
    Ok(expr)
}

impl Parser {
    pub(crate) fn parse_expr(&mut self) -> Result<Expr, SpecParseError> {
        self.parse_implies()
    }

    fn parse_implies(&mut self) -> Result<Expr, SpecParseError> {
        let mut lhs = self.parse_or()?;
        while self.peek().kind == TokenKind::FatArrow {
            self.bump();
            let rhs = self.parse_or()?;
            lhs = Expr::Binary {
                op: BinOp::Implies,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_or(&mut self) -> Result<Expr, SpecParseError> {
        let mut lhs = self.parse_and()?;
        while self.peek().kind == TokenKind::OrOr {
            self.bump();
            let rhs = self.parse_and()?;
            lhs = Expr::Binary {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, SpecParseError> {
        let mut lhs = self.parse_cmp()?;
        while self.peek().kind == TokenKind::AndAnd {
            self.bump();
            let rhs = self.parse_cmp()?;
            lhs = Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<Expr, SpecParseError> {
        let first = self.parse_add()?;
        let Some(first_op) = self.peek_cmp_op() else {
            return Ok(first);
        };
        self.bump();
        let mut prev_rhs = self.parse_add()?;
        let mut combined = Expr::Binary {
            op: first_op,
            lhs: Box::new(first),
            rhs: Box::new(prev_rhs.clone()),
        };

        // Support chained comparisons like `0 <= n <= 1024` -> `(0 <= n) && (n <= 1024)`.
        while let Some(next_op) = self.peek_cmp_op() {
            self.bump();
            let next_rhs = self.parse_add()?;
            let cmp = Expr::Binary {
                op: next_op,
                lhs: Box::new(prev_rhs),
                rhs: Box::new(next_rhs.clone()),
            };
            combined = Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(combined),
                rhs: Box::new(cmp),
            };
            prev_rhs = next_rhs;
        }
        Ok(combined)
    }

    fn peek_cmp_op(&self) -> Option<BinOp> {
        match self.peek().kind {
            TokenKind::EqEq => Some(BinOp::Eq),
            TokenKind::BangEq => Some(BinOp::Ne),
            TokenKind::Lt => Some(BinOp::Lt),
            TokenKind::LtEq => Some(BinOp::Le),
            TokenKind::Gt => Some(BinOp::Gt),
            TokenKind::GtEq => Some(BinOp::Ge),
            _ => None,
        }
    }

    fn parse_add(&mut self) -> Result<Expr, SpecParseError> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_mul()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, SpecParseError> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Rem,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, SpecParseError> {
        match self.peek().kind {
            TokenKind::Bang => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnOp::Not,
                    arg: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Minus => {
                let minus_span = self.bump().span;
                let inner = self.parse_unary()?;
                if let Expr::Int(v) = inner {
                    let neg = v
                        .checked_neg()
                        .ok_or_else(|| Self::err(minus_span, "integer overflow in negation"))?;
                    Ok(Expr::Int(neg))
                } else {
                    Ok(Expr::Unary {
                        op: UnOp::Neg,
                        arg: Box::new(inner),
                    })
                }
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, SpecParseError> {
        let mut expr = self.parse_primary()?;
        while self.peek().kind == TokenKind::Dot {
            let dot_span = self.bump().span;
            let tok = self.bump();
            let TokenKind::Ident(field) = tok.kind else {
                return Err(Self::err(
                    dot_span,
                    "expected field identifier after '.' in expression",
                ));
            };
            expr = Expr::GetField {
                target: Box::new(expr),
                field,
            };
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, SpecParseError> {
        let tok = self.bump();
        match tok.kind {
            TokenKind::Int(v) => Ok(Expr::Int(v)),
            TokenKind::LParen => {
                let expr = self.parse_expr()?;
                self.expect_kind(&TokenKind::RParen, "')'")?;
                Ok(expr)
            }
            TokenKind::Ident(s) => match s.as_str() {
                "true" => Ok(Expr::Bool(true)),
                "false" => Ok(Expr::Bool(false)),
                "unit" => Ok(Expr::Unit),
                "if" => {
                    let cond = self.parse_expr()?;
                    self.expect_kind(&TokenKind::LBrace, "'{'")?;
                    let then_val = self.parse_expr()?;
                    self.expect_kind(&TokenKind::RBrace, "'}'")?;
                    self.expect_keyword("else")?;
                    self.expect_kind(&TokenKind::LBrace, "'{'")?;
                    let else_val = self.parse_expr()?;
                    self.expect_kind(&TokenKind::RBrace, "'}'")?;
                    Ok(Expr::Select {
                        cond: Box::new(cond),
                        then_val: Box::new(then_val),
                        else_val: Box::new(else_val),
                    })
                }
                _ => {
                    if self.peek().kind == TokenKind::LParen {
                        self.bump();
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
                        if s == "len" && args.len() == 1 {
                            Ok(Expr::BufLen {
                                buf: Box::new(args.remove(0)),
                            })
                        } else if s == "tag" && args.len() == 1 {
                            Ok(Expr::EnumTag {
                                target: Box::new(args.remove(0)),
                            })
                        } else if s == "is" && args.len() == 2 {
                            let target = args.remove(0);
                            if let Expr::Var(variant) = args.remove(0) {
                                Ok(Expr::IsVariant {
                                    target: Box::new(target),
                                    variant,
                                })
                            } else {
                                Err(Self::err(
                                    tok.span,
                                    "is(target, Variant) expects a Variant identifier as 2nd arg",
                                ))
                            }
                        } else {
                            Ok(Expr::Call { callee: s, args })
                        }
                    } else {
                        Ok(Expr::Var(s))
                    }
                }
            },
            other => Err(Self::err(
                tok.span,
                format!("unexpected token {other:?} in expression"),
            )),
        }
    }
}
