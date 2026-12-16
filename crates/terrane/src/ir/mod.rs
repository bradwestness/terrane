//! Core S-expression types, lightweight module/signature metadata, canonical formatting,
//! and BLAKE3 content-addressed semantic graph store for **Terrane**.

pub mod ast;
pub mod graph;
pub mod module_meta;
pub mod sexpr;
pub mod types;

pub use ast::{
    ConstDef, Effect, EnumDef, FieldDef, Function, Module, Param, ParamMode, Span, StructDef, Type,
    VariantDef,
};
pub use graph::{GraphNode, GraphSnapshot, GraphStore, NodeHash, PatchSummary};
pub use module_meta::{
    ParseError, format_expr, format_function, format_module, parse_function_from_sexprs,
    parse_module_from_sexprs,
};
pub use sexpr::{
    SExpr, SExprError, format_sexpr, format_string_atom, parse_int_atom, unescape_string_atom,
};
