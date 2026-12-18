//! Type, ownership mode, capability effect, struct, and tagged-enum definitions for Terrane IR.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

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

/// Compile-time module constant metadata: `(const NAME <type> <literal>)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstDef {
    /// Constant identifier (typically `UPPER_SNAKE_CASE`).
    pub name: String,
    /// Type of the constant (`i64`, `i32`, `f64`, `bool`, or `bytes`).
    pub ty: Type,
    /// Canonical raw literal token as parsed from the `.trn` S-expression.
    pub raw_value: String,
    /// Source span of the constant declaration.
    pub span: Span,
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
    /// Parses a canonical IR type name (`i32`, `i64`, `f64`, `bool`, `unit`, `buf`, `bytes`, or named).
    #[must_use]
    pub fn from_name(tok: String) -> Self {
        match tok.as_str() {
            "i32" => Self::I32,
            "i64" => Self::I64,
            "f64" => Self::F64,
            "bool" => Self::Bool,
            "unit" => Self::Unit,
            "buf" => Self::Buf,
            "bytes" => Self::Bytes,
            _ => Self::Named(tok),
        }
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
    /// Capability-confined Z3 SMT solver host (`smt.solve`).
    Smt,
    /// Capability-confined nested Wasmtime execution host (`wasm.exec`).
    Wasm,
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
            Self::Smt => "smt",
            Self::Wasm => "wasm",
        };
        f.write_str(s)
    }
}
