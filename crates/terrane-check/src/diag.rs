//! Structured machine-actionable diagnostics and typed-hole reports.

use serde::{Deserialize, Serialize};
use terrane_ir::{Span, Type};

/// Severity of a checker diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Hard static error preventing compilation.
    Error,
    /// Non-fatal advisory warning.
    Warning,
}

/// A single structured diagnostic for agent or CLI consumption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable diagnostic code (e.g., `E0101`, `E0201`, `E0301`).
    pub code: String,
    /// Severity level.
    pub severity: Severity,
    /// Function in which the diagnostic occurred.
    pub function: String,
    /// Source span.
    pub span: Span,
    /// Concise problem description.
    pub message: String,
    /// Concrete remediation hint for an AI agent or human.
    pub help: String,
}

/// Snapshot of a live binding in scope at a typed hole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindingInfo {
    /// Variable name.
    pub name: String,
    /// Variable type.
    pub ty: Type,
    /// Whether the binding can be mutated.
    pub mutable: bool,
}

/// Report produced when the checker encounters a `(hole ?name)` expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoleReport {
    /// Hole identifier (without leading `?`).
    pub name: String,
    /// Enclosing function.
    pub function: String,
    /// Expected type at the hole site (if constrained by context).
    pub expected_type: Option<Type>,
    /// Effects declared on the enclosing function.
    pub available_effects: Vec<String>,
    /// Live, non-moved bindings visible at this hole.
    pub bindings_in_scope: Vec<BindingInfo>,
}

/// Complete result of checking a Terrane module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckReport {
    /// Module name.
    pub module: String,
    /// Whether zero errors (and zero unresolved holes) were found.
    pub ok: bool,
    /// Structured diagnostics.
    pub diagnostics: Vec<Diagnostic>,
    /// Typed holes discovered during checking.
    pub holes: Vec<HoleReport>,
}
