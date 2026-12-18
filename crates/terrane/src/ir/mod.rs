//! Core S-expression types, lightweight module/signature metadata, canonical formatting,
//! and BLAKE3 content-addressed semantic graph store for **Terrane**.

pub mod graph;
pub mod module_meta;
pub mod types;

pub use graph::{GraphNode, GraphSnapshot, GraphStore, NodeHash, PatchSummary};
pub use module_meta::{
    ParseError, SExprError, decode_function_meta_tlv, decode_module_meta_tlv, format_function,
    format_module,
};
pub use types::{
    ConstDef, Effect, EnumDef, FieldDef, Function, Module, Param, ParamMode, Span, StructDef, Type,
    VariantDef,
};
