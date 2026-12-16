//! Spec-authoritative export signature validation and contract overlay (`req`/`ens`),
//! backed exclusively by `compiler/bootstrap/spec_verify.wasm::overlay_spec_contracts`
//! and `compiler/bootstrap/ir_checker.wasm`.

use crate::ir::{Module, ParamMode, SExpr, StructDef, Type, format_expr};
use crate::spec::ast::Spec;
use crate::spec::verify::VerifyFailure;
use crate::wasm::tlv::TlvWriter;
use crate::wasm::{check_source_self_hosted, overlay_spec_contracts_self_hosted};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Expands module-level `## Invariants` (`StructName: expr`) into preconditions on matching
/// parameters and postconditions on matching return values and `mut` parameters.
pub(crate) fn expand_spec_invariants<'a>(
    spec: &'a Spec,
    module: &Module,
) -> Result<Cow<'a, Spec>, Vec<VerifyFailure>> {
    if spec.invariants.is_empty() {
        return Ok(Cow::Borrowed(spec));
    }
    let mut errs = Vec::new();
    let mut by_type: BTreeMap<&str, (&StructDef, Vec<&SExpr>)> = BTreeMap::new();
    for inv in &spec.invariants {
        let Some(sd) = module.structs.iter().find(|s| s.name == inv.type_name) else {
            errs.push(VerifyFailure {
                stage: "exports".to_owned(),
                message: format!("invariant declared for unknown struct '{}'", inv.type_name),
                witness: None,
            });
            continue;
        };
        by_type
            .entry(inv.type_name.as_str())
            .or_insert_with(|| (sd, Vec::new()))
            .1
            .push(&inv.expr);
    }
    if !errs.is_empty() {
        return Err(errs);
    }

    let mut expanded = spec.clone();
    for exp in &mut expanded.exports {
        let func = module.functions.iter().find(|f| f.name == exp.name);
        let mut extra_reqs = Vec::new();
        let mut extra_ens = Vec::new();
        for (idx, p) in exp.params.iter().enumerate() {
            if let Type::Named(tn) = &p.ty
                && let Some((sd, invs)) = by_type.get(tn.as_str())
            {
                let fields: BTreeSet<&str> = sd.fields.iter().map(|f| f.name.as_str()).collect();
                let is_mut = func
                    .and_then(|f| f.params.get(idx))
                    .is_some_and(|mp| mp.mode == ParamMode::Mut);
                for expr in invs {
                    let inst =
                        instantiate_struct_invariant(expr, &p.name, &fields, &BTreeSet::new());
                    if is_mut {
                        extra_ens.push(inst.clone());
                    }
                    extra_reqs.push(inst);
                }
            }
        }
        if let Type::Named(tn) = &exp.ret
            && let Some((sd, invs)) = by_type.get(tn.as_str())
        {
            let fields: BTreeSet<&str> = sd.fields.iter().map(|f| f.name.as_str()).collect();
            for expr in invs {
                extra_ens.push(instantiate_struct_invariant(
                    expr,
                    "result",
                    &fields,
                    &BTreeSet::new(),
                ));
            }
        }
        if !extra_reqs.is_empty() {
            extra_reqs.append(&mut exp.requires);
            exp.requires = extra_reqs;
        }
        exp.ensures.extend(extra_ens);
    }
    Ok(Cow::Owned(expanded))
}

fn instantiate_struct_invariant(
    expr: &SExpr,
    target: &str,
    fields: &BTreeSet<&str>,
    shadowed: &BTreeSet<String>,
) -> SExpr {
    match expr {
        SExpr::Atom(name, span) => {
            if fields.contains(name.as_str()) && !shadowed.contains(name) {
                SExpr::List(
                    vec![
                        SExpr::Atom("get".to_owned(), *span),
                        SExpr::Atom(target.to_owned(), *span),
                        SExpr::Atom(name.clone(), *span),
                    ],
                    *span,
                )
            } else {
                expr.clone()
            }
        }
        SExpr::List(items, span) => {
            if items.is_empty() {
                return expr.clone();
            }
            let head = items[0].as_atom();
            // Do not rewrite field names in `(get obj field)` or `(is e Variant)` positions.
            if head == Some("get") && items.len() == 3 {
                return SExpr::List(
                    vec![
                        items[0].clone(),
                        instantiate_struct_invariant(&items[1], target, fields, shadowed),
                        items[2].clone(),
                    ],
                    *span,
                );
            }
            if head == Some("is") && items.len() == 3 {
                return SExpr::List(
                    vec![
                        items[0].clone(),
                        instantiate_struct_invariant(&items[1], target, fields, shadowed),
                        items[2].clone(),
                    ],
                    *span,
                );
            }
            // Capture-avoiding `(forall var lo hi body)`.
            if head == Some("forall") && items.len() == 5 {
                let mut inner_shad = shadowed.clone();
                if let Some(qvar) = items[1].as_atom() {
                    inner_shad.insert(qvar.to_owned());
                }
                return SExpr::List(
                    vec![
                        items[0].clone(),
                        items[1].clone(),
                        instantiate_struct_invariant(&items[2], target, fields, shadowed),
                        instantiate_struct_invariant(&items[3], target, fields, shadowed),
                        instantiate_struct_invariant(&items[4], target, fields, &inner_shad),
                    ],
                    *span,
                );
            }
            let mut out = Vec::with_capacity(items.len());
            out.push(items[0].clone());
            let start = if head == Some("call") && items.len() >= 2 {
                out.push(items[1].clone());
                2
            } else {
                1
            };
            for item in &items[start..] {
                out.push(instantiate_struct_invariant(item, target, fields, shadowed));
            }
            SExpr::List(out, *span)
        }
    }
}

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

pub(crate) fn overlay_spec_contracts(
    spec: &Spec,
    mod_src: &str,
    failures: &mut Vec<VerifyFailure>,
) -> Option<String> {
    let exports_tlv = encode_exports_tlv(spec);
    match overlay_spec_contracts_self_hosted(mod_src, &exports_tlv) {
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
