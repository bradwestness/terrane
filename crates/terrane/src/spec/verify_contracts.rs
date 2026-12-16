//! Spec-authoritative export signature validation, struct invariant expansion, and contract
//! overlay (`req`/`ens`), backed exclusively by `compiler/bootstrap/spec_verify.wasm`
//! (`expand_spec_invariants`, `overlay_spec_contracts`) and `compiler/bootstrap/ir_checker.wasm`.

use crate::ir::format_expr;
use crate::spec::ast::Spec;
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{
    check_source_self_hosted, expand_spec_invariants_self_hosted,
    overlay_spec_contracts_self_hosted, parse_sexprs,
};
use std::borrow::Cow;

pub(crate) fn check_contracted_source(
    contracted_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match check_source_self_hosted(contracted_src) {
        Ok(check) if check.ok => true,
        Ok(check) => {
            for d in check.diagnostics {
                let mut message = format!(
                    "spec contract error ({}:{}): {}",
                    d.span.line, d.span.col, d.message
                );
                if let Some(snippet) = d.snippet {
                    message.push('\n');
                    message.push_str(&snippet);
                }
                failures.push(VerifyFailure {
                    stage: "exports".to_owned(),
                    message,
                    witness: None,
                });
            }
            false
        }
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("spec contract check failed: {e}"),
                witness: None,
            });
            false
        }
    }
}

/// Expands module-level `## Invariants` and overlays spec-authoritative `(req)`/`(ens)` clauses
/// onto `mod_src` via `spec_verify.wasm::{expand_spec_invariants, overlay_spec_contracts}`.
pub(crate) fn expand_and_overlay_spec_contracts<'a>(
    spec: &'a Spec,
    mod_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> Option<(Cow<'a, Spec>, String)> {
    let base_exports_tlv = encode_exports_tlv(spec);
    let (expanded_spec, effective_exports_tlv) = if spec.invariants.is_empty() {
        (Cow::Borrowed(spec), base_exports_tlv)
    } else {
        let invs_tlv = encode_invariants_tlv(spec);
        let expanded_tlv =
            match expand_spec_invariants_self_hosted(mod_src, &invs_tlv, &base_exports_tlv) {
                Ok(Ok(tlv)) => tlv,
                Ok(Err(msgs)) => {
                    for message in msgs {
                        failures.push(VerifyFailure {
                            stage: "exports".to_owned(),
                            message,
                            witness: None,
                        });
                    }
                    return None;
                }
                Err(e) => {
                    failures.push(VerifyFailure {
                        stage: "exports".to_owned(),
                        message: format!("self-hosted invariant expansion failed: {e}"),
                        witness: None,
                    });
                    return None;
                }
            };
        let hydrated = hydrate_expanded_requires(spec, &expanded_tlv);
        (Cow::Owned(hydrated), expanded_tlv)
    };

    match overlay_spec_contracts_self_hosted(mod_src, &effective_exports_tlv) {
        Ok(Ok(contracted_src)) => Some((expanded_spec, contracted_src)),
        Ok(Err(msgs)) => {
            for message in msgs {
                failures.push(VerifyFailure {
                    stage: "exports".to_owned(),
                    message,
                    witness: None,
                });
            }
            None
        }
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("self-hosted contract overlay failed: {e}"),
                witness: None,
            });
            None
        }
    }
}

fn encode_invariants_tlv(spec: &Spec) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(64 + spec.invariants.len() * 64);
    w.push_u32(spec.invariants.len());
    for inv in &spec.invariants {
        w.push_u16_str(&inv.type_name);
        w.push_u32_str(&format_expr(&inv.expr));
    }
    w.into_vec()
}

fn encode_exports_tlv(spec: &Spec) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(256 + spec.exports.len() * 128);
    w.push_u32(spec.exports.len());
    for exp in &spec.exports {
        w.push_u16_str(&exp.name);
        w.push_u16_str(&exp.ret.to_string());
        w.push_u16(exp.params.len());
        for p in &exp.params {
            w.push_u16_str(&p.name);
            w.push_u16_str(&p.ty.to_string());
        }
        w.push_u16(exp.requires.len());
        for req in &exp.requires {
            w.push_u32_str(&format_expr(req));
        }
        w.push_u16(exp.ensures.len());
        for ens in &exp.ensures {
            w.push_u32_str(&format_expr(ens));
        }
    }
    w.into_vec()
}

fn hydrate_expanded_requires(spec: &Spec, expanded_tlv: &[u8]) -> Spec {
    let mut out = spec.clone();
    let mut r = TlvReader::new(expanded_tlv, "expanded_exports_tlv");
    let Ok(exp_cnt) = r.read_u32() else {
        return out;
    };
    for ei in 0..exp_cnt.min(out.exports.len()) {
        if r.read_u16_str().is_err() || r.read_u16_str().is_err() {
            break;
        }
        let Ok(pcnt) = r.read_u16() else { break };
        for _ in 0..pcnt {
            if r.read_u16_str().is_err() || r.read_u16_str().is_err() {
                return out;
            }
        }
        let Ok(rcnt) = r.read_u16() else { break };
        let mut reqs = Vec::with_capacity(rcnt);
        for _ in 0..rcnt {
            let Ok(src) = r.read_str() else { return out };
            if let Ok(Ok(mut parsed)) = parse_sexprs(&src)
                && parsed.exprs.len() == 1
            {
                reqs.push(parsed.exprs.remove(0));
            }
        }
        out.exports[ei].requires = reqs;
        let Ok(ecnt) = r.read_u16() else { break };
        for _ in 0..ecnt {
            if r.read_str().is_err() {
                return out;
            }
        }
    }
    out
}
