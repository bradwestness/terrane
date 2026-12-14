//! Executable Markdown (`.trn.md`) specification parser.
//!
//! Renders cleanly on GitHub and in editors while parsing headings, capability rules,
//! resource limits, `Given` / `Returns` contracts, Markdown example tables, `### Case` blocks,
//! executable Mermaid diagrams (`stateDiagram-v2`, `sequenceDiagram`, `flowchart`),
//! `### Simulate` sweeps, and `### Fuzz` properties into the canonical [`Spec`] AST.

use crate::ast::{Budget, CapabilityPolicy, DepSpec, ExportSpec, PropertyScenario, Scenario, Spec};
use crate::markdown_cases::{CaseBuilder, parse_const_bullet, resolve_spec_constants};
use crate::markdown_helpers::{
    apply_limit_bullet, apply_permission_bullet, md_err, parse_contract_bullet,
    parse_export_heading,
};
use crate::markdown_mermaid::StateMachineBuilder;
use crate::markdown_scenarios::{
    is_table_separator, parse_fuzz_bullet, parse_fuzz_heading, parse_table_header, parse_table_row,
};
use crate::markdown_sequence::SequenceBuilder;
use crate::markdown_state::{
    ExportSub, Section, append_doc_line, is_sequence_heading, join_doc_lines,
    looks_like_export_sub, strip_bullet, trim_export_docs,
};
use crate::markdown_topology::{TopologyBuilder, parse_dep_bullet};
use crate::parser::SpecParseError;
use crate::simulate::{parse_simulate_bullet, parse_simulate_heading};
use std::collections::{BTreeMap, BTreeSet};
use terrane_wasm::TypedVal;

struct MdParser {
    name: Option<String>,
    doc_lines: Vec<String>,
    capabilities: CapabilityPolicy,
    has_only_permission: bool,
    seen_sections: BTreeSet<&'static str>,
    deps: Vec<DepSpec>,
    seen_deps: BTreeSet<String>,
    constants: BTreeMap<String, TypedVal>,
    budget: Budget,
    seen_budget_fields: BTreeSet<&'static str>,
    exports: Vec<ExportSpec>,
    seen_exports: BTreeSet<String>,
    scenarios: Vec<Scenario>,
    section: Section,
}

/// Parses an Executable Markdown (`.trn.md`) specification into a [`Spec`].
pub fn parse_markdown_spec(input: &str) -> Result<Spec, SpecParseError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut parser = MdParser {
        name: None,
        doc_lines: Vec::new(),
        capabilities: CapabilityPolicy::default(),
        has_only_permission: false,
        seen_sections: BTreeSet::new(),
        deps: Vec::new(),
        seen_deps: BTreeSet::new(),
        constants: BTreeMap::new(),
        budget: Budget::default(),
        seen_budget_fields: BTreeSet::new(),
        exports: Vec::new(),
        seen_exports: BTreeSet::new(),
        scenarios: Vec::new(),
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
            parser.note_blank_line();
            continue;
        }
        parser.process_line(line, line_no)?;
    }

    if let Some(open_line) = fence_start_line {
        return Err(md_err(open_line, "unclosed fenced code block '```'"));
    }
    parser.flush_active_case()?;
    trim_export_docs(&mut parser.exports);
    resolve_spec_constants(
        &parser.constants,
        &mut parser.exports,
        &mut parser.scenarios,
    );

    let spec_name = parser
        .name
        .ok_or_else(|| md_err(1, "missing top-level '# <spec_name>' heading"))?;

    Ok(Spec {
        name: spec_name,
        version: "v1".to_owned(),
        doc: join_doc_lines(&parser.doc_lines),
        capabilities: parser.capabilities,
        deps: parser.deps,
        constants: parser.constants,
        exports: parser.exports,
        budget: parser.budget,
        scenarios: parser.scenarios,
    })
}

impl MdParser {
    fn flush_active_case(&mut self) -> Result<(), SpecParseError> {
        let prev = std::mem::replace(&mut self.section, Section::Preamble);
        self.section = prev.flush_pending(&self.exports, &mut self.scenarios)?;
        Ok(())
    }

    fn note_blank_line(&mut self) {
        match &mut self.section {
            Section::Preamble if self.name.is_some() && !self.doc_lines.is_empty() => {
                if self.doc_lines.last().is_some_and(|l| !l.is_empty()) {
                    self.doc_lines.push(String::new());
                }
            }
            Section::Export {
                idx,
                sub: ExportSub::Contracts,
                ..
            } => {
                if let Some(doc) = self.exports[*idx].doc.as_mut()
                    && !doc.is_empty()
                    && !doc.ends_with('\n')
                {
                    doc.push('\n');
                }
            }
            _ => {}
        }
    }

