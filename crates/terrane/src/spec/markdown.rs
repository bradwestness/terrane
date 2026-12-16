//! Single-pass Executable Markdown (`.trn.md`) specification hydrator.
//!
//! All structural Markdown scanning (headings, fences, permissions, limits, dependencies,
//! constants, contracts, example tables, `Case` bullets/fences, Mermaid `stateDiagram-v2` /
//! `flowchart` / `sequenceDiagram`, `Simulate`, `Fuzz`, and `Property`) runs exclusively in
//! Terrane's self-hosted `compiler/bootstrap/spec_parser.wasm`. This module hydrates the
//! emitted flat record stream into the canonical [`Spec`] AST.

use crate::spec::ast::{
    Budget, CapabilityPolicy, DepSpec, ExpectFailure, ExportSpec, ParamSpec, RouteSpec, Scenario,
    Spec, SpecParseError, TopologyDiagram, TopologyEdge, TypeInvariant,
};
use crate::spec::markdown_cases::{CaseBuilder, parse_const_entry, resolve_spec_constants};
use crate::spec::markdown_helpers::{
    StateMachineBuilder, hydrate_sequences, md_err, parse_contract_bullet, parse_inline_expr,
    parse_md_type, parse_table_header, parse_table_row,
};
use crate::spec::policy::mask_to_effects;
use crate::spec::property_parse::{PropertyHeader, parse_property_bullet, parse_property_heading};
use crate::spec::simulate::{SimulateHeader, parse_simulate_bullet, parse_simulate_heading};
use crate::wasm::{
    SelfHostSpecOutput, SelfHostSpecRecord, SelfHostTableCol, TypedVal,
    parse_markdown_spec_self_hosted,
};
use std::collections::{BTreeMap, BTreeSet};

enum PendingBlock {
    None,
    Case {
        exp_idx: usize,
        builder: Box<CaseBuilder>,
    },
    StateMachine {
        exp_idx: usize,
        builder: Box<StateMachineBuilder>,
    },
}

struct Hydrator<'a> {
    parsed: &'a SelfHostSpecOutput,
    constants: BTreeMap<String, TypedVal>,
    invariants: Vec<TypeInvariant>,
    exports: Vec<ExportSpec>,
    scenarios: Vec<Scenario>,
    saw_topology: bool,
    is_test_spec: bool,
    expect_stage: Option<(String, usize)>,
    expect_contains: Option<(String, usize)>,
    routes: Vec<RouteSpec>,
    active_table: Option<(usize, Vec<SelfHostTableCol>)>,
    active_sim: Option<(usize, SimulateHeader)>,
    active_fuzz: Option<(usize, PropertyHeader)>,
    pending: PendingBlock,
}

/// Parses an Executable Markdown (`.trn.md`) specification into a [`Spec`].
pub fn parse_markdown_spec(input: &str) -> Result<Spec, SpecParseError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let parsed = parse_markdown_spec_self_hosted(input)
        .map_err(|e| md_err(1, format!("self-hosted spec_parser.wasm failed: {e}")))?
        .map_err(|e| md_err(e.line.max(1), e.describe()))?;

    let (deps, exports) = hydrate_header(&parsed)?;
    let mut h = Hydrator {
        parsed: &parsed,
        constants: BTreeMap::new(),
        invariants: Vec::new(),
        exports,
        scenarios: Vec::new(),
        saw_topology: false,
        is_test_spec: false,
        expect_stage: None,
        expect_contains: None,
        routes: Vec::new(),
        active_table: None,
        active_sim: None,
        active_fuzz: None,
        pending: PendingBlock::None,
    };

    for rec in &parsed.records {
        h.apply_record(rec)?;
    }
    h.flush_pending()?;

    let Hydrator {
        constants,
        mut invariants,
        mut exports,
        mut scenarios,
        saw_topology,
        is_test_spec,
        expect_stage,
        expect_contains,
        routes,
        ..
    } = h;

    let expect_failure = match (expect_stage, expect_contains) {
        (Some((stage, _)), contains) => Some(ExpectFailure {
            stage,
            contains: contains.map(|(c, _)| c),
        }),
        (None, Some((_, line))) => {
            return Err(md_err(
                line,
                "## Expect Failure requires a '- Stage: <stage>' bullet",
            ));
        }
        (None, None) => None,
    };

    if saw_topology || !parsed.topology_edges.is_empty() {
        let edges = parsed
            .topology_edges
            .iter()
            .map(|e| TopologyEdge {
                from: e.from.clone(),
                to: e.to.clone(),
                allow: e.allow_mask.map(mask_to_effects),
            })
            .collect();
        scenarios.push(Scenario::Topology(TopologyDiagram { edges }));
    }
    hydrate_sequences(&parsed.sequence_scenarios, &constants, &mut scenarios)?;
    resolve_spec_constants(&constants, &mut invariants, &mut exports, &mut scenarios);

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
        constants,
        invariants,
        exports,
        budget: Budget {
            max_wasm_bytes: parsed.max_wasm_bytes,
            max_arena_bytes: parsed.max_arena_bytes,
            max_fuel: parsed.max_fuel,
            smt_mode: parsed.smt_mode_explicit.then_some(parsed.smt_mode),
        },
        scenarios,
        is_test_spec,
        expect_failure,
        routes,
    })
}

