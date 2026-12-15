//! Type, ownership mode, capability effect, struct, and tagged-enum definitions for Terrane IR.

use crate::ast::Span;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Fixed-layout record definition: `(struct Name (field f1 ty1) ...)`.
/// Every field occupies an aligned 8-byte slot in linear memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructDef {
    /// `PascalCase` struct type name.
    pub name: String,
    /// Ordered fixed-layout fields.
    pub fields: Vec<FieldDef>,
    /// Source span of the struct declaration.
    pub span: Span,
}

/// Named field inside a [`StructDef`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDef {
    /// Field identifier.
    pub name: String,
    /// Field type.
    pub ty: Type,
}

/// Tagged union / sum type definition: `(enum Name (variant V0 ty...) ...)`.
/// Unit-only enums (all variants have 0 payload fields) lower to zero-allocation `i64` tags;
/// payload-carrying enums lower to fixed-layout linear-memory records `[tag, payload_0, ...]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumDef {
    /// `PascalCase` enum type name.
    pub name: String,
    /// Ordered variant declarations (discriminant tags `0, 1, 2, ...`).
    pub variants: Vec<VariantDef>,
    /// Source span of the enum declaration.
    pub span: Span,
}

impl EnumDef {
    /// Returns `true` if at least one variant carries payload fields (requiring arena allocation).
    #[must_use]
    pub fn has_payload(&self) -> bool {
        self.variants.iter().any(|v| !v.fields.is_empty())
    }

    /// Fixed 8-byte slot count in linear memory for a payload-carrying enum (`1 + max_arity`).
    #[must_use]
    pub fn slot_count(&self) -> usize {
        1 + self
            .variants
            .iter()
            .map(|v| v.fields.len())
            .max()
            .unwrap_or(0)
    }

    /// Looks up a variant by name, returning `(discriminant_tag, &VariantDef)`.
    #[must_use]
    pub fn variant_index(&self, name: &str) -> Option<(usize, &VariantDef)> {
        self.variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == name)
    }
}

/// Single variant inside an [`EnumDef`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantDef {
    /// `PascalCase` variant identifier.
    pub name: String,
    /// Positional payload field types (empty for unit variants).
    pub fields: Vec<Type>,
}

/// Compile-time module constant definition: `(const NAME <type> <literal>)`.
/// Inlined directly into constant instructions and SMT literals with zero runtime overhead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstDef {
    /// Constant identifier (typically `UPPER_SNAKE_CASE`).
    pub name: String,
    /// Scalar type of the constant (`i64`, `i32`, `f64`, or `bool`).
    pub ty: Type,
    /// Compile-time constant literal value.
    pub value: ConstVal,
    /// Source span of the constant declaration.
    pub span: Span,
}

/// Scalar or static-byte literal value held by a [`ConstDef`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConstVal {
    /// Signed 64-bit integer constant.
    I64(i64),
    /// Signed 32-bit integer constant.
    I32(i32),
    /// IEEE-754 64-bit floating-point constant.
    F64(f64),
    /// Boolean constant.
    Bool(bool),
    /// Static UTF-8 byte-slice constant (lowered to Wasm Section 11 Data).
    Bytes(String),
}

impl ConstVal {
    /// Returns the Terrane [`Type`] corresponding to this constant value.
    #[must_use]
    pub const fn ty(&self) -> Type {
        match self {
            Self::I64(_) => Type::I64,
            Self::I32(_) => Type::I32,
            Self::F64(_) => Type::F64,
            Self::Bool(_) => Type::Bool,
            Self::Bytes(_) => Type::Bytes,
        }
    }

    /// Converts this constant value into its equivalent literal [`crate::ast::Expr`].
    #[must_use]
    pub fn to_expr(&self) -> crate::ast::Expr {
        match self {
            Self::I64(v) => crate::ast::Expr::Int(*v),
            Self::I32(v) => crate::ast::Expr::Int32(*v),
            Self::F64(v) => crate::ast::Expr::Float(*v),
            Self::Bool(b) => crate::ast::Expr::Bool(*b),
            Self::Bytes(s) => crate::ast::Expr::Str(s.clone()),
        }
    }
}

/// Ownership / passing mode for parameters and buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamMode {
    /// Copyable scalar value.
    Val,
    /// Owned value moved into the callee.
    Mv,
    /// Exclusive mutable borrow.
    Mut,
    /// Shared immutable borrow.
    Ref,
}

impl fmt::Display for ParamMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Val => "val",
            Self::Mv => "mv",
            Self::Mut => "mut",
            Self::Ref => "ref",
        };
        f.write_str(s)
    }
}

/// Primitive and region-backed types in Terrane.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    /// Signed 32-bit integer.
    I32,
    /// Signed 64-bit integer.
    I64,
    /// IEEE-754 64-bit floating-point number.
    F64,
    /// Boolean value (`0` or `1` in Wasm).
    Bool,
    /// Empty unit type.
    Unit,
    /// Region-allocated linear-memory `i64` buffer handle `(ptr: u32 << 32) | (len: u32)`.
    Buf,
    /// Region-allocated linear-memory byte buffer handle `(ptr: u32 << 32) | (len: u32)`.
    Bytes,
    /// Named user-defined type (`struct` or `enum`).
    Named(String),
}

impl Type {
    /// Returns `true` if this type is conservatively a linear-memory resource rather than a copyable scalar.
    /// (Note: unit-only `enum`s are zero-allocation copyable scalars; check `EnumDef::has_payload` when available.)
    #[must_use]
    pub const fn is_resource(&self) -> bool {
        matches!(self, Self::Buf | Self::Bytes | Self::Named(_))
    }

    /// Returns `true` if this type is a signed integer (`i32` or `i64`).
    #[must_use]
    pub const fn is_int(&self) -> bool {
        matches!(self, Self::I32 | Self::I64)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I32 => f.write_str("i32"),
            Self::I64 => f.write_str("i64"),
            Self::F64 => f.write_str("f64"),
            Self::Bool => f.write_str("bool"),
            Self::Unit => f.write_str("unit"),
            Self::Buf => f.write_str("buf"),
            Self::Bytes => f.write_str("bytes"),
            Self::Named(name) => f.write_str(name),
        }
    }
}

/// Explicit capability effects tracked in every function signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Virtualized I/O logging (`io.write_i64` / `io.write_bytes`).
    Io,
    /// Virtualized monotonic clock (`clock.now`).
    Clock,
    /// Virtualized deterministic RNG (`rng.next_i64`).
    Rng,
    /// Linear-memory arena allocation (`alloc` / `alloc_bytes` / `new` / payload `make`).
    Alloc,
    /// Structured concurrency and virtual async timers (`async.sleep_ms`, `async.yield`, `scope`, `join`, `race`).
    Async,
    /// Virtualized capability-confined filesystem (`fs.exists`, `fs.read_bytes`, `fs.write_bytes`, `fs.delete`).
    Fs,
    /// Virtualized capability-confined HTTP client (`http.get`, `http.post`, `http.last_status`).
    Http,
    /// Virtualized capability-confined key-value/table database (`db.has`, `db.get`, `db.put`, `db.delete`).
    Db,
    /// Virtualized capability-confined TCP/UDP socket networking (`net.connect`, `net.send`, `net.recv`, `net.close`).
    Net,
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Io => "io",
            Self::Clock => "clock",
            Self::Rng => "rng",
            Self::Alloc => "alloc",
            Self::Async => "async",
            Self::Fs => "fs",
            Self::Http => "http",
            Self::Db => "db",
            Self::Net => "net",
        };
        f.write_str(s)
    }
}
