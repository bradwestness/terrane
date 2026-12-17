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
    ParseError, decode_function_meta_tlv, decode_module_meta_tlv, format_expr, format_function,
    format_module,
};
pub use sexpr::{SExpr, SExprError, format_sexpr};
