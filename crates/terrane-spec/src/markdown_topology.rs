//! Executable Mermaid `flowchart` parser for `.trn.md` `## Topology` sections.

use crate::ast::{TopologyDiagram, TopologyEdge};
use crate::markdown::{is_valid_ident, is_valid_namespace};
use crate::markdown_helpers::md_err;
use crate::parser::SpecParseError;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::Effect;

#[derive(Debug, Clone)]
pub(crate) struct TopologyBuilder {
    start_line: usize,
    has_diagram: bool,
    in_fence: bool,
    fence_start_line: usize,
    fence_lines: Vec<String>,
    edges: Vec<TopologyEdge>,
}

impl TopologyBuilder {
    pub(crate) const fn new(start_line: usize) -> Self {
        Self {
            start_line,
            has_diagram: false,
            in_fence: false,
            fence_start_line: start_line,
            fence_lines: Vec::new(),
            edges: Vec::new(),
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
                format!("'## Topology' requires a ```mermaid fenced block, got '```{lang}'"),
            ));
        }
        if self.has_diagram {
            return Err(md_err(
                line_no,
                "duplicate ```mermaid block inside '## Topology'",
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
        self.edges = parse_flowchart_diagram(&lines, self.fence_start_line, line_no)?;
        self.has_diagram = true;
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<TopologyDiagram, SpecParseError> {
        if !self.has_diagram {
            return Err(md_err(
                self.start_line,
                "'## Topology' is missing a ```mermaid flowchart block",
            ));
        }
        Ok(TopologyDiagram { edges: self.edges })
    }
}

fn parse_flowchart_diagram(
    lines: &[String],
    fence_start_line: usize,
    close_line: usize,
) -> Result<Vec<TopologyEdge>, SpecParseError> {
    let mut header_seen = false;
    let mut labels: BTreeMap<String, String> = BTreeMap::new();
    let mut edges: Vec<TopologyEdge> = Vec::new();

    for (idx, raw) in lines.iter().enumerate() {
        let line_no = fence_start_line + 1 + idx;
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if !header_seen {
            let mut toks = line.split_whitespace();
            let kw = toks.next().unwrap_or("");
            let dir = toks.next().unwrap_or("");
            let valid_dir = matches!(dir, "LR" | "RL" | "TB" | "TD" | "BT");
            if (kw == "flowchart" || kw == "graph") && valid_dir && toks.next().is_none() {
                header_seen = true;
                continue;
            }
            return Err(md_err(
                line_no,
                format!(
                    "'## Topology' Mermaid block must start with 'flowchart LR|TB|TD|RL|BT', got '{line}'"
                ),
            ));
        }
        if let Some((lhs, rest)) = line.split_once("-->") {
            let from = parse_node_ref(lhs.trim(), &mut labels, line_no)?;
            let (allow, rhs) = if let Some(after_bar) = rest.trim().strip_prefix('|') {
                let Some((cap_str, target_str)) = after_bar.split_once('|') else {
                    return Err(md_err(
                        line_no,
                        format!("unclosed '|...|' edge label in '{line}'"),
                    ));
                };
                (Some(parse_edge_caps(cap_str, line_no)?), target_str.trim())
            } else {
                (None, rest.trim())
            };
            let to = parse_node_ref(rhs, &mut labels, line_no)?;
            edges.push(TopologyEdge { from, to, allow });
        } else {
            let _ = parse_node_ref(line, &mut labels, line_no)?;
        }
    }

    if !header_seen {
        return Err(md_err(
            close_line,
            "empty ```mermaid block under '## Topology'; expected 'flowchart LR'",
        ));
    }
    Ok(edges)
}

fn parse_node_ref(
    raw: &str,
    labels: &mut BTreeMap<String, String>,
    line_no: usize,
) -> Result<String, SpecParseError> {
    if let Some((id_part, bracket_rest)) = raw.split_once('[') {
        let id = id_part.trim();
        let Some(inner) = bracket_rest.strip_suffix(']') else {
            return Err(md_err(line_no, format!("unclosed '[' in node '{raw}'")));
        };
        let label = inner.trim().trim_matches('"').trim_matches('`').trim();
        if !is_valid_ident(id) || !is_valid_namespace(label) {
            return Err(md_err(
                line_no,
                format!("invalid flowchart node '{raw}' (expected id[\"namespace\"])"),
            ));
        }
        labels.insert(id.to_owned(), label.to_owned());
        return Ok(label.to_owned());
    }
    let clean = raw.trim().trim_matches('"').trim_matches('`');
    if let Some(mapped) = labels.get(clean) {
        return Ok(mapped.clone());
    }
    if !is_valid_namespace(clean) {
        return Err(md_err(
            line_no,
            format!("invalid flowchart node identifier '{clean}'"),
        ));
    }
    Ok(clean.to_owned())
}

fn parse_edge_caps(raw: &str, line_no: usize) -> Result<BTreeSet<Effect>, SpecParseError> {
    let trimmed = raw.trim().trim_matches('`');
    if trimmed.eq_ignore_ascii_case("none") {
        return Ok(BTreeSet::new());
    }
    let mut set = BTreeSet::new();
    for tok in trimmed.split(',') {
        let name = tok.trim().trim_matches('`');
        if name.is_empty() {
            continue;
        }
        let eff = match name.to_ascii_lowercase().as_str() {
            "alloc" | "memory" => Effect::Alloc,
            "io" | "i/o" => Effect::Io,
            "clock" => Effect::Clock,
            "rng" | "random" => Effect::Rng,
            "async" => Effect::Async,
            _ => {
                return Err(md_err(
                    line_no,
                    format!("unknown capability '{name}' on flowchart edge"),
                ));
            }
        };
        set.insert(eff);
    }
    Ok(set)
}
