//! Abstract syntax tree for Terrane's canonical prefix SSA/ANF IR.

pub use crate::ops::{BinOp, HostOp, UnOp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// Source span in 1-based line and column coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Span {
    /// 1-based start line.
    pub line: usize,
    /// 1-based start column.
    pub col: usize,
}

/// Top-level Terrane module containing fixed-layout struct definitions and functions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    /// Module name.
    pub name: String,
    /// Fixed-layout value struct definitions in the module.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structs: Vec<StructDef>,
    /// Functions defined in the module.
    pub functions: Vec<Function>,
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

/// A Terrane function with explicit parameter modes, capability effects, and contracts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Function {
    /// Function identifier.
    pub name: String,
    /// Explicit parameter list.
    pub params: Vec<Param>,
    /// Declared capability effects (empty means pure).
    pub effects: BTreeSet<Effect>,
    /// Precondition predicates assumed on entry and checked at call sites.
    pub requires: Vec<Expr>,
    /// Postcondition predicates proven over the return value (`result`).
    pub ensures: Vec<Expr>,
    /// Return type.
    pub ret: Type,
    /// Function body statements.
    pub body: Vec<Stmt>,
    /// Source span of the function header.
    pub span: Span,
}

/// Function parameter with explicit ownership/borrowing mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param {
    /// Parameter passing mode.
    pub mode: ParamMode,
    /// Parameter name.
    pub name: String,
    /// Parameter type.
    pub ty: Type,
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
    /// Named fixed-layout struct handle `(ptr: u32 << 32) | (field_count: u32)`.
    Struct(String),
}

impl Type {
    /// Returns `true` if this type is an owned linear-memory resource rather than a copyable scalar.
    #[must_use]
    pub const fn is_resource(&self) -> bool {
        matches!(self, Self::Buf | Self::Bytes | Self::Struct(_))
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
            Self::Struct(name) => f.write_str(name),
        }
    }
}

/// Explicit capability effects tracked in every function signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Virtualized I/O logging (`io.write_i64`).
    Io,
    /// Virtualized monotonic clock (`clock.now`).
    Clock,
    /// Virtualized deterministic RNG (`rng.next_i64`).
    Rng,
    /// Linear-memory arena allocation (`alloc` / `alloc_bytes`).
    Alloc,
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Io => "io",
            Self::Clock => "clock",
            Self::Rng => "rng",
            Self::Alloc => "alloc",
        };
        f.write_str(s)
    }
}

/// Statements inside a Terrane function body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Stmt {
    /// Immutable SSA binding: `(let name expr)`.
    Let {
        /// Variable name.
        name: String,
        /// Initializer expression.
        value: Expr,
        /// Source span.
        span: Span,
    },
    /// Mutable local binding: `(let_mut name expr)`.
    LetMut {
        /// Variable name.
        name: String,
        /// Initializer expression.
        value: Expr,
        /// Source span.
        span: Span,
    },
    /// Reassign a mutable local or `mut` parameter: `(set name expr)`.
    Set {
        /// Target variable name.
        name: String,
        /// New value expression.
        value: Expr,
        /// Source span.
        span: Span,
    },
    /// Store an `i64` into a `buf`: `(store buf index value)`.
    Store {
        /// Buffer variable expression.
        buf: Expr,
        /// Element index (`i64`).
        index: Expr,
        /// Value to store (`i64`).
        value: Expr,
        /// Source span.
        span: Span,
    },
    /// Store the low 8 bits of an `i64` into a `bytes` buffer: `(store_u8 bytes index value)`.
    StoreU8 {
        /// Byte buffer expression.
        buf: Expr,
        /// Byte index (`i64`).
        index: Expr,
        /// Byte value (`i64`, low 8 bits stored).
        value: Expr,
        /// Source span.
        span: Span,
    },
    /// Bulk copy `count` bytes from `src[src_off..]` to `dst[dst_off..]` (`memory.copy`).
    CopyBytes {
        /// Destination `bytes` buffer (must be mutable).
        dst: Expr,
        /// Destination byte offset (`i64`).
        dst_off: Expr,
        /// Source `bytes` buffer.
        src: Expr,
        /// Source byte offset (`i64`).
        src_off: Expr,
        /// Byte count (`i64`).
        count: Expr,
        /// Source span.
        span: Span,
    },
    /// Mutate a named field of a struct: `(set_field target field value)`.
    SetField {
        /// Target struct expression (must be mutable/owned).
        target: Expr,
        /// Field name.
        field: String,
        /// New field value.
        value: Expr,
        /// Source span.
        span: Span,
    },
    /// Structured branch: `(if cond (then ...) (else ...))`.
    If {
        /// Boolean condition.
        cond: Expr,
        /// Statements executed when condition is true.
        then_branch: Vec<Stmt>,
        /// Statements executed when condition is false.
        else_branch: Vec<Stmt>,
        /// Source span.
        span: Span,
    },
    /// Structured loop with optional SMT invariants: `(while (inv ...) cond body...)`.
    While {
        /// Loop invariant predicates.
        invariants: Vec<Expr>,
        /// Boolean loop condition.
        cond: Expr,
        /// Loop body statements.
        body: Vec<Stmt>,
        /// Source span.
        span: Span,
    },
    /// Exit the innermost enclosing `while` loop: `(break)`.
    Break {
        /// Source span.
        span: Span,
    },
    /// Jump to the next iteration of the innermost enclosing `while` loop: `(continue)`.
    Continue {
        /// Source span.
        span: Span,
    },
    /// Inline verification obligation checked by Z3: `(assert pred)`.
    Assert {
        /// Boolean predicate that must hold at this program point.
        pred: Expr,
        /// Source span.
        span: Span,
    },
    /// Expression evaluated for its side effects (e.g., `(host io.write_i64 x)`).
    Expr {
        /// Expression to execute.
        expr: Expr,
        /// Source span.
        span: Span,
    },
    /// Function return: `(ret expr)`.
    Ret {
        /// Return value expression.
        value: Expr,
        /// Source span.
        span: Span,
    },
}

