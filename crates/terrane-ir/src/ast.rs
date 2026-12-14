//! Abstract syntax tree for Terrane's canonical prefix SSA/ANF IR.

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

/// Top-level Terrane module containing functions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    /// Module name.
    pub name: String,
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

/// Primitive and region-backed types in Terrane v0.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// Region-allocated linear memory `i64` buffer handle `(ptr: i32, len: i32)` packed in `i64`.
    Buf,
}

impl Type {
    /// Returns `true` if this type is an owned linear-memory resource rather than a copyable scalar.
    #[must_use]
    pub const fn is_resource(self) -> bool {
        matches!(self, Self::Buf)
    }

    /// Returns `true` if this type is a signed integer (`i32` or `i64`).
    #[must_use]
    pub const fn is_int(self) -> bool {
        matches!(self, Self::I32 | Self::I64)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::F64 => "f64",
            Self::Bool => "bool",
            Self::Unit => "unit",
            Self::Buf => "buf",
        };
        f.write_str(s)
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
    /// Linear-memory arena allocation (`alloc`).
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

/// Capability-gated host import operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HostOp {
    /// Emit an `i64` value to the host trace log. Requires `Effect::Io`.
    IoWriteI64,
    /// Read the virtual monotonic clock tick (`i64`). Requires `Effect::Clock`.
    ClockNow,
    /// Draw the next deterministic pseudo-random `i64`. Requires `Effect::Rng`.
    RngNextI64,
}

impl HostOp {
    /// Required capability effect for invoking this host operation.
    #[must_use]
    pub const fn required_effect(self) -> Effect {
        match self {
            Self::IoWriteI64 => Effect::Io,
            Self::ClockNow => Effect::Clock,
            Self::RngNextI64 => Effect::Rng,
        }
    }

    /// Canonical qualified name used in source syntax and Wasm import resolution.
    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::IoWriteI64 => "io.write_i64",
            Self::ClockNow => "clock.now",
            Self::RngNextI64 => "rng.next_i64",
        }
    }

    /// Parameter types expected by this host op.
    #[must_use]
    pub const fn param_types(self) -> &'static [Type] {
        match self {
            Self::IoWriteI64 => &[Type::I64],
            Self::ClockNow | Self::RngNextI64 => &[],
        }
    }

    /// Return type of this host op.
    #[must_use]
    pub const fn return_type(self) -> Type {
        match self {
            Self::IoWriteI64 => Type::Unit,
            Self::ClockNow | Self::RngNextI64 => Type::I64,
        }
    }
}

impl fmt::Display for HostOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.canonical_name())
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
    /// Store an `i64` into a region buffer: `(store buf index value)`.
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
    /// Load an `i64` element from a buffer at `index`.
    Load {
        /// Buffer expression.
        buf: Box<Expr>,
        /// Element index (`i64`).
        index: Box<Expr>,
    },
    /// Return the element length (`i64`) of a buffer handle.
    BufLen {
        /// Buffer expression.
        buf: Box<Expr>,
    },
}

/// Unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnOp {
    /// Logical negation (`bool -> bool`).
    Not,
    /// Arithmetic negation (`i32/i64/f64`).
    Neg,
}

impl fmt::Display for UnOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Not => f.write_str("not"),
            Self::Neg => f.write_str("neg"),
        }
    }
}

/// Binary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinOp {
    /// Addition.
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
    /// Signed integer or float division.
    Div,
    /// Signed integer remainder.
    Rem,
    /// Equality.
    Eq,
    /// Inequality.
    Ne,
    /// Less-than.
    Lt,
    /// Less-than-or-equal.
    Le,
    /// Greater-than.
    Gt,
    /// Greater-than-or-equal.
    Ge,
    /// Logical AND (`bool`).
    And,
    /// Logical OR (`bool`).
    Or,
    /// Logical implication (`bool`, used in contracts).
    Implies,
}

impl BinOp {
    /// Returns `true` if the operator produces a `bool` from numeric/comparable operands.
    #[must_use]
    pub const fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge
        )
    }

    /// Returns `true` if the operator takes and returns `bool`.
    #[must_use]
    pub const fn is_logical(self) -> bool {
        matches!(self, Self::And | Self::Or | Self::Implies)
    }
}

impl fmt::Display for BinOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Rem => "rem",
            Self::Eq => "eq",
            Self::Ne => "ne",
            Self::Lt => "lt",
            Self::Le => "le",
            Self::Gt => "gt",
            Self::Ge => "ge",
            Self::And => "and",
            Self::Or => "or",
            Self::Implies => "implies",
        };
        f.write_str(s)
    }
}
