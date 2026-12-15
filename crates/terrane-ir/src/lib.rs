//! Core IR, S-expression parser, canonical formatter, and BLAKE3 content-addressed
//! semantic graph store for the **Terrane** agent-first systems language.

pub mod ast;
mod expr_parser;
pub mod graph;
pub mod ops;
pub mod parser;
mod parser_util;
pub mod printer;
pub mod sexpr;
pub mod types;

pub use ast::{
    BinOp, ConstDef, ConstVal, Effect, EnumDef, Expr, FieldDef, Function, HostOp, MatchArm,
    MatchPattern, Module, Param, ParamMode, Span, Stmt, StructDef, Type, UnOp, VariantDef,
};
pub use graph::{GraphNode, GraphSnapshot, GraphStore, NodeHash, PatchSummary};
pub use parser::{
    ParseError, parse_expr_from_sexpr, parse_function_from_sexprs, parse_module_from_sexprs,
};
pub use printer::{format_expr, format_function, format_module};
