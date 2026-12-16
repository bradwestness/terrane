//! Flat 6-word record decoder for `compiler/spec_parser.wasm` output buffers.

use crate::wasm::runtime::RuntimeError;
use crate::wasm::self_host_spec::{
    HEADER_LEN, RECORD_STRIDE, SelfHostEntrypoint, SelfHostMermaidTransition,
    SelfHostSequenceScenario, SelfHostSequenceStep, SelfHostSpecDep, SelfHostSpecExport,
    SelfHostSpecParam, SelfHostSpecRecord, SelfHostTopologyEdge, join_doc_lines, slice_str,
};
use std::collections::BTreeMap;

const REC_EXPORT: i64 = 1;
const REC_PARAM: i64 = 2;
const REC_CONTRACT: i64 = 3;
const REC_DEP: i64 = 4;
const REC_CONST: i64 = 5;
const REC_INCLUDE: i64 = 6;
const REC_EXAMPLE_ROW: i64 = 7;
const REC_CASE: i64 = 8;
const REC_FUZZ: i64 = 9;
const REC_SIMULATE: i64 = 10;
const REC_MERMAID_EDGE: i64 = 11;
const REC_MERMAID_TO: i64 = 12;
const REC_DOC: i64 = 13;
const REC_TOPO_ALIAS: i64 = 14;
const REC_TOPO_EDGE: i64 = 15;
const REC_SEQ_START: i64 = 16;
const REC_SEQ_SEED: i64 = 17;
const REC_SEQ_CALL: i64 = 18;
const REC_SEQ_RESP: i64 = 19;
const REC_SEQ_NOTE: i64 = 20;
const REC_EXAMPLE_HDR: i64 = 21;
const REC_CASE_BULLET: i64 = 22;
const REC_CASE_FENCE: i64 = 23;
const REC_SM_START: i64 = 24;
const REC_SM_BULLET: i64 = 25;
const REC_SM_FENCE: i64 = 26;
const REC_SIM_HDR: i64 = 27;
const REC_FUZZ_HDR: i64 = 28;
const REC_TOPO_START: i64 = 29;
const REC_ENTRYPOINT: i64 = 30;
const REC_INVARIANT: i64 = 31;
const REC_EXPECT_FAIL: i64 = 32;
const REC_TESTS_SEC: i64 = 33;
const REC_ROUTE: i64 = 34;
const REC_INTERFACE_SEC: i64 = 35;
const REC_BINDING: i64 = 36;
const REC_SCENARIO: i64 = 37;
const REC_SCENARIO_BULLET: i64 = 38;
const ROUTE_METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

pub(crate) struct DecodedRecords {
    pub(crate) module_doc: Option<String>,
    pub(crate) deps: Vec<SelfHostSpecDep>,
    pub(crate) includes: Vec<String>,
    pub(crate) entrypoint: Option<SelfHostEntrypoint>,
    pub(crate) constants: Vec<String>,
    pub(crate) exports: Vec<SelfHostSpecExport>,
    pub(crate) mermaid_transitions: Vec<SelfHostMermaidTransition>,
    pub(crate) topology_edges: Vec<SelfHostTopologyEdge>,
    pub(crate) sequence_scenarios: Vec<SelfHostSequenceScenario>,
    pub(crate) records: Vec<SelfHostSpecRecord>,
}

#[derive(Default)]
struct RecordAcc {
    module_doc_lines: Vec<String>,
    export_doc_lines: Vec<Vec<String>>,
    deps: Vec<SelfHostSpecDep>,
    includes: Vec<String>,
    entrypoint: Option<SelfHostEntrypoint>,
    constants: Vec<String>,
    exports: Vec<SelfHostSpecExport>,
    pending_params: Vec<SelfHostSpecParam>,
    mermaid_transitions: Vec<SelfHostMermaidTransition>,
    pending_mm_from: Option<(usize, String)>,
    topo_aliases: BTreeMap<String, String>,
    topology_edges: Vec<SelfHostTopologyEdge>,
    sequence_scenarios: Vec<SelfHostSequenceScenario>,
    records: Vec<SelfHostSpecRecord>,
}

impl RecordAcc {
    fn push_mermaid_edge(&mut self, src: &str, w: [i64; 4]) -> Result<(), RuntimeError> {
        let Ok(ei) = usize::try_from(w[0]) else {
            return Ok(());
        };
        let node = slice_str(src, w[2], w[3])?;
        match w[1] {
            0 => {
                if let Some(exp) = self.exports.get_mut(ei)
                    && !exp.mermaid_initial_states.contains(&node)
                {
                    exp.mermaid_initial_states.push(node);
                }
            }
            1 => {
                if let Some(exp) = self.exports.get_mut(ei)
                    && !exp.mermaid_terminal_states.contains(&node)
                {
                    exp.mermaid_terminal_states.push(node);
                }
            }
            2 => self.pending_mm_from = Some((ei, node)),
            _ => {}
        }
        Ok(())
    }

