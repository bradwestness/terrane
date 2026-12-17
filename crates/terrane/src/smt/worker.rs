//! Single persistent `z3 -in -smt2` subprocess with `(reset)` reuse, sentinel framing,
//! and a hard wall-clock timeout watchdog.

use crate::smt::solver::{SmtQuery, SolverOutcome, parse_get_value};
use crate::smt::{ObligationStatus, SmtError};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const STATUS_SENTINEL: &str = "__TERRANE_STATUS_END__";
const MODEL_SENTINEL: &str = "__TERRANE_MODEL_END__";

pub(crate) fn hard_query_timeout(timeout_ms: u32) -> Duration {
    let scaled = u64::from(timeout_ms).saturating_mul(3);
    Duration::from_millis(scaled.max(250))
}

pub(crate) enum WorkerErr {
    HardTimeout,
    Broken(std::io::Error),
    Protocol(String),
}

pub(crate) struct Z3Worker {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    rx: Receiver<std::io::Result<String>>,
    pub(crate) tainted: bool,
}

impl Z3Worker {
    pub(crate) fn spawn(binary: &str) -> Result<Self, SmtError> {
        let mut child = Command::new(binary)
            .args(["-in", "-smt2"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| SmtError::SpawnFailed {
                binary: binary.to_owned(),
                source,
            })?;

        let stdin = child.stdin.take().ok_or_else(|| {
            SmtError::SolverProtocol(format!("failed to capture stdin for '{binary}'"))
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            SmtError::SolverProtocol(format!("failed to capture stdout for '{binary}'"))
        })?;

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if tx.send(Ok(line.clone())).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                }
            }
        });

        Ok(Self {
            child,
            stdin: BufWriter::new(stdin),
            rx,
            tainted: false,
        })
    }

    pub(crate) fn run_query(
        &mut self,
        query: &SmtQuery,
        timeout_ms: u32,
    ) -> Result<SolverOutcome, WorkerErr> {
        let script = query.script.trim_end();
        if !script.contains("(check-sat)") {
            return Err(WorkerErr::Protocol(format!(
                "truncated SMT-LIB2 script for '{}' ({} at {}:{}) missing (check-sat)",
                query.function, query.kind, query.span.line, query.span.col
            )));
        }
        let deadline = Instant::now() + hard_query_timeout(timeout_ms);
        writeln!(
            self.stdin,
            "(reset)\n(set-option :timeout {timeout_ms})\n{script}\n(echo \"{STATUS_SENTINEL}\")",
        )
        .and_then(|()| self.stdin.flush())
        .map_err(WorkerErr::Broken)?;

        let lines = self.read_until_sentinel(STATUS_SENTINEL, deadline)?;
        if let Some(err_line) = lines.iter().find(|l| l.starts_with("(error")) {
            self.tainted = true;
            return Err(WorkerErr::Protocol(format!(
                "Z3 error: {}",
                err_line.trim()
            )));
        }

        let status_line = lines
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        match status_line {
            "unsat" => Ok(SolverOutcome {
                status: ObligationStatus::Proved,
                counterexample: None,
                elapsed_ms: 0,
            }),
            "unknown" => Ok(SolverOutcome {
                status: ObligationStatus::Unknown,
                counterexample: None,
                elapsed_ms: 0,
            }),
            "sat" => {
                let model = if query.witness_symbols.is_empty() {
                    BTreeMap::new()
                } else {
                    self.fetch_witness_model(&query.witness_symbols, deadline)?
                };
                Ok(SolverOutcome {
                    status: ObligationStatus::Counterexample,
                    counterexample: Some(model),
                    elapsed_ms: 0,
                })
            }
            "" => {
                self.tainted = true;
                Err(WorkerErr::Protocol(format!(
                    "Z3 returned empty verdict for '{}' ({} at {}:{})",
                    query.function, query.kind, query.span.line, query.span.col
                )))
            }
            other => {
                self.tainted = true;
                Err(WorkerErr::Protocol(format!(
                    "unexpected Z3 response '{other}' for '{}' ({})",
                    query.function, query.kind
                )))
            }
        }
    }

    fn fetch_witness_model(
        &mut self,
        symbols: &[(String, String)],
        deadline: Instant,
    ) -> Result<BTreeMap<String, String>, WorkerErr> {
        write!(self.stdin, "(get-value (").map_err(WorkerErr::Broken)?;
        for (i, (_, smt_name)) in symbols.iter().enumerate() {
            if i > 0 {
                write!(self.stdin, " ").map_err(WorkerErr::Broken)?;
            }
            write!(self.stdin, "{smt_name}").map_err(WorkerErr::Broken)?;
        }
        writeln!(self.stdin, "))\n(echo \"{MODEL_SENTINEL}\")")
            .and_then(|()| self.stdin.flush())
            .map_err(WorkerErr::Broken)?;

        let model_lines = self.read_until_sentinel(MODEL_SENTINEL, deadline)?;
        let joined = format!("sat\n{}", model_lines.join("\n"));
        Ok(parse_get_value(&joined, symbols))
    }

    fn read_until_sentinel(
        &mut self,
        sentinel: &str,
        deadline: Instant,
    ) -> Result<Vec<String>, WorkerErr> {
        let mut collected = Vec::new();
        loop {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                self.tainted = true;
                let _ = self.child.kill();
                return Err(WorkerErr::HardTimeout);
            };
            match self.rx.recv_timeout(remaining) {
                Ok(Ok(line)) => {
                    let trimmed = line.trim();
                    if trimmed.trim_matches('"') == sentinel {
                        return Ok(collected);
                    }
                    collected.push(trimmed.to_owned());
                }
                Ok(Err(io_err)) => {
                    self.tainted = true;
                    return Err(WorkerErr::Broken(io_err));
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.tainted = true;
                    let _ = self.child.kill();
                    return Err(WorkerErr::HardTimeout);
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.tainted = true;
                    return Err(WorkerErr::Broken(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "Z3 process exited unexpectedly",
                    )));
                }
            }
        }
    }
}

impl Drop for Z3Worker {
    fn drop(&mut self) {
        let _ = self.stdin.flush();
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
