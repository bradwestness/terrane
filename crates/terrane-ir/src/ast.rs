//! Abstract syntax tree for Terrane's canonical prefix SSA/ANF IR.

pub use crate::ops::{BinOp, HostOp, UnOp};
pub use crate::types::{
    ConstDef, ConstVal, Effect, EnumDef, FieldDef, ParamMode, StructDef, Type, VariantDef,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Source span in 1-based line and column coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Span {
    /// 1-based start line.
    pub line: usize,
    /// 1-based start column.
    pub col: usize,
}

/// Top-level Terrane module containing fixed-layout struct/enum definitions and functions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    /// Module name.
    pub name: String,
    /// Fixed-layout value struct definitions in the module.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structs: Vec<StructDef>,
    /// Tagged union (sum type) definitions in the module.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enums: Vec<EnumDef>,
    /// Compile-time module constant definitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consts: Vec<ConstDef>,
    /// Functions defined in the module.
    pub functions: Vec<Function>,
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
    /// Exhaustive pattern match over a tagged enum: `(match scrutinee (case (Variant b...) stmts...) ...)`.
    Match {
        /// Enum value being matched.
        scrutinee: Expr,
        /// Ordered match arms.
        arms: Vec<MatchArm>,
        /// Source span.
        span: Span,
    },
    /// Structured loop with optional SMT invariants and termination measure: `(while (inv ...) (decreases ...) cond body...)`.
    While {
        /// Loop invariant predicates.
        invariants: Vec<Expr>,
        /// Optional non-negative strictly decreasing termination measure proved by Z3.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decreases: Option<Expr>,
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
    /// Structured concurrency region: `(scope stmt...)`. Requires `Effect::Async`.
    Scope {
        /// Statements executed inside the structured concurrency scope.
        body: Vec<Stmt>,
        /// Source span.
        span: Span,
    },
    /// Structured concurrent fork-join: `(join (let a expr_a) (let b expr_b))`. Requires `Effect::Async`.
    Join {
        /// First binding name.
        lhs_name: String,
        /// First concurrent branch expression.
        lhs_expr: Expr,
        /// Second binding name.
        rhs_name: String,
        /// Second concurrent branch expression.
        rhs_expr: Expr,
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
    /// Construct a tagged enum variant: `(make EnumName VariantName arg0 ...)`.
    MakeEnum {
        /// Enum type name.
        enum_name: String,
        /// Variant name.
        variant: String,
        /// Payload argument expressions.
        args: Vec<Expr>,
    },
    /// Check whether an enum value holds a specific variant: `(is target VariantName)`.
    IsVariant {
        /// Enum expression.
        target: Box<Expr>,
        /// Variant name to test.
        variant: String,
    },
    /// Extract the 0-based `i64` discriminant tag of an enum value: `(tag target)`.
    EnumTag {
        /// Enum expression.
        target: Box<Expr>,
    },
    /// Structured concurrent race returning the faster branch: `(race expr_a expr_b)`. Requires `Effect::Async`.
    Race {
        /// First competing branch expression.
        lhs: Box<Expr>,
        /// Second competing branch expression.
        rhs: Box<Expr>,
    },
    /// Quantified contract-only slice predicate: `(forall <var> <lo> <hi> <body>)`.
    /// Holds iff for all integers `var` with `lo <= var < hi`, `body` evaluates to `true`.
    ForAll {
        /// Quantified integer index variable name.
        var: String,
        /// Inclusive lower bound expression (`i64`/`i32`).
        lo: Box<Expr>,
        /// Exclusive upper bound expression (`i64`/`i32`).
        hi: Box<Expr>,
        /// Boolean body predicate (may reference `var`).
        body: Box<Expr>,
    },
}

/// A single arm inside [`Stmt::Match`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchArm {
    /// Variant or wildcard pattern.
    pub pattern: MatchPattern,
    /// Statements executed when this arm matches.
    pub body: Vec<Stmt>,
    /// Source span of the `(case ...)` arm.
    pub span: Span,
}

/// Pattern matched by a [`MatchArm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchPattern {
    /// Matches a specific enum variant and binds its positional payload values.
    Variant {
        /// Variant name.
        variant: String,
        /// Positional local binding names (`_` discards a field).
        bindings: Vec<String>,
    },
    /// Catch-all wildcard pattern (`_`).
    Wildcard,
}
