//! Lightweight module & function metadata AST for Terrane IR.
//!
//! Full type/ownership checking, SMT VC generation, WebAssembly emission, and IR rewriting
//! execute inside Terrane's self-hosted `.wasm` passes (`compiler/bootstrap/*.wasm`).
//! Stage-0 Rust retains only signature metadata (`Module`, `Function`, `StructDef`, `EnumDef`,
//! `ConstDef`) plus each function's canonical `(fn ...)` source string emitted by
//! `cli.wasm::parse_module_meta` / `parse_function_meta` for BLAKE3 hashing and Wasmtime
//! typed host marshalling.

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

/// Function signature metadata paired with its canonical `(fn ...)` S-expression source.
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
    /// Canonical `(fn ...)` S-expression formatted by `cli.wasm::parse_module_meta`.
    pub canonical_src: String,
    /// Direct `(call <callee> ...)` targets referenced in this function.
    pub callees: BTreeSet<String>,
    /// Total number of `(req ...)` + `(ens ...)` contract clauses.
    pub contract_count: usize,
    /// Source span of the function declaration.
    pub span: Span,
}
