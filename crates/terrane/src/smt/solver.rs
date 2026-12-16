//! Z3 subprocess bridge executing self-contained SMT-LIB2 scripts.

use crate::smt::{ObligationStatus, SmtError};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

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
            timeout_ms: 2_000,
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
}

/// Executes a single [`SmtQuery`] against Z3 via stdin/stdout (with sound BLAKE3
/// caching of `Proved` verdicts when enabled).
pub fn run_z3_query(query: &SmtQuery, config: &Z3Config) -> Result<SolverOutcome, SmtError> {
    let cache_key = if config.use_cache && !crate::smt::cache::disabled_by_env() {
        let ver = crate::smt::cache::probe_z3_version(&config.binary)?;
        let key = crate::smt::cache::proof_cache_key(&ver, &query.script);
        if crate::smt::cache::is_proved_cached(key) {
            return Ok(SolverOutcome {
                status: ObligationStatus::Proved,
                counterexample: None,
            });
        }
        Some(key)
    } else {
        None
    };

    let mut full_script = format!(
        "(set-option :timeout {})\n{}",
        config.timeout_ms, query.script
    );
    if !query.witness_symbols.is_empty() {
        full_script.push_str("\n(get-value (");
        for (i, (_, smt_name)) in query.witness_symbols.iter().enumerate() {
            if i > 0 {
                full_script.push(' ');
            }
            full_script.push_str(smt_name);
        }
        full_script.push_str("))\n");
    }

    let mut child = Command::new(&config.binary)
        .args(["-in", "-smt2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| SmtError::SpawnFailed {
            binary: config.binary.clone(),
            source,
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(full_script.as_bytes())
            .map_err(|source| SmtError::SpawnFailed {
                binary: config.binary.clone(),
                source,
            })?;
    }

    let output = child
        .wait_with_output()
        .map_err(|source| SmtError::SpawnFailed {
            binary: config.binary.clone(),
            source,
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let first_line = stdout.lines().next().unwrap_or("").trim();

    match first_line {
        "unsat" => {
            if let Some(key) = cache_key {
                crate::smt::cache::record_proved_cached(key);
            }
            Ok(SolverOutcome {
                status: ObligationStatus::Proved,
                counterexample: None,
            })
        }
        "sat" => {
            let model = parse_get_value(&stdout, &query.witness_symbols);
            Ok(SolverOutcome {
                status: ObligationStatus::Counterexample,
                counterexample: Some(model),
            })
        }
        "unknown" => Ok(SolverOutcome {
            status: ObligationStatus::Unknown,
            counterexample: None,
        }),
        other => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(SmtError::SolverProtocol(format!(
                "unexpected Z3 response '{other}' (stderr: {})",
                stderr.trim()
            )))
        }
    }
}

fn parse_get_value(stdout: &str, symbols: &[(String, String)]) -> BTreeMap<String, String> {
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
