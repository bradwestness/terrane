//! Lightweight module & function metadata AST for Terrane IR.
//!
//! Full type/ownership checking, SMT VC generation, WebAssembly emission, and IR rewriting
//! execute inside Terrane's self-hosted `.wasm` passes (`compiler/bootstrap/*.wasm`).
//! Stage-0 Rust retains only signature metadata (`Module`, `Function`, `StructDef`, `EnumDef`,
//! `ConstDef`) plus each function's canonical [`SExpr`] tree for BLAKE3 hashing and Wasmtime
//! typed host marshalling.

use crate::ir::sexpr::SExpr;
pub use crate::ir::types::{
    ConstDef, Effect, EnumDef, FieldDef, ParamMode, StructDef, Type, VariantDef,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Source location (1-based line and column) for structured diagnostics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub col: usize,
}

impl Span {
    /// Creates a new source span.
    #[must_use]
    pub const fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

/// Top-level Terrane module metadata container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Module {
    /// Module name (hierarchical slash-delimited namespace).
    pub name: String,
    /// Declared fixed-layout structs (`(struct ...)`).
    pub structs: Vec<StructDef>,
    /// Declared tagged sum types / enums (`(enum ...)`).
    pub enums: Vec<EnumDef>,
    /// Declared compile-time module constants (`(const ...)`).
    pub consts: Vec<ConstDef>,
    /// Declared functions in module order.
    pub functions: Vec<Function>,
}

/// Typed parameter with explicit ownership mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param {
    /// Parameter ownership/borrowing mode.
    pub mode: ParamMode,
    /// Parameter identifier.
    pub name: String,
    /// Parameter type.
    pub ty: Type,
    /// Source span of the parameter declaration.
    pub span: Span,
}

/// Function signature metadata paired with its canonical `(fn ...)` [`SExpr`] tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Function {
    /// Function identifier (may be namespace-qualified `ns::fn` after plate linking).
    pub name: String,
    /// Typed parameters in declaration order.
    pub params: Vec<Param>,
    /// Declared capability effects (`(eff ...)`).
    pub effects: BTreeSet<Effect>,
    /// Return type (`(ret ...)`).
    pub ret: Type,
    /// Canonical `(fn ...)` S-expression parsed by `sexpr_lexer.wasm` + `sexpr_parser.wasm`.
    pub sexpr: SExpr,
    /// Direct `(call <callee> ...)` targets referenced in this function.
    pub callees: BTreeSet<String>,
    /// Total number of `(req ...)` + `(ens ...)` contract clauses.
    pub contract_count: usize,
    /// Source span of the function declaration.
    pub span: Span,
}

impl Function {
    /// Renames this function in both metadata and its canonical `(fn <name> ...)` S-expression.
    pub fn set_name(&mut self, new_name: String) {
        self.name.clone_from(&new_name);
        if let SExpr::List(items, _) = &mut self.sexpr
            && items.len() >= 2
            && let SExpr::Atom(tok, _) = &mut items[1]
        {
            *tok = new_name;
        }
    }

    /// Replaces `(req ...)` / `(ens ...)` clauses in this function's canonical S-expression.
    pub fn replace_contracts(&mut self, reqs: Option<&[SExpr]>, ens: Option<&[SExpr]>) {
        let SExpr::List(items, span) = &mut self.sexpr else {
            return;
        };
        let sp = *span;
        if let Some(new_reqs) = reqs {
            items.retain(|cl| cl.as_list().and_then(|l| l.first()?.as_atom()) != Some("req"));
            let insert_at = items
                .iter()
                .position(|cl| {
                    matches!(
                        cl.as_list().and_then(|l| l.first()?.as_atom()),
                        Some("ens" | "ret" | "body")
                    )
                })
                .unwrap_or(items.len());
            for (offset, req) in new_reqs.iter().enumerate() {
                let clause = SExpr::List(vec![SExpr::Atom("req".to_owned(), sp), req.clone()], sp);
                items.insert(insert_at + offset, clause);
            }
        }
        if let Some(new_ens) = ens {
            items.retain(|cl| cl.as_list().and_then(|l| l.first()?.as_atom()) != Some("ens"));
            let insert_at = items
                .iter()
                .position(|cl| {
                    matches!(
                        cl.as_list().and_then(|l| l.first()?.as_atom()),
                        Some("ret" | "body")
                    )
                })
                .unwrap_or(items.len());
            for (offset, e) in new_ens.iter().enumerate() {
                let clause = SExpr::List(vec![SExpr::Atom("ens".to_owned(), sp), e.clone()], sp);
                items.insert(insert_at + offset, clause);
            }
        }
        self.contract_count = items
            .iter()
            .filter(|cl| {
                matches!(
                    cl.as_list().and_then(|l| l.first()?.as_atom()),
                    Some("req" | "ens")
                )
            })
            .count();
    }
}