    fn push_mermaid_to(&mut self, src: &str, w: [i64; 4]) -> Result<(), RuntimeError> {
        if let Some((ei, from)) = self.pending_mm_from.take() {
            let tr = SelfHostMermaidTransition {
                from,
                to: slice_str(src, w[0], w[1])?,
                event: slice_str(src, w[2], w[3])?,
            };
            if let Some(exp) = self.exports.get_mut(ei) {
                exp.mermaid_transitions.push(tr.clone());
            }
            self.mermaid_transitions.push(tr);
        }
        Ok(())
    }

    fn push_topo_edge(&mut self, src: &str, w: [i64; 5]) -> Result<(), RuntimeError> {
        let raw_from = slice_str(src, w[0], w[1])?;
        let raw_to = slice_str(src, w[2], w[3])?;
        let from = self
            .topo_aliases
            .get(&raw_from)
            .cloned()
            .unwrap_or(raw_from);
        let to = self.topo_aliases.get(&raw_to).cloned().unwrap_or(raw_to);
        let allow_mask = (w[4] >= 0).then(|| u16::try_from(w[4]).ok()).flatten();
        self.topology_edges.push(SelfHostTopologyEdge {
            from,
            to,
            allow_mask,
        });
        Ok(())
    }

    fn push_seq_record(&mut self, src: &str, kind: i64, w: [i64; 5]) -> Result<(), RuntimeError> {
        let line = usize::try_from(w[2]).unwrap_or(1).max(1);
        match kind {
            REC_SEQ_START => {
                let label = (w[1] > w[0])
                    .then(|| slice_str(src, w[0], w[1]))
                    .transpose()?;
                self.sequence_scenarios.push(SelfHostSequenceScenario {
                    label,
                    seed_raw: None,
                    steps: Vec::new(),
                });
            }
            REC_SEQ_SEED => {
                if let Some(seq) = self.sequence_scenarios.last_mut() {
                    seq.seed_raw = Some((slice_str(src, w[0], w[1])?, line));
                }
            }
            REC_SEQ_CALL => {
                if let Some(seq) = self.sequence_scenarios.last_mut() {
                    let call_line = usize::try_from(w[4]).unwrap_or(1).max(1);
                    seq.steps.push(SelfHostSequenceStep {
                        callee: slice_str(src, w[0], w[1])?,
                        args_raw: slice_str(src, w[2], w[3])?,
                        expected_return_raw: None,
                        expected_stdout_raw: None,
                        line_no: call_line,
                    });
                }
            }
            REC_SEQ_RESP => {
                if let Some(step) = self
                    .sequence_scenarios
                    .last_mut()
                    .and_then(|s| s.steps.last_mut())
                    && w[1] > w[0]
                {
                    step.expected_return_raw = Some((slice_str(src, w[0], w[1])?, line));
                }
            }
            REC_SEQ_NOTE => {
                if let Some(step) = self
                    .sequence_scenarios
                    .last_mut()
                    .and_then(|s| s.steps.last_mut())
                {
                    step.expected_stdout_raw = Some((slice_str(src, w[0], w[1])?, line));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn push_body_record(&mut self, src: &str, kind: i64, w: [i64; 5]) -> Result<(), RuntimeError> {
        let ei = usize::try_from(w[0]).unwrap_or(0);
        let line_w3 = usize::try_from(w[3]).unwrap_or(1).max(1);
        let line_w4 = usize::try_from(w[4]).unwrap_or(1).max(1);
        let rec = match kind {
            REC_INVARIANT => SelfHostSpecRecord::Invariant {
                type_name: slice_str(src, w[0], w[1])?,
                expr: slice_str(src, w[2], w[3])?,
                line: line_w4,
            },
            REC_EXAMPLE_HDR => SelfHostSpecRecord::ExampleHeader {
                exp_idx: ei,
                row: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_EXAMPLE_ROW => SelfHostSpecRecord::ExampleRow {
                exp_idx: ei,
                row: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_CASE => {
                let raw_lbl = slice_str(src, w[1], w[2])?;
                let trimmed = raw_lbl.trim().trim_matches('`').to_owned();
                SelfHostSpecRecord::CaseStart {
                    exp_idx: ei,
                    label: (!trimmed.is_empty()).then_some(trimmed),
                    line: line_w3,
                }
            }
            REC_CASE_BULLET => SelfHostSpecRecord::CaseBullet {
                exp_idx: ei,
                bullet: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_CASE_FENCE => SelfHostSpecRecord::CaseFence {
                exp_idx: ei,
                raw_body: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_SM_START => SelfHostSpecRecord::StateMachineStart {
                exp_idx: ei,
                line: usize::try_from(w[1]).unwrap_or(1).max(1),
            },
            REC_SM_BULLET => SelfHostSpecRecord::StateMachineBullet {
                exp_idx: ei,
                bullet: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_SM_FENCE => SelfHostSpecRecord::StateMachineFence { exp_idx: ei },
            REC_SIM_HDR => SelfHostSpecRecord::SimulateHeader {
                exp_idx: ei,
                heading: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_SIMULATE => SelfHostSpecRecord::SimulateBullet {
                exp_idx: ei,
                bullet: slice_str(src, w[3], w[4])?,
                line: usize::try_from(w[2]).unwrap_or(1).max(1),
            },
            REC_FUZZ_HDR => SelfHostSpecRecord::FuzzHeader {
                exp_idx: ei,
                heading: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_FUZZ => SelfHostSpecRecord::FuzzBullet {
                exp_idx: ei,
                bullet: slice_str(src, w[2], w[3])?,
                line: line_w4,
            },
            REC_TOPO_START => SelfHostSpecRecord::TopologyStart,
            _ => return self.push_ext_record(src, kind, w),
        };
        self.records.push(rec);
        Ok(())
    }

    fn push_ext_record(&mut self, src: &str, kind: i64, w: [i64; 5]) -> Result<(), RuntimeError> {
        let ei = usize::try_from(w[0]).unwrap_or(0);
        let line_w3 = usize::try_from(w[3]).unwrap_or(1).max(1);
        let line_w4 = usize::try_from(w[4]).unwrap_or(1).max(1);
        let rec = match kind {
            REC_EXPECT_FAIL => SelfHostSpecRecord::ExpectFailure {
                is_contains: w[0] == 1,
                value: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            REC_TESTS_SEC => SelfHostSpecRecord::TestsSection,
            REC_ROUTE => SelfHostSpecRecord::Route {
                method: ROUTE_METHODS
                    .get(usize::try_from(w[0].saturating_sub(1)).unwrap_or(6))
                    .copied()
                    .unwrap_or("OPTIONS")
                    .to_owned(),
                path: slice_str(src, w[1], w[2])?,
                handler: slice_str(src, w[3], w[4])?,
            },
            REC_INTERFACE_SEC => SelfHostSpecRecord::InterfaceSection,
            REC_BINDING => SelfHostSpecRecord::Binding {
                iface: slice_str(src, w[0], w[1])?,
                target: slice_str(src, w[2], w[3])?,
                line: line_w4,
            },
            REC_SCENARIO => {
                let trimmed = slice_str(src, w[1], w[2])?
                    .trim()
                    .trim_matches('`')
                    .to_owned();
                SelfHostSpecRecord::ScenarioStart {
                    exp_idx: ei,
                    label: (!trimmed.is_empty()).then_some(trimmed),
                    line: line_w3,
                }
            }
            REC_SCENARIO_BULLET => SelfHostSpecRecord::ScenarioBullet {
                exp_idx: ei,
                bullet: slice_str(src, w[1], w[2])?,
                line: line_w3,
            },
            _ => return Ok(()),
        };
        self.records.push(rec);
        Ok(())
    }
}

pub(crate) fn decode_records(
    src: &str,
    words: &[i64],
    rec_count: usize,
) -> Result<DecodedRecords, RuntimeError> {
    let mut acc = RecordAcc::default();

    for idx in 0..rec_count {
        let base = HEADER_LEN + idx * RECORD_STRIDE;
        if base + RECORD_STRIDE > words.len() {
            break;
        }
        let (kind, w1, w2, w3, w4, w5) = (
            words[base],
            words[base + 1],
            words[base + 2],
            words[base + 3],
            words[base + 4],
            words[base + 5],
        );
        match kind {
            REC_PARAM => acc.pending_params.push(SelfHostSpecParam {
                name: slice_str(src, w2, w3)?,
                ty: slice_str(src, w4, w5)?,
            }),
            REC_EXPORT => {
                acc.exports.push(SelfHostSpecExport {
                    name: slice_str(src, w1, w2)?,
                    params: std::mem::take(&mut acc.pending_params),
                    ret: slice_str(src, w3, w4)?,
                    requires_count: 0,
                    ensures_count: 0,
                    doc: None,
                    mermaid_initial_states: Vec::new(),
                    mermaid_terminal_states: Vec::new(),
                    mermaid_transitions: Vec::new(),
                });
                acc.export_doc_lines.push(Vec::new());
            }
            REC_DOC => push_doc_record(
                src,
                w1,
                w2,
                w3,
                &mut acc.module_doc_lines,
                &mut acc.export_doc_lines,
            )?,
            REC_CONTRACT => {
                if let Ok(ei) = usize::try_from(w1)
                    && let Some(exp) = acc.exports.get_mut(ei)
                {
                    if w2 == 0 {
                        exp.requires_count += 1;
                    } else if w2 == 1 {
                        exp.ensures_count += 1;
                    }
                    acc.records.push(SelfHostSpecRecord::Contract {
                        exp_idx: ei,
                        bullet: slice_str(src, w3, w4)?,
                        line: usize::try_from(w5).unwrap_or(1).max(1),
                    });
                }
            }
            REC_DEP => acc.deps.push(decode_dep_record(src, [w1, w2, w3, w4, w5])?),
            REC_CONST => {
                let name = slice_str(src, w1, w2)?;
                let value = slice_str(src, w3, w4)?;
                acc.constants.push(name.clone());
                acc.records.push(SelfHostSpecRecord::Const {
                    name,
                    value,
                    line: usize::try_from(w5).unwrap_or(1).max(1),
                });
            }
            REC_INCLUDE => acc.includes.push(slice_str(src, w1, w2)?),
            REC_ENTRYPOINT => {
                acc.entrypoint = Some(decode_entrypoint_record(src, [w1, w2, w3, w4])?);
            }
            REC_MERMAID_EDGE => acc.push_mermaid_edge(src, [w1, w2, w3, w4])?,
            REC_MERMAID_TO => acc.push_mermaid_to(src, [w2, w3, w4, w5])?,
            REC_TOPO_ALIAS => {
                acc.topo_aliases
                    .insert(slice_str(src, w1, w2)?, slice_str(src, w3, w4)?);
            }
            REC_TOPO_EDGE => acc.push_topo_edge(src, [w1, w2, w3, w4, w5])?,
            REC_SEQ_START | REC_SEQ_SEED | REC_SEQ_CALL | REC_SEQ_RESP | REC_SEQ_NOTE => {
                acc.push_seq_record(src, kind, [w1, w2, w3, w4, w5])?;
            }
            _ => acc.push_body_record(src, kind, [w1, w2, w3, w4, w5])?,
        }
    }

    for (exp, lines) in acc.exports.iter_mut().zip(acc.export_doc_lines.iter()) {
        exp.doc = join_doc_lines(lines);
    }

    Ok(DecodedRecords {
        module_doc: join_doc_lines(&acc.module_doc_lines),
        deps: acc.deps,
        includes: acc.includes,
        entrypoint: acc.entrypoint,
        constants: acc.constants,
        exports: acc.exports,
        mermaid_transitions: acc.mermaid_transitions,
        topology_edges: acc.topology_edges,
        sequence_scenarios: acc.sequence_scenarios,
        records: acc.records,
    })
}

fn push_doc_record(
    src: &str,
    owner: i64,
    start: i64,
    end: i64,
    module_doc_lines: &mut Vec<String>,
    export_doc_lines: &mut [Vec<String>],
) -> Result<(), RuntimeError> {
    let line = if end > start {
        slice_str(src, start, end)?
    } else {
        String::new()
    };
    if owner < 0 {
        module_doc_lines.push(line);
    } else if let Ok(ei) = usize::try_from(owner)
        && let Some(slot) = export_doc_lines.get_mut(ei)
    {
        slot.push(line);
    }
    Ok(())
}

fn decode_entrypoint_record(src: &str, w: [i64; 4]) -> Result<SelfHostEntrypoint, RuntimeError> {
    Ok(SelfHostEntrypoint {
        module: slice_str(src, w[0], w[1])?,
        function: if w[3] > w[2] {
            slice_str(src, w[2], w[3])?
        } else {
            "main".to_owned()
        },
    })
}

fn decode_dep_record(src: &str, w: [i64; 5]) -> Result<SelfHostSpecDep, RuntimeError> {
    Ok(SelfHostSpecDep {
        plate: slice_str(src, w[0], w[1])?,
        hash: (w[3] > w[2])
            .then(|| slice_str(src, w[2], w[3]))
            .transpose()?,
        allow_mask: (w[4] >= 0).then(|| u16::try_from(w[4]).ok()).flatten(),
    })
}
