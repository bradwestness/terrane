//! Section state machine, code-fence routing, and pending-builder flushing for `.trn.md`.

use crate::ast::{ExportSpec, Scenario};
use crate::markdown_cases::CaseBuilder;
use crate::markdown_mermaid::StateMachineBuilder;
use crate::markdown_scenarios::{FuzzHeader, TableSchema};
use crate::markdown_sequence::SequenceBuilder;
use crate::markdown_topology::TopologyBuilder;
use crate::parser::SpecParseError;
use crate::simulate::SimulateHeader;
use std::collections::BTreeMap;
use terrane_wasm::TypedVal;

#[derive(Debug, Clone)]
pub(crate) enum Section {
    Preamble,
    Permissions,
    Dependencies,
    Constants,
    Limits,
    Functions,
    Topology(Box<TopologyBuilder>),
    Sequence(Box<SequenceBuilder>),
    Export {
        idx: usize,
        nested: bool,
        sub: ExportSub,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum ExportSub {
    Contracts,
    Examples {
        schema: Option<TableSchema>,
        sep_seen: bool,
    },
    Case(Box<CaseBuilder>),
    StateMachine(Box<StateMachineBuilder>),
    Sequence(Box<SequenceBuilder>),
    Simulate(SimulateHeader),
    Fuzz(FuzzHeader),
}

impl Section {
    pub(crate) fn open_fence(&mut self, info: &str, line_no: usize) -> Result<(), SpecParseError> {
        match self {
            Self::Topology(tb) => tb.open_fence(info, line_no)?,
            Self::Sequence(sb) => sb.open_fence(info, line_no)?,
            Self::Export { sub, .. } => match sub {
                ExportSub::Case(cb) if cb.wants_fence() => cb.open_fence(),
                ExportSub::StateMachine(sm) => sm.open_fence(info, line_no)?,
                ExportSub::Sequence(sb) => sb.open_fence(info, line_no)?,
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn push_fence_line(&mut self, raw_line: &str) {
        match self {
            Self::Topology(tb) if tb.is_capturing_fence() => tb.push_fence_line(raw_line),
            Self::Sequence(sb) if sb.is_capturing_fence() => sb.push_fence_line(raw_line),
            Self::Export { sub, .. } => match sub {
                ExportSub::Case(cb) if cb.is_capturing_fence() => cb.push_fence_line(raw_line),
                ExportSub::StateMachine(sm) if sm.is_capturing_fence() => {
                    sm.push_fence_line(raw_line);
                }
                ExportSub::Sequence(sb) if sb.is_capturing_fence() => sb.push_fence_line(raw_line),
                _ => {}
            },
            _ => {}
        }
    }

    pub(crate) fn close_fence(
        &mut self,
        line_no: usize,
        consts: &BTreeMap<String, TypedVal>,
    ) -> Result<(), SpecParseError> {
        match self {
            Self::Topology(tb) if tb.is_capturing_fence() => return tb.close_fence(line_no),
            Self::Sequence(sb) if sb.is_capturing_fence() => {
                return sb.close_fence(line_no, consts);
            }
            Self::Export { sub, .. } => match sub {
                ExportSub::Case(cb) if cb.is_capturing_fence() => return cb.close_fence(line_no),
                ExportSub::StateMachine(sm) if sm.is_capturing_fence() => {
                    return sm.close_fence(line_no);
                }
                ExportSub::Sequence(sb) if sb.is_capturing_fence() => {
                    return sb.close_fence(line_no, consts);
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn flush_pending(
        self,
        exports: &[ExportSpec],
        scenarios: &mut Vec<Scenario>,
    ) -> Result<Self, SpecParseError> {
        match self {
            Self::Topology(tb) => {
                scenarios.push(Scenario::Topology(tb.finish()?));
                Ok(Self::Preamble)
            }
            Self::Sequence(sb) => {
                scenarios.push(Scenario::Sequence(sb.finish()?));
                Ok(Self::Preamble)
            }
            Self::Export {
                idx,
                nested,
                sub: ExportSub::Case(cb),
            } => {
                scenarios.push(Scenario::TypedCall(cb.finish(&exports[idx])?));
                Ok(Self::Export {
                    idx,
                    nested,
                    sub: ExportSub::Contracts,
                })
            }
            Self::Export {
                idx,
                nested,
                sub: ExportSub::StateMachine(sm),
            } => {
                scenarios.push(Scenario::StateMachine(sm.finish(&exports[idx])?));
                Ok(Self::Export {
                    idx,
                    nested,
                    sub: ExportSub::Contracts,
                })
            }
            Self::Export {
                idx,
                nested,
                sub: ExportSub::Sequence(sb),
            } => {
                scenarios.push(Scenario::Sequence(sb.finish()?));
                Ok(Self::Export {
                    idx,
                    nested,
                    sub: ExportSub::Contracts,
                })
            }
            other => Ok(other),
        }
    }
}

pub(crate) fn looks_like_export_sub(heading: &str) -> bool {
    let lc = heading.to_ascii_lowercase();
    lc == "examples"
        || lc == "contracts"
        || lc == "case"
        || lc.starts_with("case:")
        || lc.starts_with("case ")
        || lc == "state machine"
        || lc == "state diagram"
        || lc == "fsm"
        || is_sequence_heading(heading)
        || lc.starts_with("simulate")
        || lc.starts_with("fuzz")
}

pub(crate) fn join_doc_lines(lines: &[String]) -> Option<String> {
    let mut trimmed = lines;
    while trimmed.first().is_some_and(String::is_empty) {
        trimmed = &trimmed[1..];
    }
    while trimmed.last().is_some_and(String::is_empty) {
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    if trimmed.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, line) in trimmed.iter().enumerate() {
        if i > 0 {
            if line.is_empty() || trimmed[i - 1].is_empty() {
                out.push('\n');
            } else {
                out.push(' ');
            }
        }
        out.push_str(line);
    }
    let s = out.trim().to_owned();
    if s.is_empty() { None } else { Some(s) }
}

pub(crate) fn append_doc_line(doc: &mut Option<String>, line: &str) {
    let buf = doc.get_or_insert_with(String::new);
    if !buf.is_empty() {
        if buf.ends_with('\n') {
            buf.push('\n');
        } else {
            buf.push(' ');
        }
    }
    buf.push_str(line);
}

pub(crate) fn trim_export_docs(exports: &mut [ExportSpec]) {
    for exp in exports {
        if let Some(d) = exp.doc.as_mut() {
            let trimmed = d.trim();
            if trimmed.is_empty() {
                exp.doc = None;
            } else if trimmed.len() != d.len() {
                *d = trimmed.to_owned();
            }
        }
    }
}

pub(crate) fn is_sequence_heading(heading: &str) -> bool {
    heading.eq_ignore_ascii_case("sequence")
        || heading.to_ascii_lowercase().starts_with("sequence:")
        || heading.to_ascii_lowercase().starts_with("sequence ")
}

pub(crate) fn strip_bullet(line: &str) -> Option<&str> {
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .map(str::trim)
}
