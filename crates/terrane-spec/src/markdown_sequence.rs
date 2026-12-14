//! Executable Mermaid `sequenceDiagram` parser for `.trnspec.md`.

use crate::ast::{CaseValue, SequenceScenario, SequenceStep};
use crate::markdown::is_valid_ident;
use crate::markdown_cases::parse_seed_or_const;
use crate::markdown_helpers::md_err;
use crate::markdown_values::{parse_case_value, parse_stdout_case_value};
use crate::parser::SpecParseError;
use crate::simulate::split_top_level_commas;
use std::collections::BTreeMap;
use terrane_wasm::TypedVal;

#[derive(Debug, Clone)]
pub(crate) struct SequenceBuilder {
    label: Option<String>,
    start_line: usize,
    seed: Option<u64>,
    has_diagram: bool,
    in_fence: bool,
    fence_start_line: usize,
    fence_lines: Vec<String>,
    steps: Vec<SequenceStep>,
}

impl SequenceBuilder {
    pub(crate) fn new(heading: &str, start_line: usize) -> Self {
        let label = heading
            .strip_prefix("Sequence:")
            .or_else(|| heading.strip_prefix("sequence:"))
            .or_else(|| heading.strip_prefix("Sequence "))
            .or_else(|| heading.strip_prefix("sequence "))
            .map(|s| s.trim().trim_matches('`').to_owned())
            .filter(|s| !s.is_empty());
        Self {
            label,
            start_line,
            seed: None,
            has_diagram: false,
            in_fence: false,
            fence_start_line: start_line,
            fence_lines: Vec::new(),
            steps: Vec::new(),
        }
    }

    pub(crate) const fn is_capturing_fence(&self) -> bool {
        self.in_fence
    }

    pub(crate) fn open_fence(&mut self, info: &str, line_no: usize) -> Result<(), SpecParseError> {
        let lang = info.split_whitespace().next().unwrap_or("");
        if !lang.eq_ignore_ascii_case("mermaid") {
            return Err(md_err(
                line_no,
                format!("'Sequence' requires a ```mermaid fenced block, got '```{lang}'"),
            ));
        }
        if self.has_diagram {
            return Err(md_err(
                line_no,
                "duplicate ```mermaid block inside the same 'Sequence' section",
            ));
        }
        self.in_fence = true;
        self.fence_start_line = line_no;
        self.fence_lines.clear();
        Ok(())
    }

    pub(crate) fn push_fence_line(&mut self, raw_line: &str) {
        self.fence_lines.push(raw_line.to_owned());
    }

    pub(crate) fn close_fence(
        &mut self,
        line_no: usize,
        consts: &BTreeMap<String, TypedVal>,
    ) -> Result<(), SpecParseError> {
        self.in_fence = false;
        let lines = std::mem::take(&mut self.fence_lines);
        self.steps = parse_sequence_diagram(&lines, self.fence_start_line, line_no, consts)?;
        self.has_diagram = true;
        Ok(())
    }

