//! Operators and capability-gated host operations for Terrane IR.

use crate::ast::{Effect, Type};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Capability-gated host import operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HostOp {
    /// Emit an `i64` value to the host trace log. Requires `Effect::Io`.
    IoWriteI64,
    /// Emit a UTF-8 `bytes` slice to the host text output stream. Requires `Effect::Io`.
    IoWriteBytes,
    /// Read the virtual monotonic clock tick (`i64`). Requires `Effect::Clock`.
    ClockNow,
    /// Draw the next deterministic pseudo-random `i64`. Requires `Effect::Rng`.
    RngNextI64,
    /// Sleep the current virtual fiber for `ms` milliseconds (`ms >= 0`). Requires `Effect::Async`.
    AsyncSleepMs,
    /// Cooperatively yield the current virtual fiber. Requires `Effect::Async`.
    AsyncYield,
    /// Check whether a virtual filesystem path exists. Requires `Effect::Fs`.
    FsExists,
    /// Read a virtual filesystem file into a linear-memory `bytes` handle. Requires `Effect::Fs`.
    FsReadBytes,
    /// Write `bytes` to a virtual filesystem path, returning `true` on success. Requires `Effect::Fs`.
    FsWriteBytes,
    /// Delete a virtual filesystem path, returning `true` if removed. Requires `Effect::Fs`.
    FsDelete,
    /// Perform a virtualized HTTP GET request, returning response body `bytes`. Requires `Effect::Http`.
    HttpGet,
    /// Perform a virtualized HTTP POST request with a `bytes` body, returning response body `bytes`. Requires `Effect::Http`.
    HttpPost,
    /// Return the HTTP status code (`i64`) of the most recent `http.get` or `http.post` call. Requires `Effect::Http`.
    HttpLastStatus,
    /// Check whether a virtual database key exists. Requires `Effect::Db`.
    DbHas,
    /// Read a virtual database value into a linear-memory `bytes` handle. Requires `Effect::Db`.
    DbGet,
    /// Write a `bytes` value to a virtual database key, returning `true` on success. Requires `Effect::Db`.
    DbPut,
    /// Delete a virtual database key, returning `true` if removed. Requires `Effect::Db`.
    DbDelete,
    /// Allocate a bounded backpressured async channel/stream with capacity `cap >= 1`. Requires `Effect::Async`.
    ChanNew,
    /// Enqueue a `bytes` chunk into a bounded channel, returning `false` on backpressure/closed. Requires `Effect::Async`.
    ChanSend,
    /// Dequeue the next FIFO `bytes` chunk from a bounded channel (empty if none ready). Requires `Effect::Async`.
    ChanRecv,
    /// Close a bounded channel so future sends fail while buffered items still drain. Requires `Effect::Async`.
    ChanClose,
    /// Return the current buffered item count in a bounded channel. Requires `Effect::Async`.
    ChanLen,
    /// Return `true` iff a bounded channel has been closed (or handle is invalid). Requires `Effect::Async`.
    ChanIsClosed,
    /// Open a virtualized network socket to `host:port`, returning handle `>= 0` or `-1`. Requires `Effect::Net`.
    NetConnect,
    /// Send a `bytes` frame on an open virtual socket, returning `true` on delivery. Requires `Effect::Net`.
    NetSend,
    /// Receive the next queued inbound `bytes` frame on an open virtual socket. Requires `Effect::Net`.
    NetRecv,
    /// Close an open virtual network socket. Requires `Effect::Net`.
    NetClose,
}

impl HostOp {
    /// Required capability effect for invoking this host operation.
    #[must_use]
    pub const fn required_effect(self) -> Effect {
        match self {
            Self::IoWriteI64 | Self::IoWriteBytes => Effect::Io,
            Self::ClockNow => Effect::Clock,
            Self::RngNextI64 => Effect::Rng,
            Self::AsyncSleepMs
            | Self::AsyncYield
            | Self::ChanNew
            | Self::ChanSend
            | Self::ChanRecv
            | Self::ChanClose
            | Self::ChanLen
            | Self::ChanIsClosed => Effect::Async,
            Self::FsExists | Self::FsReadBytes | Self::FsWriteBytes | Self::FsDelete => Effect::Fs,
            Self::HttpGet | Self::HttpPost | Self::HttpLastStatus => Effect::Http,
            Self::DbHas | Self::DbGet | Self::DbPut | Self::DbDelete => Effect::Db,
            Self::NetConnect | Self::NetSend | Self::NetRecv | Self::NetClose => Effect::Net,
        }
    }

