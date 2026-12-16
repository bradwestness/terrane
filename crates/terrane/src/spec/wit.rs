//! Exports a `.trn.v.md` boundary specification as a standard WebAssembly Interface Types (`.wit`)
//! world, backed exclusively by Terrane's self-hosted `compiler/bootstrap/orchestrator.wasm::emit_wit`.

use crate::spec::ast::Spec;
use crate::spec::policy::pack_cap_flags;
use crate::wasm::emit_wit_self_hosted;

const REC_EXPORT: i64 = 1;
const REC_PARAM: i64 = 2;
const REC_DOC: i64 = 13;

fn push_span(buf: &mut Vec<u8>, s: &str) -> (i64, i64) {
    let start = i64::try_from(buf.len()).unwrap_or(0);
    buf.extend_from_slice(s.as_bytes());
    let end = i64::try_from(buf.len()).unwrap_or(start);
    (start, end)
}

fn push_doc_records(src: &mut Vec<u8>, words: &mut Vec<i64>, exp_idx: i64, doc: &str) {
    for line in doc.lines() {
        let t = line.trim();
        let (s, e) = if t.is_empty() {
            (0, 0)
        } else {
            push_span(src, t)
        };
        words.extend_from_slice(&[REC_DOC, exp_idx, s, e, 0, 0]);
    }
}

/// Formats `spec` as a WebAssembly Component Model `.wit` package + world definition
/// via Terrane's self-hosted `compiler/bootstrap/orchestrator.wasm::emit_wit`.
#[must_use]
pub fn export_wit(spec: &Spec) -> String {
    let mut src = Vec::new();
    let (ns_s, ns_e) = push_span(&mut src, &spec.name);
    let mut words = vec![0i64; 16];
    words[2] = ns_s;
    words[3] = ns_e;
    words[4] = pack_cap_flags(&spec.capabilities);
    words[5] = -1;
    words[6] = -1;
    words[7] = -1;

    if let Some(doc) = &spec.doc {
        push_doc_records(&mut src, &mut words, -1, doc);
    }

    for (idx, exp) in spec.exports.iter().enumerate() {
        let exp_idx = i64::try_from(idx).unwrap_or(0);
        for p in &exp.params {
            let (pns, pne) = push_span(&mut src, &p.name);
            let (pts, pte) = push_span(&mut src, &p.ty.to_string());
            words.extend_from_slice(&[REC_PARAM, exp_idx, pns, pne, pts, pte]);
        }
        let (fns, fne) = push_span(&mut src, &exp.name);
        let (rts, rte) = push_span(&mut src, &exp.ret.to_string());
        let pcnt = i64::try_from(exp.params.len()).unwrap_or(0);
        words.extend_from_slice(&[REC_EXPORT, fns, fne, rts, rte, pcnt]);
        if let Some(doc) = &exp.doc {
            push_doc_records(&mut src, &mut words, exp_idx, doc);
        }
    }

    words[8] = i64::try_from((words.len() - 16) / 6).unwrap_or(0);
    words[9] = i64::try_from(spec.exports.len()).unwrap_or(0);

    emit_wit_self_hosted(&src, &words).unwrap_or_default()
}
