//! SMT-LIB2 verification-condition generator and Z3 solver bridge for **Terrane**.
//!
//! Translates function preconditions (`req`), postconditions (`ens`), loop invariants (`inv`),
//! inline assertions (`assert`), division-by-zero checks, and buffer bounds checks into
//! self-contained SMT-LIB2 queries and parses Z3 counterexamples into structured JSON.

mod expr_smt;
mod solver;
mod vcgen;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use terrane_ir::{Module, Span};
use thiserror::Error;

pub use solver::Z3Config;

/// Errors returned when invoking the external SMT solver.
#[derive(Debug, Error)]
pub enum SmtError {
    /// Failed to spawn or communicate with `z3`.
    #[error("failed to execute Z3 solver '{binary}': {source}")]
    SpawnFailed {
        /// Solver binary path or command name.
        binary: String,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Z3 returned unexpected or error output.
    #[error("Z3 solver error: {0}")]
    SolverProtocol(String),
}

/// Verification status of a single proof obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObligationStatus {
    /// Negated obligation is `unsat` — mathematically proved for all valid inputs.
    Proved,
    /// Negated obligation is `sat` — concrete failing counterexample found.
    Counterexample,
    /// Solver returned `unknown` (e.g., timeout or undecidable nonlinear query).
    Unknown,
}

/// Outcome of verifying a single proof obligation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObligationResult {
    /// Enclosing function name.
    pub function: String,
    /// Obligation category (e.g., `postcondition`, `div_non_zero`, `buf_bounds`, `assert`).
    pub kind: String,
    /// Human- and agent-readable description of the obligation.
    pub description: String,
    /// Source span of the obligation.
    pub span: Span,
    /// Verification verdict.
    pub status: ObligationStatus,
    /// Concrete counterexample mapping parameter names to failing values (when `Counterexample`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counterexample: Option<BTreeMap<String, String>>,
}

/// Complete verification report for a Terrane module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofReport {
    /// Module name.
    pub module: String,
    /// `true` iff every generated obligation was `Proved`.
    pub all_proved: bool,
    /// Total obligations checked.
    pub total: usize,
    /// Number of proved obligations.
    pub proved: usize,
    /// Number of failed / counterexample obligations.
    pub failed: usize,
    /// Per-obligation results.
    pub obligations: Vec<ObligationResult>,
}

/// Generates and verifies all SMT proof obligations for `module` using Z3.
pub fn prove_module(module: &Module, config: &Z3Config) -> Result<ProofReport, SmtError> {
    let queries = vcgen::generate_module_queries(module);
    let mut results = Vec::with_capacity(queries.len());
    let mut proved = 0usize;
    let mut failed = 0usize;

    for query in queries {
        let outcome = solver::run_z3_query(&query, config)?;
        match outcome.status {
            ObligationStatus::Proved => proved += 1,
            ObligationStatus::Counterexample | ObligationStatus::Unknown => failed += 1,
        }
        results.push(ObligationResult {
            function: query.function,
            kind: query.kind,
            description: query.description,
            span: query.span,
            status: outcome.status,
            counterexample: outcome.counterexample,
        });
    }

    Ok(ProofReport {
        module: module.name.clone(),
        all_proved: failed == 0,
        total: results.len(),
        proved,
        failed,
        obligations: results,
    })
}