    fn process_line(&mut self, line: &str, line_no: usize) -> Result<(), SpecParseError> {
        if let Some(title) = line.strip_prefix("# ") {
            self.flush_active_case()?;
            return self.handle_h1(title, line_no);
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

    fn handle_h1(&mut self, title: &str, line_no: usize) -> Result<(), SpecParseError> {
        if self.name.is_some() {
            return Err(md_err(line_no, "duplicate top-level '# <spec>' heading"));
        }
        let spec_name = title.trim().trim_matches('`');
        if !is_valid_namespace(spec_name) {
            return Err(md_err(
                line_no,
                format!("invalid spec namespace '{spec_name}' in '# ...' heading"),
            ));
        }
        self.name = Some(spec_name.to_owned());
        self.section = Section::Preamble;
        Ok(())
    }

    fn handle_h2(&mut self, heading: &str, line_no: usize) -> Result<(), SpecParseError> {
        if heading.eq_ignore_ascii_case("permissions")
            || heading.eq_ignore_ascii_case("capabilities")
        {
            if !self.seen_sections.insert("permissions") {
                return Err(md_err(line_no, "duplicate '## Permissions' section"));
            }
            self.section = Section::Permissions;
        } else if heading.eq_ignore_ascii_case("dependencies")
            || heading.eq_ignore_ascii_case("plates")
        {
            if !self.seen_sections.insert("dependencies") {
                return Err(md_err(line_no, "duplicate '## Dependencies' section"));
            }
            self.section = Section::Dependencies;
        } else if heading.eq_ignore_ascii_case("constants")
            || heading.eq_ignore_ascii_case("consts")
        {
            if !self.seen_sections.insert("constants") {
                return Err(md_err(line_no, "duplicate '## Constants' section"));
            }
            self.section = Section::Constants;
        } else if heading.eq_ignore_ascii_case("limits")
            || heading.eq_ignore_ascii_case("budget")
            || heading.eq_ignore_ascii_case("budgets")
        {
            if !self.seen_sections.insert("limits") {
                return Err(md_err(line_no, "duplicate '## Limits' section"));
            }
            self.section = Section::Limits;
        } else if heading.eq_ignore_ascii_case("functions")
            || heading.eq_ignore_ascii_case("exports")
        {
            if !self.seen_sections.insert("functions") {
                return Err(md_err(line_no, "duplicate '## Functions' section"));
            }
            self.section = Section::Functions;
        } else if heading.eq_ignore_ascii_case("topology") {
            if !self.seen_sections.insert("topology") {
                return Err(md_err(line_no, "duplicate '## Topology' section"));
            }
            self.section = Section::Topology(Box::new(TopologyBuilder::new(line_no)));
        } else if is_sequence_heading(heading) {
            self.section = Section::Sequence(Box::new(SequenceBuilder::new(heading, line_no)));
        } else {
            self.open_export_section(heading, line_no, false)?;
        }
        Ok(())
    }

    fn open_export_section(
        &mut self,
        heading: &str,
        line_no: usize,
        nested: bool,
    ) -> Result<(), SpecParseError> {
        let exp = parse_export_heading(heading, line_no)?;
        if !self.seen_exports.insert(exp.name.clone()) {
            return Err(md_err(
                line_no,
                format!("duplicate exported function '{}'", exp.name),
            ));
        }
        let idx = self.exports.len();
        self.exports.push(exp);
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
                self.open_export_section(heading, line_no, true)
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
            Section::Preamble => {
                if self.name.is_some() {
                    self.doc_lines.push(line.to_owned());
                }
                Ok(())
            }
            Section::Functions | Section::Topology(_) => Ok(()),
            Section::Permissions => {
                if let Some(bullet) = strip_bullet(line) {
                    apply_permission_bullet(
                        bullet,
                        line_no,
                        &mut self.capabilities,
                        &mut self.has_only_permission,
                    )?;
                }
                Ok(())
            }
            Section::Dependencies => {
                if let Some(bullet) = strip_bullet(line) {
                    let dep = parse_dep_bullet(bullet, line_no)?;
                    if !self.seen_deps.insert(dep.plate.clone()) {
                        return Err(md_err(
                            line_no,
                            format!("duplicate dependency on plate '{}'", dep.plate),
                        ));
                    }
                    self.deps.push(dep);
                }
                Ok(())
            }
            Section::Constants => {
                if let Some(bullet) = strip_bullet(line) {
                    parse_const_bullet(bullet, line_no, &mut self.constants)?;
                }
                Ok(())
            }
            Section::Limits => {
                if let Some(bullet) = strip_bullet(line) {
                    apply_limit_bullet(
                        bullet,
                        line_no,
                        &mut self.budget,
                        &mut self.seen_budget_fields,
                    )?;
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
                } else {
                    append_doc_line(&mut exp.doc, line);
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
