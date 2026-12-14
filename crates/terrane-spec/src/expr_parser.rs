//! Infix expression parser for `.trnspec` contracts and property oracles, lowering directly
//! into `terrane_ir::Expr`.

use crate::lexer::TokenKind;
use crate::parser::{Parser, SpecParseError};
use terrane_ir::{BinOp, Expr, UnOp};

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
        let lhs = self.parse_add()?;
        let op = match self.peek().kind {
            TokenKind::EqEq => BinOp::Eq,
            TokenKind::BangEq => BinOp::Ne,
            TokenKind::Lt => BinOp::Lt,
            TokenKind::LtEq => BinOp::Le,
            TokenKind::Gt => BinOp::Gt,
            TokenKind::GtEq => BinOp::Ge,
            _ => return Ok(lhs),
        };
        self.bump();
        let rhs = self.parse_add()?;
        Ok(Expr::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        })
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
                self.bump();
                let inner = self.parse_unary()?;
                if let Expr::Int(v) = inner {
                    Ok(Expr::Int(-v))
                } else {
                    Ok(Expr::Unary {
                        op: UnOp::Neg,
                        arg: Box::new(inner),
                    })
                }
            }
            _ => self.parse_primary(),
        }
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
                        Ok(Expr::Call { callee: s, args })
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
