//! Executable Markdown (`.trn.md`) specification parser.
//!
//! Structural parsing (title, docstrings, `## Permissions`, `## Limits`, `## Dependencies`,
//! exported function signatures, and fence/section validation) runs in Terrane's self-hosted
//! `compiler/bootstrap/spec_parser.wasm`; this module hydrates inline contract expressions,
//! typed scenario tables, `### Case` fixtures, Mermaid diagrams, `### Simulate`, and `### Fuzz`.

use crate::ast::{
    Budget, CapabilityPolicy, DepSpec, ExportSpec, ParamSpec, PropertyScenario, Scenario, Spec,
    TopologyDiagram, TopologyEdge,
};
use crate::markdown_cases::{CaseBuilder, parse_const_bullet, resolve_spec_constants};
use crate::markdown_helpers::{md_err, parse_contract_bullet, parse_md_type};
use crate::markdown_mermaid::StateMachineBuilder;
use crate::markdown_scenarios::{
    is_table_separator, parse_fuzz_bullet, parse_fuzz_heading, parse_table_header, parse_table_row,
};
use crate::markdown_sequence::SequenceBuilder;
use crate::markdown_state::{
    ExportSub, Section, is_sequence_heading, looks_like_export_sub, strip_bullet,
};
use crate::parser::SpecParseError;
use crate::policy::mask_to_effects;
use crate::simulate::{parse_simulate_bullet, parse_simulate_heading};
use std::collections::{BTreeMap, BTreeSet};
use terrane_wasm::{
    SelfHostSpecExport, SelfHostSpecOutput, TypedVal, parse_markdown_spec_self_hosted,
};

struct MdParser<'a> {
    constants: BTreeMap<String, TypedVal>,
    exports: Vec<ExportSpec>,
    parsed_exports: &'a [SelfHostSpecExport],
    next_export: usize,
    scenarios: Vec<Scenario>,
    saw_topology: bool,
    section: Section,
}

/// Parses an Executable Markdown (`.trn.md`) specification into a [`Spec`].
pub fn parse_markdown_spec(input: &str) -> Result<Spec, SpecParseError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let parsed = parse_markdown_spec_self_hosted(input)
        .map_err(|e| md_err(1, format!("self-hosted spec_parser.wasm failed: {e}")))?
        .map_err(|e| md_err(e.line.max(1), e.describe()))?;

    let (deps, exports) = hydrate_header(&parsed)?;
    let mut parser = MdParser {
        constants: BTreeMap::new(),
        exports,
        parsed_exports: &parsed.exports,
        next_export: 0,
        scenarios: Vec::new(),
        saw_topology: false,
        section: Section::Preamble,
    };

    let mut fence_start_line: Option<usize> = None;
    for (zero_idx, raw_line) in input.lines().enumerate() {
        let line_no = zero_idx + 1;
        let line = raw_line.trim();
        if line.starts_with("```") {
            if fence_start_line.is_some() {
                fence_start_line = None;
                parser.section.close_fence(line_no, &parser.constants)?;
            } else {
                fence_start_line = Some(line_no);
                let info = line.strip_prefix("```").unwrap_or("").trim();
                parser.section.open_fence(info, line_no)?;
            }
            continue;
        }
        if fence_start_line.is_some() {
            parser.section.push_fence_line(raw_line);
            continue;
        }
        if line.is_empty() {
            continue;
        }
        parser.process_line(line, line_no)?;
    }

    parser.flush_active_case()?;
    if parser.saw_topology || !parsed.topology_edges.is_empty() {
        let edges = parsed
            .topology_edges
            .iter()
            .map(|e| TopologyEdge {
                from: e.from.clone(),
                to: e.to.clone(),
                allow: e.allow_mask.map(mask_to_effects),
            })
            .collect();
        parser
            .scenarios
            .push(Scenario::Topology(TopologyDiagram { edges }));
    }
    resolve_spec_constants(
        &parser.constants,
        &mut parser.exports,
        &mut parser.scenarios,
    );

    Ok(Spec {
        name: parsed.name,
        version: "v1".to_owned(),
        doc: parsed.doc,
        capabilities: CapabilityPolicy {
            has_allowlist: parsed.has_allowlist,
            allow: mask_to_effects(parsed.allow_mask),
            deny: mask_to_effects(parsed.deny_mask),
        },
        deps,
        constants: parser.constants,
        exports: parser.exports,
        budget: Budget {
            max_wasm_bytes: parsed.max_wasm_bytes,
            max_arena_bytes: parsed.max_arena_bytes,
            max_fuel: parsed.max_fuel,
        },
        scenarios: parser.scenarios,
    })
}

