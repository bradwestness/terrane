//! Spec-authoritative export signature validation and contract overlay (`req`/`ens`),
//! backed exclusively by `compiler/bootstrap/spec_verify.wasm::overlay_spec_contracts`
//! and `compiler/bootstrap/ir_checker.wasm`.

use crate::ir::{Module, format_expr, format_module};
use crate::spec::ast::Spec;
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::TlvWriter;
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
