//! Executable Markdown (`.trnspec.md`) specification parser.
//!
//! Renders cleanly on GitHub and in editors while parsing headings, capability rules,
//! resource limits, `Given` / `Returns` contracts, Markdown example tables, and `### Fuzz`
//! properties into the exact same canonical [`Spec`] AST used by `.trnspec`.

use crate::ast::{Budget, CapabilityPolicy, DepSpec, ExportSpec, PropertyScenario, Scenario, Spec};
use crate::markdown_helpers::{
    apply_limit_bullet, apply_permission_bullet, md_err, parse_contract_bullet, parse_dep_bullet,
    parse_export_heading,
};
use crate::markdown_scenarios::{
    FuzzHeader, TableSchema, parse_fuzz_bullet, parse_fuzz_heading, parse_table_header,
    parse_table_row,
};
use crate::parser::SpecParseError;
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
enum Section {
    Preamble,
    Permissions,
    Dependencies,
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
    Fuzz(FuzzHeader),
}

struct MdParser {
    name: Option<String>,
    capabilities: CapabilityPolicy,
    has_only_permission: bool,
    seen_sections: BTreeSet<&'static str>,
    deps: Vec<DepSpec>,
    seen_deps: BTreeSet<String>,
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
            fence_start_line = if fence_start_line.is_some() {
                None
            } else {
                Some(line_no)
            };
            continue;
        }
        if fence_start_line.is_some() || line.is_empty() {
            continue;
        }
        parser.process_line(line, line_no)?;
    }

    if let Some(open_line) = fence_start_line {
        return Err(md_err(open_line, "unclosed fenced code block '```'"));
    }

    let spec_name = parser
        .name
        .ok_or_else(|| md_err(1, "missing top-level '# <spec_name>' heading"))?;

    Ok(Spec {
        name: spec_name,
        version: "v1".to_owned(),
        capabilities: parser.capabilities,
        deps: parser.deps,
        exports: parser.exports,
        budget: parser.budget,
        scenarios: parser.scenarios,
    })
}

impl MdParser {
    fn process_line(&mut self, line: &str, line_no: usize) -> Result<(), SpecParseError> {
        if let Some(title) = line.strip_prefix("# ") {
            return self.handle_h1(title, line_no);
        }
        if let Some(h2) = line.strip_prefix("## ") {
            return self.handle_h2(h2.trim(), line_no);
        }
        if let Some(h3) = line.strip_prefix("### ") {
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
        } else if heading.to_ascii_lowercase().starts_with("fuzz") {
            let fuzz = parse_fuzz_heading(heading, line_no)?;
            self.section = Section::Export {
                idx,
                sub: ExportSub::Fuzz(fuzz),
            };
            Ok(())
        } else {
            Err(md_err(
                line_no,
                format!(
                    "unknown subsection '### {heading}'; expected '### Examples' or '### Fuzz (...)'"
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
            Section::Export { idx, sub } => {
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
                                    self.scenarios
                                        .push(parse_table_row(line, line_no, exp, tbl_schema)?);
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
    }
}

fn strip_bullet(line: &str) -> Option<&str> {
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .map(str::trim)
}

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim().trim_matches('|');
    !trimmed.is_empty()
        && trimmed.split('|').all(|cell| {
            let c = cell.trim();
            !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':')
        })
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