fn hydrate_header(
    parsed: &SelfHostSpecOutput,
) -> Result<(Vec<DepSpec>, Vec<ExportSpec>), SpecParseError> {
    let mut deps = Vec::with_capacity(parsed.deps.len());
    let mut seen_deps = BTreeSet::new();
    for d in &parsed.deps {
        if !seen_deps.insert(d.plate.clone()) {
            return Err(md_err(
                1,
                format!("duplicate dependency on plate '{}'", d.plate),
            ));
        }
        let hash = match &d.hash {
            Some(h) => {
                let lc = h.to_ascii_lowercase();
                if lc.len() < 8 || lc.len() > 64 || !lc.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(md_err(
                        1,
                        format!("invalid blake3 hash pin '{lc}'; expected 8..64 hex chars"),
                    ));
                }
                Some(lc)
            }
            None => None,
        };
        deps.push(DepSpec {
            plate: d.plate.clone(),
            hash,
            allow: d.allow_mask.map(mask_to_effects),
        });
    }

    let mut exports = Vec::with_capacity(parsed.exports.len());
    let mut seen_exports = BTreeSet::new();
    for e in &parsed.exports {
        if !seen_exports.insert(e.name.clone()) {
            return Err(md_err(
                1,
                format!("duplicate exported function '{}'", e.name),
            ));
        }
        let mut params = Vec::with_capacity(e.params.len());
        let mut seen_params = BTreeSet::new();
        for p in &e.params {
            if !seen_params.insert(p.name.clone()) {
                return Err(md_err(1, format!("duplicate parameter '{}'", p.name)));
            }
            params.push(ParamSpec {
                name: p.name.clone(),
                ty: parse_md_type(&p.ty, 1)?,
                doc: None,
            });
        }
        exports.push(ExportSpec {
            name: e.name.clone(),
            doc: e.doc.clone(),
            params,
            ret: parse_md_type(&e.ret, 1)?,
            requires: Vec::new(),
            ensures: Vec::new(),
        });
    }
    Ok((deps, exports))
}

