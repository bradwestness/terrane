//! Executable Markdown (`.trnspec.md`) specification parser.
//!
//! Renders cleanly on GitHub and in editors while parsing headings, capability rules,
//! resource limits, `Given` / `Returns` contracts, Markdown example tables, and `### Fuzz`
//! properties into the exact same canonical [`Spec`] AST used by `.trnspec`.

use crate::ast::{Budget, CapabilityPolicy, DepSpec, ExportSpec, PropertyScenario, Scenario, Spec};
use crate::markdown_cases::{CaseBuilder, parse_const_bullet, substitute_expr_consts};
use crate::markdown_helpers::{
    apply_limit_bullet, apply_permission_bullet, md_err, parse_contract_bullet, parse_dep_bullet,
    parse_export_heading,
};
use crate::markdown_mermaid::StateMachineBuilder;
use crate::markdown_scenarios::{
    FuzzHeader, TableSchema, is_table_separator, parse_fuzz_bullet, parse_fuzz_heading,
    parse_table_header, parse_table_row,
};
use crate::parser::SpecParseError;
use std::collections::{BTreeMap, BTreeSet};
use terrane_wasm::TypedVal;

#[derive(Debug, Clone)]
enum Section {
    Preamble,
    Permissions,
    Dependencies,
    Constants,
    Limits,
    Export { idx: usize, sub: ExportSub },
}

#[derive(Debug, Clone)]
enum ExportSub {
    Contracts,
    Examples {
        schema: Option<TableSchema>,
        sep_seen: bool,
    },
    Case(Box<CaseBuilder>),
    StateMachine(Box<StateMachineBuilder>),
    Fuzz(FuzzHeader),
}

struct MdParser {
    name: Option<String>,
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

/// Parses an Executable Markdown (`.trnspec.md`) specification into a [`Spec`].
pub fn parse_markdown_spec(input: &str) -> Result<Spec, SpecParseError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut parser = MdParser {
        name: None,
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
                parser.handle_fence_close(line_no)?;
            } else {
                fence_start_line = Some(line_no);
                let info = line.strip_prefix("```").unwrap_or("").trim();
                parser.handle_fence_open(info, line_no)?;
            }
            continue;
        }
        if fence_start_line.is_some() {
            parser.handle_fence_line(raw_line);
            continue;
        }
        if line.is_empty() {
            continue;
        }
        parser.process_line(line, line_no)?;
    }

    if let Some(open_line) = fence_start_line {
        return Err(md_err(open_line, "unclosed fenced code block '```'"));
    }
    parser.flush_active_case()?;
    parser.resolve_constants();

    let spec_name = parser
        .name
        .ok_or_else(|| md_err(1, "missing top-level '# <spec_name>' heading"))?;

    Ok(Spec {
        name: spec_name,
        version: "v1".to_owned(),
        capabilities: parser.capabilities,
        deps: parser.deps,
        constants: parser.constants,
        exports: parser.exports,
        budget: parser.budget,
        scenarios: parser.scenarios,
    })
}