    pub(crate) fn handle_bullet(
        &mut self,
        bullet: &str,
        line_no: usize,
        consts: &BTreeMap<String, TypedVal>,
    ) -> Result<(), SpecParseError> {
        let Some((lhs, rhs)) = bullet.split_once(':') else {
            return Err(md_err(
                line_no,
                format!("'Sequence' bullet must be '- Seed: <N>', got '{bullet}'"),
            ));
        };
        let key = lhs.trim().trim_matches('`').to_ascii_lowercase();
        if key != "seed" {
            return Err(md_err(
                line_no,
                format!("unknown directive '{lhs}' in 'Sequence'; expected 'Seed'"),
            ));
        }
        if self.seed.is_some() {
            return Err(md_err(line_no, "duplicate 'Seed' directive in 'Sequence'"));
        }
        self.seed = Some(parse_seed_or_const(rhs, line_no, consts)?);
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<SequenceScenario, SpecParseError> {
        if !self.has_diagram {
            return Err(md_err(
                self.start_line,
                "'Sequence' section is missing a ```mermaid sequenceDiagram block",
            ));
        }
        Ok(SequenceScenario {
            label: self.label,
            seed: self.seed,
            steps: self.steps,
        })
    }
}

fn parse_sequence_diagram(
    lines: &[String],
    fence_start_line: usize,
    close_line: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<Vec<SequenceStep>, SpecParseError> {
    let mut header_seen = false;
    let mut steps: Vec<SequenceStep> = Vec::new();
    let mut pending: Option<(String, String, SequenceStep)> = None;

    for (idx, raw) in lines.iter().enumerate() {
        let line_no = fence_start_line + 1 + idx;
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if !header_seen {
            if line == "sequenceDiagram" {
                header_seen = true;
                continue;
            }
            return Err(md_err(
                line_no,
                format!(
                    "Mermaid block under 'Sequence' must begin with 'sequenceDiagram', got '{line}'"
                ),
            ));
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("participant ") || lower.starts_with("actor ") || lower == "autonumber"
        {
            continue;
        }
        if lower.starts_with("note ") {
            apply_sequence_note(line, line_no, &mut steps, &mut pending, consts)?;
            continue;
        }
        if let Some((from, to, msg)) = split_seq_arrow(line, true) {
            let Some((req_from, req_to, mut step)) = pending.take() else {
                return Err(md_err(
                    line_no,
                    format!("unexpected response '{line}' without a preceding call"),
                ));
            };
            if from != req_to || to != req_from {
                return Err(md_err(
                    line_no,
                    format!(
                        "response '{from}-->>{to}' does not match pending call '{req_from}->>{req_to}'"
                    ),
                ));
            }
            let trimmed = msg.trim();
            if trimmed != "_" && !trimmed.eq_ignore_ascii_case("any") {
                step.expected_return = Some(parse_case_value(trimmed, line_no, consts)?);
            }
            steps.push(step);
        } else if let Some((from, to, msg)) = split_seq_arrow(line, false) {
            if pending.is_some() {
                return Err(md_err(
                    line_no,
                    "previous sequence call is missing a '-->>' response line",
                ));
            }
            let (callee, args) = parse_seq_call(msg, line_no, consts)?;
            pending = Some((
                from.to_owned(),
                to.to_owned(),
                SequenceStep {
                    callee,
                    args,
                    expected_return: None,
                    expected_stdout: None,
                },
            ));
        } else {
            return Err(md_err(
                line_no,
                format!("unrecognized sequenceDiagram line '{line}'"),
            ));
        }
    }

    if !header_seen {
        return Err(md_err(
            close_line,
            "empty ```mermaid block under 'Sequence'; expected 'sequenceDiagram'",
        ));
    }
    if pending.is_some() {
        return Err(md_err(
            close_line,
            "sequenceDiagram ended with an unanswered call (missing '-->>' response)",
        ));
    }
    if steps.is_empty() {
        return Err(md_err(
            close_line,
            "sequenceDiagram must contain at least one call/response pair",
        ));
    }
    Ok(steps)
}

fn apply_sequence_note(
    line: &str,
    line_no: usize,
    steps: &mut [SequenceStep],
    pending: &mut Option<(String, String, SequenceStep)>,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<(), SpecParseError> {
    let Some((_, body)) = line.split_once(':') else {
        return Ok(());
    };
    let trimmed = body.trim();
    let Some(rest) = trimmed
        .strip_prefix("stdout")
        .or_else(|| trimmed.strip_prefix("STDOUT"))
    else {
        return Ok(());
    };
    let val_str = rest.trim().strip_prefix(':').unwrap_or(rest).trim();
    let stdout_val = parse_stdout_case_value(val_str, line_no, consts)?;
    if let Some((_, _, step)) = pending.as_mut() {
        step.expected_stdout = Some(stdout_val);
    } else if let Some(last) = steps.last_mut() {
        last.expected_stdout = Some(stdout_val);
    } else {
        return Err(md_err(
            line_no,
            "sequenceDiagram 'Note ...: stdout' must follow a call",
        ));
    }
    Ok(())
}

fn split_seq_arrow(line: &str, is_response: bool) -> Option<(&str, &str, &str)> {
    let (lhs, msg) = line.split_once(':')?;
    let arrows: &[&str] = if is_response {
        &["-->>", "-->"]
    } else {
        &["->>", "->"]
    };
    for arrow in arrows {
        if let Some((from, to)) = lhs.split_once(arrow) {
            if !is_response && (lhs.contains("-->>") || lhs.contains("-->")) {
                return None;
            }
            let f = from.trim();
            let t = to.trim();
            if is_valid_ident(f) && is_valid_ident(t) {
                return Some((f, t, msg.trim()));
            }
        }
    }
    None
}

fn parse_seq_call(
    msg: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<(String, Vec<CaseValue>), SpecParseError> {
    let call = msg.trim().trim_matches('`').trim();
    let Some(open) = call.find('(') else {
        return Err(md_err(
            line_no,
            format!("sequenceDiagram request must be 'fn(args...)', got '{call}'"),
        ));
    };
    if !call.ends_with(')') {
        return Err(md_err(
            line_no,
            format!("unclosed '(' in sequenceDiagram call '{call}'"),
        ));
    }
    let callee = call[..open].trim();
    if !is_valid_ident(callee) {
        return Err(md_err(
            line_no,
            format!("invalid callee name '{callee}' in sequenceDiagram"),
        ));
    }
    let inner = call[open + 1..call.len() - 1].trim();
    let raw_args = if inner.is_empty() {
        Vec::new()
    } else {
        split_top_level_commas(inner, line_no)?
    };
    let mut args = Vec::with_capacity(raw_args.len());
    for raw in &raw_args {
        args.push(parse_case_value(raw, line_no, consts)?);
    }
    Ok((callee.to_owned(), args))
}
