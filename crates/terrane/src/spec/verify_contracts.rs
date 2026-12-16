//! Spec-authoritative export signature validation and contract overlay (`req`/`ens`),
//! backed exclusively by `compiler/bootstrap/spec_verify.wasm::overlay_spec_contracts`
//! and `compiler/bootstrap/ir_checker.wasm`.

use crate::ir::{Module, format_expr, format_module};
use crate::spec::ast::Spec;
use crate::spec::verify::VerifyFailure;
use crate::wasm::{check_source_self_hosted, overlay_spec_contracts_self_hosted};

pub(crate) fn check_contracted_source(
    contracted_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> bool {
    match check_source_self_hosted(contracted_src) {
        Ok(check) if check.ok => true,
        Ok(check) => {
            for d in check.diagnostics {
                failures.push(VerifyFailure {
                    stage: "exports".to_owned(),
                    message: format!(
                        "spec contract error ({}:{}): {}",
                        d.span.line, d.span.col, d.message
                    ),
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

pub(crate) fn overlay_spec_contracts(
    spec: &Spec,
    module: &Module,
    failures: &mut Vec<VerifyFailure>,
) -> Option<String> {
    let mod_src = format_module(module);
    let exports_tlv = encode_exports_tlv(spec);
    match overlay_spec_contracts_self_hosted(&mod_src, &exports_tlv) {
        Ok(Ok(contracted_src)) => Some(contracted_src),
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

fn push_u16_str(buf: &mut Vec<u8>, s: &str) {
    let len = u16::try_from(s.len()).unwrap_or(u16::MAX);
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&s.as_bytes()[..usize::from(len)]);
}

fn push_u32_str(buf: &mut Vec<u8>, s: &str) {
    let len = u32::try_from(s.len()).unwrap_or(u32::MAX);
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&s.as_bytes()[..len as usize]);
}

fn encode_exports_tlv(spec: &Spec) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 + spec.exports.len() * 128);
    let ecnt = u32::try_from(spec.exports.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&ecnt.to_le_bytes());
    for exp in &spec.exports {
        push_u16_str(&mut out, &exp.name);
        push_u16_str(&mut out, &exp.ret.to_string());
        let pcnt = u16::try_from(exp.params.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&pcnt.to_le_bytes());
        for p in &exp.params {
            push_u16_str(&mut out, &p.name);
            push_u16_str(&mut out, &p.ty.to_string());
        }
        let rcnt = u16::try_from(exp.requires.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&rcnt.to_le_bytes());
        for req in &exp.requires {
            push_u32_str(&mut out, &format_expr(req));
        }
        let ens_count = u16::try_from(exp.ensures.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&ens_count.to_le_bytes());
        for ens in &exp.ensures {
            push_u32_str(&mut out, &format_expr(ens));
        }
    }
    out
}