/// Expressions in Terrane's canonical prefix IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    /// 64-bit signed integer literal (default integer literal).
    Int(i64),
    /// Explicitly typed 32-bit signed integer literal: `(i32 42)`.
    Int32(i32),
    /// 64-bit floating-point literal.
    Float(f64),
    /// Boolean literal (`true` / `false`).
    Bool(bool),
    /// Unit literal (`unit`).
    Unit,
    /// Static UTF-8 byte-slice string literal (`"Hello, Terrane!\n"`), evaluating to `Type::Bytes`.
    Str(String),
    /// Local variable or parameter reference.
    Var(String),
    /// Typed hole for interactive agent synthesis: `(hole ?name)`.
    Hole(String),
    /// Unary operation.
    Unary {
        /// Operator.
        op: UnOp,
        /// Operand.
        arg: Box<Expr>,
    },
    /// Binary operation.
    Binary {
        /// Operator.
        op: BinOp,
        /// Left operand.
        lhs: Box<Expr>,
        /// Right operand.
        rhs: Box<Expr>,
    },
    /// Branchless ternary select: `(select cond then_val else_val)`.
    Select {
        /// Condition (`bool`).
        cond: Box<Expr>,
        /// Value when true.
        then_val: Box<Expr>,
        /// Value when false.
        else_val: Box<Expr>,
    },
    /// Call another Terrane function in the module/graph: `(call fn args...)`.
    Call {
        /// Callee function name.
        callee: String,
        /// Call arguments.
        args: Vec<Expr>,
    },
    /// Invoke an explicit capability-gated host operation: `(host op args...)`.
    Host {
        /// Host operation.
        op: HostOp,
        /// Arguments.
        args: Vec<Expr>,
    },
    /// Allocate an `i64` buffer of `count` elements in the linear-memory arena.
    Alloc {
        /// Element count (`i64`, must be >= 0).
        count: Box<Expr>,
    },
    /// Allocate a `bytes` buffer of `count` bytes in the linear-memory arena.
    AllocBytes {
        /// Byte count (`i64`, must be >= 0).
        count: Box<Expr>,
    },
    /// Load an `i64` element from a `buf` at `index`.
    Load {
        /// Buffer expression.
        buf: Box<Expr>,
        /// Element index (`i64`).
        index: Box<Expr>,
    },
    /// Load an unsigned byte (`0..=255` zero-extended to `i64`) from a `bytes` buffer at `index`.
    LoadU8 {
        /// Byte buffer expression.
        buf: Box<Expr>,
        /// Byte index (`i64`).
        index: Box<Expr>,
    },
    /// Return the element/byte length (`i64`) of a `buf` or `bytes` handle.
    BufLen {
        /// Buffer expression (`buf` or `bytes`).
        buf: Box<Expr>,
    },
    /// Allocate and initialize a fixed-layout struct: `(new Name field_val1 ...)`.
    NewStruct {
        /// Struct type name.
        name: String,
        /// Field initializer expressions in declaration order.
        args: Vec<Expr>,
    },
    /// Read a named field from a fixed-layout struct: `(get target field)`.
    GetField {
        /// Struct expression.
        target: Box<Expr>,
        /// Field identifier.
        field: String,
    },
}