impl MdParser<'_> {
    fn flush_active_case(&mut self) -> Result<(), SpecParseError> {
        let prev = std::mem::replace(&mut self.section, Section::Preamble);
        self.section =
            prev.flush_pending(&self.exports, self.parsed_exports, &mut self.scenarios)?;
        Ok(())
    }

    fn process_line(&mut self, line: &str, line_no: usize) -> Result<(), SpecParseError> {
        if line.starts_with("# ") {
            self.flush_active_case()?;
            self.section = Section::Preamble;
            return Ok(());
        }
        if let Some(h2) = line.strip_prefix("## ") {
            self.flush_active_case()?;
            return self.handle_h2(h2.trim(), line_no);
        }
        if let Some(h3) = line.strip_prefix("### ") {
            self.flush_active_case()?;
            return self.handle_h3(h3.trim(), line_no);
        }
        if let Some(h4) = line.strip_prefix("#### ") {
            self.flush_active_case()?;
            return self.handle_h4(h4.trim(), line_no);
        }
        self.handle_body_line(line, line_no)
    }

    fn handle_h2(&mut self, heading: &str, line_no: usize) -> Result<(), SpecParseError> {
        if heading.eq_ignore_ascii_case("permissions")
            || heading.eq_ignore_ascii_case("capabilities")
        {
            self.section = Section::Permissions;
        } else if heading.eq_ignore_ascii_case("dependencies")
            || heading.eq_ignore_ascii_case("plates")
        {
            self.section = Section::Dependencies;
        } else if heading.eq_ignore_ascii_case("constants")
            || heading.eq_ignore_ascii_case("consts")
        {
            self.section = Section::Constants;
        } else if heading.eq_ignore_ascii_case("limits")
            || heading.eq_ignore_ascii_case("budget")
            || heading.eq_ignore_ascii_case("budgets")
        {
            self.section = Section::Limits;
        } else if heading.eq_ignore_ascii_case("functions")
            || heading.eq_ignore_ascii_case("exports")
        {
            self.section = Section::Functions;
        } else if heading.eq_ignore_ascii_case("topology") {
            self.saw_topology = true;
            self.section = Section::Topology;
        } else if is_sequence_heading(heading) {
            self.section = Section::Sequence(Box::new(SequenceBuilder::new(heading, line_no)));
        } else {
            self.open_export_section(line_no, false)?;
        }
        Ok(())
    }

    fn open_export_section(&mut self, line_no: usize, nested: bool) -> Result<(), SpecParseError> {
        if self.next_export >= self.exports.len() {
            return Err(md_err(line_no, "unexpected function heading"));
        }
        let idx = self.next_export;
        self.next_export += 1;
        self.section = Section::Export {
            idx,
            nested,
            sub: ExportSub::Contracts,
        };
        Ok(())
    }

    fn handle_h3(&mut self, heading: &str, line_no: usize) -> Result<(), SpecParseError> {
        match self.section {
            Section::Functions | Section::Export { nested: true, .. } => {
                if looks_like_export_sub(heading) {
                    return Err(md_err(
                        line_no,
                        format!(
                            "use '#### {heading}' for subsections inside '### fn(...)' under '## Functions'"
                        ),
                    ));
                }
                self.open_export_section(line_no, true)
            }
            Section::Export {
                idx, nested: false, ..
            } => self.enter_export_sub(idx, false, heading, line_no, "###"),
            _ => Err(md_err(
                line_no,
                "'###' heading must appear inside '## Functions' or a function '## ...' section",
            )),
        }
    }

    fn handle_h4(&mut self, heading: &str, line_no: usize) -> Result<(), SpecParseError> {
        match self.section {
            Section::Export {
                idx, nested: true, ..
            } => self.enter_export_sub(idx, true, heading, line_no, "####"),
            _ => Err(md_err(
                line_no,
                "'####' subsection must appear inside a '### fn(...)' section under '## Functions'",
            )),
        }
    }

    fn enter_export_sub(
        &mut self,
        idx: usize,
        nested: bool,
        heading: &str,
        line_no: usize,
        hashes: &str,
    ) -> Result<(), SpecParseError> {
        let sub = if heading.eq_ignore_ascii_case("contracts") {
            ExportSub::Contracts
        } else if heading.eq_ignore_ascii_case("examples") {
            ExportSub::Examples {
                schema: None,
                sep_seen: false,
            }
        } else if heading.eq_ignore_ascii_case("case")
            || heading.to_ascii_lowercase().starts_with("case:")
            || heading.to_ascii_lowercase().starts_with("case ")
        {
            let param_count = self.exports[idx].params.len();
            ExportSub::Case(Box::new(CaseBuilder::new(heading, line_no, param_count)))
        } else if heading.eq_ignore_ascii_case("state machine")
            || heading.eq_ignore_ascii_case("state diagram")
            || heading.eq_ignore_ascii_case("fsm")
        {
            ExportSub::StateMachine(Box::new(StateMachineBuilder::new(line_no)))
        } else if is_sequence_heading(heading) {
            ExportSub::Sequence(Box::new(SequenceBuilder::new(heading, line_no)))
        } else if heading.to_ascii_lowercase().starts_with("simulate") {
            ExportSub::Simulate(parse_simulate_heading(heading, line_no, &self.constants)?)
        } else if heading.to_ascii_lowercase().starts_with("fuzz") {
            ExportSub::Fuzz(parse_fuzz_heading(heading, line_no, &self.constants)?)
        } else {
            return Err(md_err(
                line_no,
                format!(
                    "unknown subsection '{hashes} {heading}'; expected '{hashes} Examples', '{hashes} Case', '{hashes} State Machine', '{hashes} Sequence', '{hashes} Simulate (...)', or '{hashes} Fuzz (...)'"
                ),
            ));
        };
        self.section = Section::Export { idx, nested, sub };
        Ok(())
    }

    fn handle_body_line(&mut self, line: &str, line_no: usize) -> Result<(), SpecParseError> {
        match &mut self.section {
            Section::Preamble
            | Section::Functions
            | Section::Topology
            | Section::Permissions
            | Section::Dependencies
            | Section::Limits => Ok(()),
            Section::Constants => {
                if let Some(bullet) = strip_bullet(line) {
                    parse_const_bullet(bullet, line_no, &mut self.constants)?;
                }
                Ok(())
            }
            Section::Sequence(sb) => {
                if let Some(bullet) = strip_bullet(line) {
                    sb.handle_bullet(bullet, line_no, &self.constants)?;
                }
                Ok(())
            }
            Section::Export { .. } => self.handle_export_body_line(line, line_no),
        }
    }

    fn handle_export_body_line(
        &mut self,
        line: &str,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        let Section::Export { idx, sub, .. } = &mut self.section else {
            return Ok(());
        };
        let exp = &mut self.exports[*idx];
        match sub {
            ExportSub::Contracts => {
                if let Some(bullet) = strip_bullet(line) {
                    parse_contract_bullet(bullet, line_no, exp)?;
                }
                Ok(())
            }
            ExportSub::Examples { schema, sep_seen } => {
                if strip_bullet(line).is_some() {
                    return Err(md_err(
                        line_no,
                        "unexpected bullet under '### Examples'; use a Markdown table '| col | returns |'",
                    ));
                }
                if line.starts_with('|') {
                    if let Some(tbl_schema) = schema.as_ref() {
                        if *sep_seen {
                            self.scenarios.push(parse_table_row(
                                line,
                                line_no,
                                exp,
                                tbl_schema,
                                &self.constants,
                            )?);
                        } else {
                            if !is_table_separator(line) {
                                return Err(md_err(
                                    line_no,
                                    "expected Markdown table separator row (| --- | ... |)",
                                ));
                            }
                            *sep_seen = true;
                        }
                    } else {
                        *schema = Some(parse_table_header(line, line_no, exp)?);
                    }
                }
                Ok(())
            }
            ExportSub::Case(cb) => {
                if let Some(bullet) = strip_bullet(line) {
                    cb.handle_bullet(bullet, line_no, exp, &self.constants)?;
                }
                Ok(())
            }
            ExportSub::StateMachine(sm) => {
                if let Some(bullet) = strip_bullet(line) {
                    sm.handle_bullet(bullet, line_no)?;
                }
                Ok(())
            }
            ExportSub::Sequence(sb) => {
                if let Some(bullet) = strip_bullet(line) {
                    sb.handle_bullet(bullet, line_no, &self.constants)?;
                }
                Ok(())
            }
            ExportSub::Simulate(sim_hdr) => {
                if let Some(bullet) = strip_bullet(line) {
                    let sim =
                        parse_simulate_bullet(bullet, line_no, *sim_hdr, exp, &self.constants)?;
                    self.scenarios.push(Scenario::Simulate(sim));
                }
                Ok(())
            }
            ExportSub::Fuzz(fuzz) => {
                if let Some(bullet) = strip_bullet(line) {
                    let prop: PropertyScenario =
                        parse_fuzz_bullet(bullet, line_no, fuzz, &exp.name)?;
                    self.scenarios.push(Scenario::Property(prop));
                }
                Ok(())
            }
        }
    }
}

pub(crate) fn is_valid_namespace(s: &str) -> bool {
    !s.is_empty() && s.split('/').all(is_valid_ident)
}

pub(crate) fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
