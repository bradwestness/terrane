//! Executable Mermaid `stateDiagram-v2` parser for `.trnspec.md` `### State Machine` blocks.

use crate::ast::{ExportSpec, StateMachineScenario, StateMachineTransition};
use crate::markdown::is_valid_ident;
use crate::markdown_helpers::md_err;
use crate::parser::SpecParseError;
use std::collections::{BTreeMap, BTreeSet};

const VALID_DIRECTIONS: &[&str] = &["LR", "RL", "TB", "BT"];

#[derive(Debug, Clone)]
pub(crate) struct StateMachineBuilder {
    start_line: usize,
    terminal_check: Option<String>,
    accepted_variant: Option<String>,
    rejected_variant: Option<String>,
    has_diagram: bool,
    in_fence: bool,
    fence_start_line: usize,
    fence_lines: Vec<String>,
    initial_states: Vec<String>,
    terminal_states: Vec<String>,
    transitions: Vec<StateMachineTransition>,
}

impl StateMachineBuilder {
    pub(crate) const fn new(start_line: usize) -> Self {
        Self {
            start_line,
            terminal_check: None,
            accepted_variant: None,
            rejected_variant: None,
            has_diagram: false,
            in_fence: false,
            fence_start_line: start_line,
            fence_lines: Vec::new(),
            initial_states: Vec::new(),
            terminal_states: Vec::new(),
            transitions: Vec::new(),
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
                format!("'### State Machine' requires a ```mermaid fenced block, got '```{lang}'"),
            ));
        }
        if self.has_diagram {
            return Err(md_err(
                line_no,
                "duplicate ```mermaid block inside the same '### State Machine' subsection",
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

    pub(crate) fn close_fence(&mut self, line_no: usize) -> Result<(), SpecParseError> {
        self.in_fence = false;
        let lines = std::mem::take(&mut self.fence_lines);
        let parsed = parse_state_diagram(&lines, self.fence_start_line, line_no)?;
        self.initial_states = parsed.initial_states;
        self.terminal_states = parsed.terminal_states;
        self.transitions = parsed.transitions;
        self.has_diagram = true;
        Ok(())
    }

    pub(crate) fn handle_bullet(
        &mut self,
        bullet: &str,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        let Some((lhs, rhs)) = bullet.split_once(':') else {
            return Err(md_err(
                line_no,
                format!(
                    "'### State Machine' bullet must be '- Terminal check: <fn>', '- Accepted: <Variant>', or '- Rejected: <Variant>', got '{bullet}'"
                ),
            ));
        };
        let key = lhs.trim().trim_matches('`').to_ascii_lowercase();
        let val = rhs.trim().trim_matches('`');
        if !is_valid_ident(val) {
            return Err(md_err(
                line_no,
                format!("invalid identifier '{val}' in '### State Machine'"),
            ));
        }
        match key.as_str() {
            "terminal check" | "terminal" | "is_terminal" => {
                if self.terminal_check.is_some() {
                    return Err(md_err(
                        line_no,
                        "duplicate 'Terminal check' in '### State Machine'",
                    ));
                }
                self.terminal_check = Some(val.to_owned());
                Ok(())
            }
            "accepted" | "accept" => {
                if self.accepted_variant.is_some() {
                    return Err(md_err(
                        line_no,
                        "duplicate 'Accepted' override in '### State Machine'",
                    ));
                }
                self.accepted_variant = Some(val.to_owned());
                Ok(())
            }
            "rejected" | "reject" => {
                if self.rejected_variant.is_some() {
                    return Err(md_err(
                        line_no,
                        "duplicate 'Rejected' override in '### State Machine'",
                    ));
                }
                self.rejected_variant = Some(val.to_owned());
                Ok(())
            }
            _ => Err(md_err(
                line_no,
                format!("unknown directive '{lhs}' in '### State Machine'"),
            )),
        }
    }

    pub(crate) fn finish(self, exp: &ExportSpec) -> Result<StateMachineScenario, SpecParseError> {
        if !self.has_diagram {
            return Err(md_err(
                self.start_line,
                format!(
                    "'### State Machine' for '{}' is missing a ```mermaid stateDiagram-v2 block",
                    exp.name
                ),
            ));
        }
        if exp.params.len() != 2 {
            return Err(md_err(
                self.start_line,
                format!(
                    "'### State Machine' requires a 2-parameter '(state, event)' function, but '{}' has {} param(s)",
                    exp.name,
                    exp.params.len()
                ),
            ));
        }
        let term_set: BTreeSet<&str> = self.terminal_states.iter().map(String::as_str).collect();
        for tr in &self.transitions {
            if term_set.contains(tr.from.as_str()) {
                return Err(md_err(
                    self.start_line,
                    format!(
                        "terminal state '{}' (`{} --> [*]`) cannot also have outgoing transition '{} --> {} : {}'",
                        tr.from, tr.from, tr.from, tr.to, tr.event
                    ),
                ));
            }
        }
        Ok(StateMachineScenario {
            callee: exp.name.clone(),
            initial_states: self.initial_states,
            terminal_states: self.terminal_states,
            transitions: self.transitions,
            terminal_check: self.terminal_check,
            accepted_variant: self.accepted_variant,
            rejected_variant: self.rejected_variant,
        })
    }
}

struct ParsedDiagram {
    initial_states: Vec<String>,
    terminal_states: Vec<String>,
    transitions: Vec<StateMachineTransition>,
}

fn parse_state_diagram(
    lines: &[String],
    fence_start_line: usize,
    close_line: usize,
) -> Result<ParsedDiagram, SpecParseError> {
    let mut header_seen = false;
    let mut initial_states = Vec::new();
    let mut initial_seen = BTreeSet::new();
    let mut terminal_states = Vec::new();
    let mut terminal_seen = BTreeSet::new();
    let mut transitions = Vec::new();
    let mut edge_targets: BTreeMap<(String, String), String> = BTreeMap::new();

    for (idx, raw) in lines.iter().enumerate() {
        let line_no = fence_start_line + 1 + idx;
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if !header_seen {
            if line == "stateDiagram-v2" || line == "stateDiagram" {
                header_seen = true;
                continue;
            }
            return Err(md_err(
                line_no,
                format!(
                    "Mermaid block under '### State Machine' must begin with 'stateDiagram-v2', got '{line}'"
                ),
            ));
        }
        if let Some(dir) = line.strip_prefix("direction ") {
            let d = dir.trim();
            if !VALID_DIRECTIONS.contains(&d) {
                return Err(md_err(
                    line_no,
                    format!("invalid Mermaid direction '{d}'; expected LR, RL, TB, or BT"),
                ));
            }
            continue;
        }
        parse_diagram_edge(
            line,
            line_no,
            &mut initial_states,
            &mut initial_seen,
            &mut terminal_states,
            &mut terminal_seen,
            &mut transitions,
            &mut edge_targets,
        )?;
    }

    if !header_seen {
        return Err(md_err(
            close_line,
            "empty ```mermaid block under '### State Machine'; expected 'stateDiagram-v2'",
        ));
    }
    Ok(ParsedDiagram {
        initial_states,
        terminal_states,
        transitions,
    })
}

#[allow(clippy::too_many_arguments)]
fn parse_diagram_edge(
    line: &str,
    line_no: usize,
    initial_states: &mut Vec<String>,
    initial_seen: &mut BTreeSet<String>,
    terminal_states: &mut Vec<String>,
    terminal_seen: &mut BTreeSet<String>,
    transitions: &mut Vec<StateMachineTransition>,
    edge_targets: &mut BTreeMap<(String, String), String>,
) -> Result<(), SpecParseError> {
    let Some((lhs_raw, rhs_raw)) = line.split_once("-->") else {
        return Err(md_err(
            line_no,
            format!("expected Mermaid state transition 'From --> To : Event', got '{line}'"),
        ));
    };
    let from = lhs_raw.trim();
    let rhs = rhs_raw.trim();

    if from == "[*]" {
        if rhs.contains(':') {
            return Err(md_err(
                line_no,
                "initial state edge '[*] --> State' must not carry an event label",
            ));
        }
        if !is_valid_ident(rhs) {
            return Err(md_err(
                line_no,
                format!("invalid initial state name '{rhs}'"),
            ));
        }
        if initial_seen.insert(rhs.to_owned()) {
            initial_states.push(rhs.to_owned());
        }
        return Ok(());
    }

    if !is_valid_ident(from) {
        return Err(md_err(
            line_no,
            format!("invalid source state name '{from}'"),
        ));
    }

    if rhs == "[*]" {
        if terminal_seen.insert(from.to_owned()) {
            terminal_states.push(from.to_owned());
        }
        return Ok(());
    }

    let Some((to_raw, events_raw)) = rhs.split_once(':') else {
        return Err(md_err(
            line_no,
            format!("transition '{from} --> {rhs}' must specify ': <Event>'"),
        ));
    };
    let to = to_raw.trim();
    if !is_valid_ident(to) {
        return Err(md_err(line_no, format!("invalid target state name '{to}'")));
    }
    let mut any_event = false;
    for raw_ev in events_raw.split(',') {
        let ev = raw_ev.trim();
        if ev.is_empty() {
            continue;
        }
        if !is_valid_ident(ev) {
            return Err(md_err(
                line_no,
                format!("invalid event name '{ev}' in transition '{line}'"),
            ));
        }
        any_event = true;
        let key = (from.to_owned(), ev.to_owned());
        if let Some(prev_to) = edge_targets.insert(key, to.to_owned()) {
            return Err(md_err(
                line_no,
                format!(
                    "duplicate/nondeterministic transition for ({from}, {ev}): already targets '{prev_to}'"
                ),
            ));
        }
        transitions.push(StateMachineTransition {
            from: from.to_owned(),
            event: ev.to_owned(),
            to: to.to_owned(),
        });
    }
    if !any_event {
        return Err(md_err(
            line_no,
            format!("transition '{line}' is missing an event name after ':'"),
        ));
    }
    Ok(())
}
