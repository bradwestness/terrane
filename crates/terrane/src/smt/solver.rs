//! Z3 SMT-LIB2 solver types and counterexample model parser.

use crate::smt::{ObligationStatus, SmtError, pool};
use std::collections::BTreeMap;

/// Configuration for the Z3 SMT solver process.
#[derive(Debug, Clone)]
pub struct Z3Config {
    /// Path or command name for the Z3 executable (default: `"z3"`).
    pub binary: String,
    /// Per-query timeout in milliseconds.
    pub timeout_ms: u32,
    /// Enable BLAKE3-keyed caching of `Proved` (`unsat`) verdicts (default: `true`).
    pub use_cache: bool,
}

impl Default for Z3Config {
    fn default() -> Self {
        Self {
            binary: "z3".to_owned(),
            timeout_ms: 5_000,
            use_cache: true,
        }
    }
}

/// Self-contained SMT-LIB2 query for a single proof obligation.
#[derive(Debug, Clone)]
pub struct SmtQuery {
    /// Function being verified.
    pub function: String,
    /// Kind of obligation.
    pub kind: String,
    /// Description of what is being proved.
    pub description: String,
    /// Source span.
    pub span: crate::ir::Span,
    /// Complete SMT-LIB2 script ending with `(check-sat)`.
    pub script: String,
    /// SMT symbol names to inspect for counterexample values when `sat`.
    pub witness_symbols: Vec<(String, String)>,
}

/// Raw result parsed from Z3 stdout.
#[derive(Debug, Clone)]
pub struct SolverOutcome {
    /// Proof status.
    pub status: ObligationStatus,
    /// Witness parameter values if `Counterexample`.
    pub counterexample: Option<BTreeMap<String, String>>,
    /// Wall-clock Z3 solve time for this obligation in milliseconds (`0` on BLAKE3 cache hit).
    pub elapsed_ms: u64,
}

/// Executes a single [`SmtQuery`] against the persistent Z3 worker pool (with sound BLAKE3
/// caching of `Proved` verdicts and hard wall-clock timeout protection).
pub fn run_z3_query(query: &SmtQuery, config: &Z3Config) -> Result<SolverOutcome, SmtError> {
    pool::run_pooled_query(query, config)
}

pub(crate) fn parse_get_value(
    stdout: &str,
    symbols: &[(String, String)],
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let rest: String = stdout.lines().skip(1).collect::<Vec<_>>().join(" ");
    for (display_name, smt_name) in symbols {
        let needle = format!("({smt_name} ");
        if let Some(start) = rest.find(&needle) {
            let value_slice = &rest[start + needle.len()..];
            let extracted = extract_balanced_value(value_slice);
            map.insert(display_name.clone(), normalize_smt_value(&extracted));
        }
    }
    map
}

fn extract_balanced_value(s: &str) -> String {
    let trimmed = s.trim_start();
    if trimmed.starts_with('(') {
        let mut depth = 0usize;
        let mut out = String::new();
        for ch in trimmed.chars() {
            out.push(ch);
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        out
    } else {
        trimmed
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != ')')
            .collect()
    }
}

fn normalize_smt_value(raw: &str) -> String {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix("(- ").and_then(|v| v.strip_suffix(')')) {
        return format!("-{}", inner.trim());
    }
    if let Some(hex) = s.strip_prefix("#x")
        && hex.len() == 16
        && let Ok(bits) = u64::from_str_radix(hex, 16)
    {
        return i64::from_ne_bytes(bits.to_ne_bytes()).to_string();
    }
    if let Some(bin) = s.strip_prefix("#b")
        && bin.len() == 64
        && let Ok(bits) = u64::from_str_radix(bin, 2)
    {
        return i64::from_ne_bytes(bits.to_ne_bytes()).to_string();
    }
    s.to_owned()
}
