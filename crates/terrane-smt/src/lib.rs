//! SMT-LIB2 verification-condition generator and Z3 solver bridge for **Terrane**.
//!
//! Translates function preconditions (`req`), postconditions (`ens`), loop invariants (`inv`),
//! inline assertions (`assert`), division-by-zero checks, and buffer bounds checks into
//! self-contained SMT-LIB2 queries and parses Z3 counterexamples into structured JSON.

mod async_smt;
mod enum_smt;
mod expr_smt;
mod solver;
mod vcgen;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{Module, Span};
use thiserror::Error;

pub use solver::{SmtQuery, Z3Config, run_z3_query};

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
    prove_queries(&module.name, queries, config)
}

/// Modularly verifies only `target_functions` inside `module` (e.g., consumer functions in a
/// linked module), relying on imported functions' `req`/`ens` contracts as verified summaries.
pub fn prove_module_subset(
    module: &Module,
    target_functions: &BTreeSet<String>,
    config: &Z3Config,
) -> Result<ProofReport, SmtError> {
    let queries = vcgen::generate_subset_queries(module, Some(target_functions));
    prove_queries(&module.name, queries, config)
}

/// Parses a `;@@QUERY <fn>|<kind>|<line>:<col>|<witness_csv>` bundle emitted by
/// `compiler/smt_vcgen.wasm` into executable [`SmtQuery`] items.
#[must_use]
pub fn parse_smt_bundle(bundle: &str) -> Vec<SmtQuery> {
    let mut queries = Vec::new();
    let mut current: Option<SmtQuery> = None;

    for line in bundle.lines() {
        if let Some(header) = line.strip_prefix(";@@QUERY ") {
            if let Some(q) = current.take() {
                queries.push(q);
            }
            let mut parts = header.splitn(4, '|');
            let function = parts.next().unwrap_or("").to_owned();
            let kind = parts.next().unwrap_or("").to_owned();
            let loc = parts.next().unwrap_or("1:1");
            let mut loc_parts = loc.split(':');
            let line_no = loc_parts
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1);
            let col_no = loc_parts
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1);
            let wit_csv = parts.next().unwrap_or("");
            let witness_symbols = wit_csv
                .split(',')
                .filter_map(|pair| {
                    let (u, s) = pair.split_once('=')?;
                    if u.is_empty() || s.is_empty() {
                        None
                    } else {
                        Some((u.to_owned(), s.to_owned()))
                    }
                })
                .collect();
            let description = format!("{kind} at {line_no}:{col_no}");
            current = Some(SmtQuery {
                function,
                kind,
                description,
                span: Span {
                    line: line_no,
                    col: col_no,
                },
                script: String::new(),
                witness_symbols,
            });
        } else if let Some(q) = current.as_mut() {
            q.script.push_str(line);
            q.script.push('\n');
        }
    }
    if let Some(q) = current {
        queries.push(q);
    }
    queries
}

/// Verifies every SMT-LIB2 obligation in a `;@@QUERY` bundle emitted by `compiler/smt_vcgen.wasm`.
pub fn prove_smt_bundle(
    module_name: &str,
    bundle: &str,
    config: &Z3Config,
) -> Result<ProofReport, SmtError> {
    let queries = parse_smt_bundle(bundle);
    prove_queries(module_name, queries, config)
}

fn prove_queries(
    module_name: &str,
    queries: Vec<SmtQuery>,
    config: &Z3Config,
) -> Result<ProofReport, SmtError> {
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
        module: module_name.to_owned(),
        all_proved: failed == 0,
        total: results.len(),
        proved,
        failed,
        obligations: results,
    })
}
