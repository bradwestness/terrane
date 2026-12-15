//! Metadata-bullet hydration & invariant validation for `.trn.md` `### State Machine` blocks.
//!
//! Mermaid `stateDiagram-v2` syntax parsing runs in Terrane's self-hosted
//! `compiler/bootstrap/spec_parser.wasm`; this module attaches optional metadata bullets
//! (`- Terminal check:`, `- Accepted:`, `- Rejected:`) and checks duplicate/terminal invariants.

use crate::ast::{
    ExportSpec, Scenario, SequenceScenario, SequenceStep, StateMachineScenario,
    StateMachineTransition,
};
use crate::markdown::is_valid_ident;
use crate::markdown_cases::parse_seed_or_const;
use crate::markdown_helpers::md_err;
use crate::markdown_values::{parse_case_value, parse_stdout_case_value};
use crate::parser::SpecParseError;
use crate::simulate::split_top_level_commas;
use std::collections::{BTreeMap, BTreeSet};
use terrane_wasm::{SelfHostSequenceScenario, SelfHostSpecExport, TypedVal};

#[derive(Debug, Clone)]
pub(crate) struct StateMachineBuilder {
    start_line: usize,
    terminal_check: Option<String>,
    accepted_variant: Option<String>,
    rejected_variant: Option<String>,
    has_diagram: bool,
}

impl StateMachineBuilder {
    pub(crate) const fn new(start_line: usize) -> Self {
        Self {
            start_line,
            terminal_check: None,
            accepted_variant: None,
            rejected_variant: None,
            has_diagram: false,
        }
    }

    pub(crate) const fn mark_diagram(&mut self) {
        self.has_diagram = true;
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

    pub(crate) fn finish(
        self,
        exp: &ExportSpec,
        parsed_exp: &SelfHostSpecExport,
    ) -> Result<StateMachineScenario, SpecParseError> {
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

        let mut transitions = Vec::new();
        let mut edge_targets: BTreeMap<(String, String), String> = BTreeMap::new();
        for tr in &parsed_exp.mermaid_transitions {
            for raw_ev in tr.event.split(',') {
                let ev = raw_ev.trim();
                if ev.is_empty() {
                    continue;
                }
                let key = (tr.from.clone(), ev.to_owned());
                if let Some(prev_to) = edge_targets.insert(key, tr.to.clone()) {
                    return Err(md_err(
                        self.start_line,
                        format!(
                            "duplicate/nondeterministic transition for ({}, {ev}): already targets '{prev_to}'",
                            tr.from
                        ),
                    ));
                }
                transitions.push(StateMachineTransition {
                    from: tr.from.clone(),
                    event: ev.to_owned(),
                    to: tr.to.clone(),
                });
            }
        }

        let term_set: BTreeSet<&str> = parsed_exp
            .mermaid_terminal_states
            .iter()
            .map(String::as_str)
            .collect();
        for tr in &transitions {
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
            initial_states: parsed_exp.mermaid_initial_states.clone(),
            terminal_states: parsed_exp.mermaid_terminal_states.clone(),
            transitions,
            terminal_check: self.terminal_check,
            accepted_variant: self.accepted_variant,
            rejected_variant: self.rejected_variant,
        })
    }
}

pub(crate) fn hydrate_sequences(
    raw_seqs: &[SelfHostSequenceScenario],
    consts: &BTreeMap<String, TypedVal>,
    scenarios: &mut Vec<Scenario>,
) -> Result<(), SpecParseError> {
    for raw in raw_seqs {
        let seed = match &raw.seed_raw {
            Some((s, line_no)) => Some(parse_seed_or_const(s, *line_no, consts)?),
            None => None,
        };
        let mut steps = Vec::with_capacity(raw.steps.len());
        for st in &raw.steps {
            let raw_args = if st.args_raw.is_empty() {
                Vec::new()
            } else {
                split_top_level_commas(&st.args_raw, st.line_no)?
            };
            let mut args = Vec::with_capacity(raw_args.len());
            for a in &raw_args {
                args.push(parse_case_value(a, st.line_no, consts)?);
            }
            let expected_return = match &st.expected_return_raw {
                Some((r, ln)) => Some(parse_case_value(r, *ln, consts)?),
                None => None,
            };
            let expected_stdout = match &st.expected_stdout_raw {
                Some((r, ln)) => Some(parse_stdout_case_value(r, *ln, consts)?),
                None => None,
            };
            steps.push(SequenceStep {
                callee: st.callee.clone(),
                args,
                expected_return,
                expected_stdout,
            });
        }
        scenarios.push(Scenario::Sequence(SequenceScenario {
            label: raw.label.clone(),
            seed,
            steps,
        }));
    }
    Ok(())
}
