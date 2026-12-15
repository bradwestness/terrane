//! Flat 6-word record decoder for `compiler/spec_parser.wasm` output buffers.

use crate::runtime::RuntimeError;
use crate::self_host_spec::{
    HEADER_LEN, RECORD_STRIDE, SelfHostMermaidTransition, SelfHostSequenceScenario,
    SelfHostSequenceStep, SelfHostSpecDep, SelfHostSpecExport, SelfHostSpecParam,
    SelfHostTopologyEdge,
};
use std::collections::BTreeMap;

const REC_EXPORT: i64 = 1;
const REC_PARAM: i64 = 2;
const REC_CONTRACT: i64 = 3;
const REC_DEP: i64 = 4;
const REC_CONST: i64 = 5;
const REC_INCLUDE: i64 = 6;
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

pub(crate) struct DecodedRecords {
    pub(crate) module_doc: Option<String>,
    pub(crate) deps: Vec<SelfHostSpecDep>,
    pub(crate) includes: Vec<String>,
    pub(crate) constants: Vec<String>,
    pub(crate) exports: Vec<SelfHostSpecExport>,
    pub(crate) mermaid_transitions: Vec<SelfHostMermaidTransition>,
    pub(crate) topology_edges: Vec<SelfHostTopologyEdge>,
    pub(crate) sequence_scenarios: Vec<SelfHostSequenceScenario>,
}

#[derive(Default)]
struct RecordAcc {
    module_doc_lines: Vec<String>,
    export_doc_lines: Vec<Vec<String>>,
    deps: Vec<SelfHostSpecDep>,
    includes: Vec<String>,
    constants: Vec<String>,
    exports: Vec<SelfHostSpecExport>,
    pending_params: Vec<SelfHostSpecParam>,
    mermaid_transitions: Vec<SelfHostMermaidTransition>,
    pending_mm_from: Option<(usize, String)>,
    topo_aliases: BTreeMap<String, String>,
    topology_edges: Vec<SelfHostTopologyEdge>,
    sequence_scenarios: Vec<SelfHostSequenceScenario>,
}

impl RecordAcc {
    fn push_mermaid_edge(
        &mut self,
        src: &str,
        w1: i64,
        w2: i64,
        w3: i64,
        w4: i64,
    ) -> Result<(), RuntimeError> {
        let Ok(ei) = usize::try_from(w1) else {
            return Ok(());
        };
        let node = slice_str(src, w3, w4)?;
        match w2 {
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

    fn push_mermaid_to(
        &mut self,
        src: &str,
        w2: i64,
        w3: i64,
        w4: i64,
        w5: i64,
    ) -> Result<(), RuntimeError> {
        if let Some((ei, from)) = self.pending_mm_from.take() {
            let tr = SelfHostMermaidTransition {
                from,
                to: slice_str(src, w2, w3)?,
                event: slice_str(src, w4, w5)?,
            };
            if let Some(exp) = self.exports.get_mut(ei) {
                exp.mermaid_transitions.push(tr.clone());
            }
            self.mermaid_transitions.push(tr);
        }
        Ok(())
    }

    fn push_topo_edge(
        &mut self,
        src: &str,
        w1: i64,
        w2: i64,
        w3: i64,
        w4: i64,
        w5: i64,
    ) -> Result<(), RuntimeError> {
        let raw_from = slice_str(src, w1, w2)?;
        let raw_to = slice_str(src, w3, w4)?;
        let from = self
            .topo_aliases
            .get(&raw_from)
            .cloned()
            .unwrap_or(raw_from);
        let to = self.topo_aliases.get(&raw_to).cloned().unwrap_or(raw_to);
        let allow_mask = if w5 >= 0 {
            u16::try_from(w5).ok()
        } else {
            None
        };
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
                    } else {
                        exp.ensures_count += 1;
                    }
                }
            }
            REC_DEP => acc.deps.push(decode_dep_record(src, w1, w2, w3, w4, w5)?),
            REC_CONST => acc.constants.push(slice_str(src, w1, w2)?),
            REC_INCLUDE => acc.includes.push(slice_str(src, w1, w2)?),
            REC_MERMAID_EDGE => acc.push_mermaid_edge(src, w1, w2, w3, w4)?,
            REC_MERMAID_TO => acc.push_mermaid_to(src, w2, w3, w4, w5)?,
            REC_TOPO_ALIAS => {
                acc.topo_aliases
                    .insert(slice_str(src, w1, w2)?, slice_str(src, w3, w4)?);
            }
            REC_TOPO_EDGE => acc.push_topo_edge(src, w1, w2, w3, w4, w5)?,
            REC_SEQ_START | REC_SEQ_SEED | REC_SEQ_CALL | REC_SEQ_RESP | REC_SEQ_NOTE => {
                acc.push_seq_record(src, kind, [w1, w2, w3, w4, w5])?;
            }
            _ => {}
        }
    }

    for (exp, lines) in acc.exports.iter_mut().zip(acc.export_doc_lines.iter()) {
        exp.doc = join_doc_lines(lines);
    }

    Ok(DecodedRecords {
        module_doc: join_doc_lines(&acc.module_doc_lines),
        deps: acc.deps,
        includes: acc.includes,
        constants: acc.constants,
        exports: acc.exports,
        mermaid_transitions: acc.mermaid_transitions,
        topology_edges: acc.topology_edges,
        sequence_scenarios: acc.sequence_scenarios,
    })
}

fn join_doc_lines(lines: &[String]) -> Option<String> {
    let start = lines.iter().position(|l| !l.trim().is_empty())?;
    let end = lines.iter().rposition(|l| !l.trim().is_empty())?;
    let mut out = String::new();
    let mut prev_blank = false;
    for (idx, l) in lines[start..=end].iter().enumerate() {
        let t = l.trim();
        if t.is_empty() {
            prev_blank = true;
        } else {
            if idx > 0 {
                if prev_blank {
                    out.push_str("\n\n");
                } else {
                    out.push(' ');
                }
            }
            out.push_str(t);
            prev_blank = false;
        }
    }
    if out.is_empty() { None } else { Some(out) }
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

fn decode_dep_record(
    src: &str,
    w1: i64,
    w2: i64,
    w3: i64,
    w4: i64,
    w5: i64,
) -> Result<SelfHostSpecDep, RuntimeError> {
    let plate = slice_str(src, w1, w2)?;
    let hash = if w4 > w3 {
        Some(slice_str(src, w3, w4)?)
    } else {
        None
    };
    let allow_mask = if w5 >= 0 {
        u16::try_from(w5).ok()
    } else {
        None
    };
    Ok(SelfHostSpecDep {
        plate,
        hash,
        allow_mask,
    })
}

pub(crate) fn slice_str(src: &str, s: i64, e: i64) -> Result<String, RuntimeError> {
    let start = usize::try_from(s)
        .map_err(|_| RuntimeError::Wasmtime(format!("negative span start {s}")))?;
    let end =
        usize::try_from(e).map_err(|_| RuntimeError::Wasmtime(format!("negative span end {e}")))?;
    let slice = src
        .get(start..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("invalid UTF-8 span {start}..{end}")))?;
    Ok(slice.to_owned())
}
