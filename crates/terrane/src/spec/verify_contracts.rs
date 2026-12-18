//! Spec-authoritative export/invariant TLV serialization and post-expansion hydration helpers
//! for `cli.wasm::run_compile_verify` (`spec_verify.wasm::{expand_spec_invariants, overlay_spec_contracts}`).

use crate::spec::ast::Spec;
use crate::spec::markdown::canonical_dep_type_name;
use crate::wasm::tlv::TlvWriter;

pub(crate) fn encode_invariants_tlv(spec: &Spec, inherited: &[(String, String)]) -> Vec<u8> {
    let total = spec.invariants.len() + inherited.len();
    let mut w = TlvWriter::with_capacity(64 + total * 64);
    w.push_u32(total);
    for inv in &spec.invariants {
        w.push_u16_str(&canonical_dep_type_name(&inv.type_name));
        w.push_u32_str(&inv.expr);
    }
    for (type_name, expr_sexpr) in inherited {
        w.push_u16_str(type_name);
        w.push_u32_str(expr_sexpr);
    }
    w.into_vec()
}

pub(crate) fn encode_exports_tlv(spec: &Spec) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(256 + spec.exports.len() * 128);
    w.push_u32(spec.exports.len());
    for exp in &spec.exports {
        w.push_u16_str(&exp.name);
        let ret_s = exp.ret.to_string();
        w.push_u16_str(&canonical_dep_type_name(&ret_s));
        w.push_u16(exp.params.len());
        for p in &exp.params {
            w.push_u16_str(&p.name);
            let ty_s = p.ty.to_string();
            w.push_u16_str(&canonical_dep_type_name(&ty_s));
        }
        w.push_u16(exp.requires.len());
        for req in &exp.requires {
            w.push_u32_str(req);
        }
        w.push_u16(exp.ensures.len());
        for ens in &exp.ensures {
            w.push_u32_str(ens);
        }
    }
    w.into_vec()
}