impl MdParser {
    fn handle_fence_open(&mut self, info: &str, line_no: usize) -> Result<(), SpecParseError> {
        if let Section::Export { sub, .. } = &mut self.section {
            match sub {
                ExportSub::Case(cb) if cb.wants_fence() => cb.open_fence(),
                ExportSub::StateMachine(sm) => sm.open_fence(info, line_no)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn handle_fence_line(&mut self, raw_line: &str) {
        if let Section::Export { sub, .. } = &mut self.section {
            match sub {
                ExportSub::Case(cb) if cb.is_capturing_fence() => cb.push_fence_line(raw_line),
                ExportSub::StateMachine(sm) if sm.is_capturing_fence() => {
                    sm.push_fence_line(raw_line);
                }
                _ => {}
            }
        }
    }

    fn handle_fence_close(&mut self, line_no: usize) -> Result<(), SpecParseError> {
        if let Section::Export { sub, .. } = &mut self.section {
            match sub {
                ExportSub::Case(cb) if cb.is_capturing_fence() => return cb.close_fence(line_no),
                ExportSub::StateMachine(sm) if sm.is_capturing_fence() => {
                    return sm.close_fence(line_no);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn flush_active_case(&mut self) -> Result<(), SpecParseError> {
        let prev = std::mem::replace(&mut self.section, Section::Preamble);
        match prev {
            Section::Export {
                idx,
                sub: ExportSub::Case(cb),
            } => {
                let scenario = cb.finish(&self.exports[idx])?;
                self.scenarios.push(Scenario::TypedCall(scenario));
                self.section = Section::Export {
                    idx,
                    sub: ExportSub::Contracts,
                };
            }
            Section::Export {
                idx,
                sub: ExportSub::StateMachine(sm),
            } => {
                let scenario = sm.finish(&self.exports[idx])?;
                self.scenarios.push(Scenario::StateMachine(scenario));
                self.section = Section::Export {
                    idx,
                    sub: ExportSub::Contracts,
                };
            }
            other => self.section = other,
        }
        Ok(())
    }

    fn resolve_constants(&mut self) {
        if self.constants.is_empty() {
            return;
        }
        for exp in &mut self.exports {
            let mut shadowed: BTreeSet<String> =
                exp.params.iter().map(|p| p.name.clone()).collect();
            exp.requires = exp
                .requires
                .iter()
                .map(|e| substitute_expr_consts(e, &self.constants, &shadowed))
                .collect();
            shadowed.insert("result".to_owned());
            exp.ensures = exp
                .ensures
                .iter()
                .map(|e| substitute_expr_consts(e, &self.constants, &shadowed))
                .collect();
        }
        for sc in &mut self.scenarios {
            if let Scenario::Property(prop) = sc {
                let shadowed = BTreeSet::from([prop.var.clone()]);
                prop.args = prop
                    .args
                    .iter()
                    .map(|e| substitute_expr_consts(e, &self.constants, &shadowed))
                    .collect();
                prop.expected = substitute_expr_consts(&prop.expected, &self.constants, &shadowed);
            }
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
        } else {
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
                sub: ExportSub::Contracts,
            };
        }
        Ok(())
    }

    fn handle_h3(&mut self, heading: &str, line_no: usize) -> Result<(), SpecParseError> {
        let Section::Export { idx, .. } = self.section else {
            return Err(md_err(
                line_no,
                "'###' subsection must appear inside a function '## ...' section",
            ));
        };
        if heading.eq_ignore_ascii_case("examples") {
            self.section = Section::Export {
                idx,
                sub: ExportSub::Examples {
                    schema: None,
                    sep_seen: false,
                },
            };
            Ok(())
        } else if heading.eq_ignore_ascii_case("case")
            || heading.to_ascii_lowercase().starts_with("case:")
            || heading.to_ascii_lowercase().starts_with("case ")
        {
            let param_count = self.exports[idx].params.len();
            self.section = Section::Export {
                idx,
                sub: ExportSub::Case(Box::new(CaseBuilder::new(heading, line_no, param_count))),
            };
            Ok(())
        } else if heading.eq_ignore_ascii_case("state machine")
            || heading.eq_ignore_ascii_case("state diagram")
            || heading.eq_ignore_ascii_case("fsm")
        {
            self.section = Section::Export {
                idx,
                sub: ExportSub::StateMachine(Box::new(StateMachineBuilder::new(line_no))),
            };
            Ok(())
        } else if heading.to_ascii_lowercase().starts_with("fuzz") {
            let fuzz = parse_fuzz_heading(heading, line_no, &self.constants)?;
            self.section = Section::Export {
                idx,
                sub: ExportSub::Fuzz(fuzz),
            };
            Ok(())
        } else {
            Err(md_err(
                line_no,
                format!(
                    "unknown subsection '### {heading}'; expected '### Examples', '### Case', '### State Machine', or '### Fuzz (...)'"
                ),
            ))
        }
    }

    fn handle_body_line(&mut self, line: &str, line_no: usize) -> Result<(), SpecParseError> {
        match &mut self.section {
            Section::Preamble => Ok(()),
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
            Section::Export { .. } => self.handle_export_body_line(line, line_no),
        }
    }

    fn handle_export_body_line(
        &mut self,
        line: &str,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        let Section::Export { idx, sub } = &mut self.section else {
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

fn strip_bullet(line: &str) -> Option<&str> {
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .map(str::trim)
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