    /// Canonical qualified name used in source syntax and Wasm import resolution.
    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::IoWriteI64 => "io.write_i64",
            Self::IoWriteBytes => "io.write_bytes",
            Self::ClockNow => "clock.now",
            Self::RngNextI64 => "rng.next_i64",
            Self::AsyncSleepMs => "async.sleep_ms",
            Self::AsyncYield => "async.yield",
            Self::FsExists => "fs.exists",
            Self::FsReadBytes => "fs.read_bytes",
            Self::FsWriteBytes => "fs.write_bytes",
            Self::FsDelete => "fs.delete",
            Self::HttpGet => "http.get",
            Self::HttpPost => "http.post",
            Self::HttpLastStatus => "http.last_status",
            Self::DbHas => "db.has",
            Self::DbGet => "db.get",
            Self::DbPut => "db.put",
            Self::DbDelete => "db.delete",
            Self::ChanNew => "chan.new",
            Self::ChanSend => "chan.send",
            Self::ChanRecv => "chan.recv",
            Self::ChanClose => "chan.close",
            Self::ChanLen => "chan.len",
            Self::ChanIsClosed => "chan.is_closed",
            Self::NetConnect => "net.connect",
            Self::NetSend => "net.send",
            Self::NetRecv => "net.recv",
            Self::NetClose => "net.close",
        }
    }

    /// Parameter types expected by this host op.
    #[must_use]
    pub const fn param_types(self) -> &'static [Type] {
        match self {
            Self::IoWriteI64
            | Self::AsyncSleepMs
            | Self::ChanNew
            | Self::ChanRecv
            | Self::ChanClose
            | Self::ChanLen
            | Self::ChanIsClosed
            | Self::NetRecv
            | Self::NetClose => &[Type::I64],
            Self::IoWriteBytes
            | Self::FsExists
            | Self::FsReadBytes
            | Self::FsDelete
            | Self::HttpGet
            | Self::DbHas
            | Self::DbGet
            | Self::DbDelete
            | Self::NetConnect => &[Type::Bytes],
            Self::FsWriteBytes | Self::HttpPost | Self::DbPut => &[Type::Bytes, Type::Bytes],
            Self::ChanSend | Self::NetSend => &[Type::I64, Type::Bytes],
            Self::ClockNow | Self::RngNextI64 | Self::AsyncYield | Self::HttpLastStatus => &[],
        }
    }

    /// Return type of this host op.
    #[must_use]
    pub const fn return_type(self) -> Type {
        match self {
            Self::IoWriteI64
            | Self::IoWriteBytes
            | Self::AsyncSleepMs
            | Self::AsyncYield
            | Self::ChanClose
            | Self::NetClose => Type::Unit,
            Self::ClockNow
            | Self::RngNextI64
            | Self::HttpLastStatus
            | Self::ChanNew
            | Self::ChanLen
            | Self::NetConnect => Type::I64,
            Self::FsExists
            | Self::FsWriteBytes
            | Self::FsDelete
            | Self::DbHas
            | Self::DbPut
            | Self::DbDelete
            | Self::ChanSend
            | Self::ChanIsClosed
            | Self::NetSend => Type::Bool,
            Self::FsReadBytes
            | Self::HttpGet
            | Self::HttpPost
            | Self::DbGet
            | Self::ChanRecv
            | Self::NetRecv => Type::Bytes,
        }
    }
}

impl fmt::Display for HostOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.canonical_name())
    }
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
    /// Bitwise AND (integers).
    Band,
    /// Bitwise OR (integers).
    Bor,
    /// Bitwise XOR (integers).
    Bxor,
    /// Bitwise shift left (integers).
    Shl,
    /// Arithmetic shift right (signed integers).
    Shr,
    /// Logical shift right (unsigned bit pattern on integers).
    ShrU,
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

    /// Returns `true` if the operator is a bitwise or shift operation on integers.
    #[must_use]
    pub const fn is_bitwise(self) -> bool {
        matches!(
            self,
            Self::Band | Self::Bor | Self::Bxor | Self::Shl | Self::Shr | Self::ShrU
        )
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
            Self::Band => "band",
            Self::Bor => "bor",
            Self::Bxor => "bxor",
            Self::Shl => "shl",
            Self::Shr => "shr",
            Self::ShrU => "shr_u",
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