impl Hydrator<'_> {
    fn flush_pending(&mut self) -> Result<(), SpecParseError> {
        match std::mem::replace(&mut self.pending, PendingBlock::None) {
            PendingBlock::None => Ok(()),
            PendingBlock::Case { exp_idx, builder } => {
                self.scenarios
                    .push(Scenario::TypedCall(builder.finish(&self.exports[exp_idx])?));
                Ok(())
            }
            PendingBlock::StateMachine { exp_idx, builder } => {
                self.scenarios.push(Scenario::StateMachine(
                    builder.finish(&self.exports[exp_idx], &self.parsed.exports[exp_idx])?,
                ));
                Ok(())
            }
        }
    }

    fn apply_record(&mut self, rec: &SelfHostSpecRecord) -> Result<(), SpecParseError> {
        match rec {
            SelfHostSpecRecord::CaseBullet {
                exp_idx,
                bullet,
                line,
            } => {
                if let PendingBlock::Case { builder, .. } = &mut self.pending {
                    builder.handle_bullet(
                        bullet,
                        *line,
                        &self.exports[*exp_idx],
                        &self.constants,
                    )?;
                }
                return Ok(());
            }
            SelfHostSpecRecord::CaseFence { raw_body, line, .. } => {
                if let PendingBlock::Case { builder, .. } = &mut self.pending {
                    builder.apply_fence(raw_body, *line)?;
                }
                return Ok(());
            }
            SelfHostSpecRecord::StateMachineBullet { bullet, line, .. } => {
                if let PendingBlock::StateMachine { builder, .. } = &mut self.pending {
                    builder.handle_bullet(bullet, *line)?;
                }
                return Ok(());
            }
            SelfHostSpecRecord::StateMachineFence { .. } => {
                if let PendingBlock::StateMachine { builder, .. } = &mut self.pending {
                    builder.mark_diagram();
                }
                return Ok(());
            }
            _ => self.flush_pending()?,
        }
        self.apply_top_record(rec)
    }

    fn apply_top_record(&mut self, rec: &SelfHostSpecRecord) -> Result<(), SpecParseError> {
        match rec {
            SelfHostSpecRecord::Const { name, value, line } => {
                parse_const_entry(name, value, *line, &mut self.constants)
            }
            SelfHostSpecRecord::Invariant {
                type_name,
                expr,
                line,
            } => {
                self.invariants.push(TypeInvariant {
                    type_name: type_name.clone(),
                    expr: parse_inline_expr(expr, *line)?,
                });
                Ok(())
            }
            SelfHostSpecRecord::Contract {
                exp_idx,
                bullet,
                line,
            } => parse_contract_bullet(bullet, *line, &mut self.exports[*exp_idx]),
            SelfHostSpecRecord::ExampleHeader { exp_idx, row, line } => {
                let schema = parse_table_header(row, *line, &self.exports[*exp_idx])?;
                self.active_table = Some((*exp_idx, schema));
                Ok(())
            }
            SelfHostSpecRecord::ExampleRow { exp_idx, row, line } => {
                if let Some((tbl_exp, schema)) = &self.active_table
                    && *tbl_exp == *exp_idx
                {
                    let sc = parse_table_row(
                        row,
                        *line,
                        &self.exports[*exp_idx],
                        schema,
                        &self.constants,
                    )?;
                    self.scenarios.push(sc);
                }
                Ok(())
            }
            SelfHostSpecRecord::TopologyStart => {
                self.saw_topology = true;
                Ok(())
            }
            SelfHostSpecRecord::TestsSection => {
                self.is_test_spec = true;
                Ok(())
            }
            SelfHostSpecRecord::Route {
                method,
                path,
                handler,
            } => {
                self.routes.push(RouteSpec {
                    method: method.clone(),
                    path: path.clone(),
                    handler: handler.clone(),
                });
                Ok(())
            }
            SelfHostSpecRecord::ExpectFailure {
                is_contains,
                value,
                line,
            } => {
                if *is_contains {
                    self.expect_contains = Some((value.clone(), *line));
                } else {
                    let stage = value.to_ascii_lowercase();
                    if !matches!(
                        stage.as_str(),
                        "check"
                            | "capabilities"
                            | "dependencies"
                            | "proof"
                            | "budget"
                            | "scenario"
                            | "export"
                            | "exports"
                            | "routes"
                    ) {
                        return Err(md_err(
                            *line,
                            format!(
                                "invalid Expect Failure stage '{value}' (expected check, capabilities, dependencies, proof, budget, scenario, exports, or routes)"
                            ),
                        ));
                    }
                    self.expect_stage = Some((stage, *line));
                }
                Ok(())
            }
            _ => self.apply_scenario_record(rec),
        }
    }

    fn apply_scenario_record(&mut self, rec: &SelfHostSpecRecord) -> Result<(), SpecParseError> {
        match rec {
            SelfHostSpecRecord::CaseStart {
                exp_idx,
                label,
                line,
            } => {
                let param_count = self.exports[*exp_idx].params.len();
                self.pending = PendingBlock::Case {
                    exp_idx: *exp_idx,
                    builder: Box::new(CaseBuilder::from_label(label.clone(), *line, param_count)),
                };
                Ok(())
            }
            SelfHostSpecRecord::StateMachineStart { exp_idx, line } => {
                self.pending = PendingBlock::StateMachine {
                    exp_idx: *exp_idx,
                    builder: Box::new(StateMachineBuilder::new(*line)),
                };
                Ok(())
            }
            SelfHostSpecRecord::SimulateHeader {
                exp_idx,
                heading,
                line,
            } => {
                let hdr = parse_simulate_heading(heading, *line, &self.constants)?;
                self.active_sim = Some((*exp_idx, hdr));
                Ok(())
            }
            SelfHostSpecRecord::SimulateBullet {
                exp_idx,
                bullet,
                line,
            } => {
                if let Some((sim_exp, hdr)) = self.active_sim
                    && sim_exp == *exp_idx
                {
                    let sim = parse_simulate_bullet(
                        bullet,
                        *line,
                        hdr,
                        &self.exports[*exp_idx],
                        &self.constants,
                    )?;
                    self.scenarios.push(Scenario::Simulate(sim));
                }
                Ok(())
            }
            SelfHostSpecRecord::FuzzHeader {
                exp_idx,
                heading,
                line,
            } => {
                let hdr = parse_property_heading(heading, *line, &self.constants)?;
                self.active_fuzz = Some((*exp_idx, hdr));
                Ok(())
            }
            SelfHostSpecRecord::FuzzBullet {
                exp_idx,
                bullet,
                line,
            } => {
                if let Some((f_exp, hdr)) = &self.active_fuzz
                    && *f_exp == *exp_idx
                {
                    let sc =
                        parse_property_bullet(bullet, *line, hdr, &self.exports[*exp_idx].name)?;
                    self.scenarios.push(sc);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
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
