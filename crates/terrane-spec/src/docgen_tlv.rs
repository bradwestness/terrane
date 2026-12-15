//! Compact TLV encoder feeding Terrane's self-hosted `compiler/bootstrap/doc_emit.wasm`
//! HTML/CSS documentation renderer (`terrane doc`).

use crate::ast::{CapabilityPolicy, CaseValue, ExportSpec, Scenario, SequenceScenario, Spec};
use crate::docgen::DocModule;
use crate::plate::PlateManifest;
use std::fmt::Write;
use terrane_ir::format_expr;

const TAG_IDX_META: u8 = 1;
const TAG_NAV_MOD: u8 = 2;
const TAG_PLATE_START: u8 = 3;
const TAG_CAP_PILL: u8 = 4;
const TAG_PLATE_END: u8 = 5;
const TAG_MOD_CARD_START: u8 = 6;
const TAG_MOD_CARD_END: u8 = 7;
const TAG_IDX_BODY: u8 = 8;
const TAG_PLATES_OPEN: u8 = 9;
const TAG_GRID_CLOSE: u8 = 10;
const TAG_MODS_OPEN: u8 = 11;

const TAG_MOD_HEAD: u8 = 20;
const TAG_SIDE_FN: u8 = 21;
const TAG_SIDE_MODS_OPEN: u8 = 22;
const TAG_SIDE_MOD: u8 = 23;
const TAG_MOD_MAIN: u8 = 24;
const TAG_PILLS_NEXT: u8 = 25;
const TAG_PILLS_CLOSE: u8 = 26;
const TAG_SEC_TABLE_OPEN: u8 = 27;
const TAG_TABLE_ROW2: u8 = 28;
const TAG_TABLE_ROW3: u8 = 29;
const TAG_TABLE_CLOSE: u8 = 30;
const TAG_MERMAID: u8 = 31;
const TAG_FNS_HEAD: u8 = 32;
const TAG_FN_START: u8 = 33;
const TAG_FN_PARAM: u8 = 34;
const TAG_FN_SIG_END: u8 = 35;
const TAG_LIST_OPEN: u8 = 36;
const TAG_LIST_ITEM: u8 = 37;
const TAG_LIST_CLOSE: u8 = 38;
const TAG_FN_END: u8 = 39;

fn push_rec(buf: &mut Vec<u8>, tag: u8, fields: &[&str]) -> Result<(), String> {
    if fields.len() > 4 {
        return Err(format!(
            "docgen TLV record tag {tag} has {} fields (max 4)",
            fields.len()
        ));
    }
    buf.push(tag);
    buf.push(u8::try_from(fields.len()).unwrap_or(0));
    for f in fields {
        let len = u32::try_from(f.len())
            .map_err(|_| format!("docgen TLV field length {} exceeds u32::MAX", f.len()))?;
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(f.as_bytes());
    }
    Ok(())
}

fn push_cap_pills(buf: &mut Vec<u8>, caps: &CapabilityPolicy) -> Result<(), String> {
    if caps.has_allowlist && caps.allow.is_empty() {
        push_rec(buf, TAG_CAP_PILL, &["p", "pure (no effects)"])?;
    } else if !caps.allow.is_empty() {
        for eff in &caps.allow {
            let s = eff.to_string();
            push_rec(buf, TAG_CAP_PILL, &["c", &s])?;
        }
    } else {
        push_rec(buf, TAG_CAP_PILL, &["", "unrestricted"])?;
    }
    Ok(())
}

pub(crate) fn encode_index_tlv(
    plates: &[PlateManifest],
    modules: &[DocModule],
) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity(4096);
    let total_fns: usize = modules.iter().map(|m| m.spec.exports.len()).sum();
    let (mc, pc, fc) = (
        modules.len().to_string(),
        plates.len().to_string(),
        total_fns.to_string(),
    );
    push_rec(&mut buf, TAG_IDX_META, &[&mc, &pc, &fc])?;
    for m in modules {
        push_rec(&mut buf, TAG_NAV_MOD, &[&m.slug, &m.spec.name])?;
    }
    push_rec(&mut buf, TAG_IDX_BODY, &[])?;
    if !plates.is_empty() {
        push_rec(&mut buf, TAG_PLATES_OPEN, &[])?;
        for pl in plates {
            let lower = pl.name.to_lowercase();
            push_rec(&mut buf, TAG_PLATE_START, &[&lower, &pl.name])?;
            push_cap_pills(&mut buf, &pl.capabilities)?;
            let inc = pl.includes.join(", ");
            push_rec(&mut buf, TAG_PLATE_END, &[&inc])?;
        }
        push_rec(&mut buf, TAG_GRID_CLOSE, &[])?;
    }
    push_rec(&mut buf, TAG_MODS_OPEN, &[])?;
    for m in modules {
        let fn_names = m
            .spec
            .exports
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let hay = format!(
            "{} {} {}",
            m.spec.name,
            fn_names,
            m.spec.doc.as_deref().unwrap_or("")
        )
        .to_lowercase();
        let first_doc = m
            .spec
            .doc
            .as_deref()
            .and_then(|d| d.split('\n').next())
            .unwrap_or("");
        push_rec(
            &mut buf,
            TAG_MOD_CARD_START,
            &[&hay, &m.slug, &m.spec.name, first_doc],
        )?;
        push_cap_pills(&mut buf, &m.effective_spec.capabilities)?;
        let cnt = m.spec.exports.len().to_string();
        push_rec(&mut buf, TAG_MOD_CARD_END, &[&cnt])?;
    }
    push_rec(&mut buf, TAG_GRID_CLOSE, &[])?;
    Ok(buf)
}

pub(crate) fn encode_module_tlv(
    m: &DocModule,
    all_modules: &[DocModule],
) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity(4096);
    let has_fns = if m.spec.exports.is_empty() { "0" } else { "1" };
    push_rec(&mut buf, TAG_MOD_HEAD, &[&m.spec.name, has_fns])?;
    for exp in &m.spec.exports {
        push_rec(&mut buf, TAG_SIDE_FN, &[&exp.name])?;
    }
    push_rec(&mut buf, TAG_SIDE_MODS_OPEN, &[has_fns])?;
    for other in all_modules {
        let active = if other.slug == m.slug { "1" } else { "0" };
        push_rec(
            &mut buf,
            TAG_SIDE_MOD,
            &[&other.slug, &other.spec.name, active],
        )?;
    }
    push_rec(
        &mut buf,
        TAG_MOD_MAIN,
        &[&m.spec.name, m.spec.doc.as_deref().unwrap_or("")],
    )?;
    push_cap_pills(&mut buf, &m.effective_spec.capabilities)?;
    let b = &m.effective_spec.budget;
    if b.max_wasm_bytes.is_some()
        || b.max_arena_bytes.is_some()
        || b.max_fuel.is_some()
        || !m.policies.is_empty()
    {
        push_rec(&mut buf, TAG_PILLS_NEXT, &[])?;
        if let Some(w) = b.max_wasm_bytes {
            push_rec(&mut buf, TAG_CAP_PILL, &["l", &format!("Wasm ≤ {w} B")])?;
        }
        if let Some(a) = b.max_arena_bytes {
            push_rec(&mut buf, TAG_CAP_PILL, &["l", &format!("Memory ≤ {a} B")])?;
        }
        if let Some(f) = b.max_fuel {
            push_rec(&mut buf, TAG_CAP_PILL, &["l", &format!("Fuel ≤ {f}")])?;
        }
        for pol in &m.policies {
            push_rec(&mut buf, TAG_CAP_PILL, &["o", &format!("policy: {pol}")])?;
        }
    }
    push_rec(&mut buf, TAG_PILLS_CLOSE, &[])?;

    encode_deps_consts_diagrams(&mut buf, &m.spec)?;
    if !m.spec.exports.is_empty() {
        push_rec(&mut buf, TAG_FNS_HEAD, &[])?;
        for exp in &m.spec.exports {
            encode_export_card(&mut buf, exp, &m.spec.scenarios)?;
        }
    }
    Ok(buf)
}

fn encode_deps_consts_diagrams(buf: &mut Vec<u8>, spec: &Spec) -> Result<(), String> {
    if !spec.deps.is_empty() {
        push_rec(buf, TAG_SEC_TABLE_OPEN, &["d"])?;
        for dep in &spec.deps {
            let allow = match &dep.allow {
                None => "full plate".to_owned(),
                Some(set) if set.is_empty() => "none (pure)".to_owned(),
                Some(set) => set
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            push_rec(
                buf,
                TAG_TABLE_ROW3,
                &[&dep.plate, &allow, dep.hash.as_deref().unwrap_or("—"), "1"],
            )?;
        }
        push_rec(buf, TAG_TABLE_CLOSE, &[])?;
    }
    if !spec.constants.is_empty() {
        push_rec(buf, TAG_SEC_TABLE_OPEN, &["c"])?;
        for (k, v) in &spec.constants {
            push_rec(buf, TAG_TABLE_ROW2, &[k, &v.to_string()])?;
        }
        push_rec(buf, TAG_TABLE_CLOSE, &[])?;
    }
    for sc in &spec.scenarios {
        match sc {
            Scenario::Topology(top) => {
                let mut body = String::from("flowchart LR\n");
                for edge in &top.edges {
                    let lbl = match &edge.allow {
                        None => "all".to_owned(),
                        Some(set) if set.is_empty() => "none".to_owned(),
                        Some(set) => set
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", "),
                    };
                    let _ = writeln!(
                        body,
                        "  n_{}[\"{}\"] -->|{}| n_{}[\"{}\"]",
                        edge.from.replace('/', "__"),
                        edge.from,
                        lbl,
                        edge.to.replace('/', "__"),
                        edge.to
                    );
                }
                push_rec(buf, TAG_MERMAID, &["t", "", &body])?;
            }
            Scenario::Sequence(seq) => encode_sequence_diagram(buf, seq)?,
            _ => {}
        }
    }
    Ok(())
}

fn encode_sequence_diagram(buf: &mut Vec<u8>, seq: &SequenceScenario) -> Result<(), String> {
    let mut body = String::from("sequenceDiagram\n");
    for step in &seq.steps {
        let args = step
            .args
            .iter()
            .map(fmt_case_val)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(body, "  Client->>Service: {}({args})", step.callee);
        if let Some(ret) = &step.expected_return {
            let _ = writeln!(body, "  Service-->>Client: {}", fmt_case_val(ret));
        }
    }
    push_rec(
        buf,
        TAG_MERMAID,
        &["s", seq.label.as_deref().unwrap_or("Sequence"), &body],
    )
}

fn encode_export_card(
    buf: &mut Vec<u8>,
    exp: &ExportSpec,
    scenarios: &[Scenario],
) -> Result<(), String> {
    push_rec(buf, TAG_FN_START, &[&exp.name])?;
    for (i, p) in exp.params.iter().enumerate() {
        let first = if i == 0 { "1" } else { "0" };
        push_rec(buf, TAG_FN_PARAM, &[first, &p.name, &p.ty.to_string()])?;
    }
    push_rec(
        buf,
        TAG_FN_SIG_END,
        &[&exp.ret.to_string(), exp.doc.as_deref().unwrap_or("")],
    )?;
    if exp.params.iter().any(|p| p.doc.is_some()) {
        push_rec(buf, TAG_SEC_TABLE_OPEN, &["p"])?;
        for p in &exp.params {
            push_rec(
                buf,
                TAG_TABLE_ROW3,
                &[
                    &p.name,
                    &p.ty.to_string(),
                    p.doc.as_deref().unwrap_or("—"),
                    "0",
                ],
            )?;
        }
        push_rec(buf, TAG_TABLE_CLOSE, &[])?;
    }
    if !exp.requires.is_empty() || !exp.ensures.is_empty() {
        push_rec(buf, TAG_LIST_OPEN, &["c"])?;
        for req in &exp.requires {
            push_rec(buf, TAG_LIST_ITEM, &["r", &format_expr(req)])?;
        }
        for ens in &exp.ensures {
            push_rec(buf, TAG_LIST_ITEM, &["e", &format_expr(ens)])?;
        }
        push_rec(buf, TAG_LIST_CLOSE, &[])?;
    }
    encode_export_scenarios(buf, exp, scenarios)?;
    push_rec(buf, TAG_FN_END, &[])
}

fn encode_export_scenarios(
    buf: &mut Vec<u8>,
    exp: &ExportSpec,
    scenarios: &[Scenario],
) -> Result<(), String> {
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut props: Vec<String> = Vec::new();
    let mut sims: Vec<String> = Vec::new();
    let mut fsms: Vec<String> = Vec::new();

    for sc in scenarios {
        match sc {
            Scenario::AssertEq {
                callee,
                args,
                expected,
                ..
            } if callee == &exp.name => {
                let a = args
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                rows.push((a, expected.to_string()));
            }
            Scenario::TypedCall(tc) if tc.callee == exp.name => {
                let a = tc
                    .args
                    .iter()
                    .map(fmt_case_val)
                    .collect::<Vec<_>>()
                    .join(", ");
                let ret = tc
                    .expected_return
                    .as_ref()
                    .map_or_else(|| "unit".to_owned(), fmt_case_val);
                rows.push((a, ret));
            }
            Scenario::Property(prop) if prop.callee == exp.name => {
                let args = prop
                    .args
                    .iter()
                    .map(format_expr)
                    .collect::<Vec<_>>()
                    .join(", ");
                props.push(format!(
                    "{} runs ({} in {}..={}): {}({args}) == {}",
                    prop.seeds,
                    prop.var,
                    prop.lo,
                    prop.hi,
                    prop.callee,
                    format_expr(&prop.expected)
                ));
            }
            Scenario::AlgebraicProperty(ap) => {
                let lhs = format_expr(&ap.lhs);
                let rhs = format_expr(&ap.rhs);
                if lhs.contains(&exp.name) || rhs.contains(&exp.name) {
                    props.push(format!("{} runs: {lhs} {:?} {rhs}", ap.seeds, ap.op));
                }
            }
            Scenario::Simulate(sim) if sim.callee == exp.name => {
                let a = sim
                    .args
                    .iter()
                    .map(fmt_case_val)
                    .collect::<Vec<_>>()
                    .join(", ");
                sims.push(format!(
                    "{} seeds (start {}): {}({a}) {:?} {}",
                    sim.seeds,
                    sim.seed_start,
                    sim.callee,
                    sim.op,
                    fmt_case_val(&sim.expected)
                ));
            }
            Scenario::StateMachine(sm) if sm.callee == exp.name => {
                let mut m = String::from("stateDiagram-v2\n");
                for init in &sm.initial_states {
                    let _ = writeln!(m, "  [*] --> {init}");
                }
                for tr in &sm.transitions {
                    let _ = writeln!(m, "  {} --> {} : {}", tr.from, tr.to, tr.event);
                }
                for term in &sm.terminal_states {
                    let _ = writeln!(m, "  {term} --> [*]");
                }
                fsms.push(m);
            }
            _ => {}
        }
    }

    write_export_scenario_sections(buf, &rows, &props, &sims, &fsms)
}

fn write_export_scenario_sections(
    buf: &mut Vec<u8>,
    rows: &[(String, String)],
    props: &[String],
    sims: &[String],
    fsms: &[String],
) -> Result<(), String> {
    if !rows.is_empty() {
        push_rec(buf, TAG_SEC_TABLE_OPEN, &["e"])?;
        for (a, r) in rows {
            push_rec(buf, TAG_TABLE_ROW2, &[a, r])?;
        }
        push_rec(buf, TAG_TABLE_CLOSE, &[])?;
    }
    if !props.is_empty() {
        push_rec(buf, TAG_LIST_OPEN, &["f"])?;
        for p in props {
            push_rec(buf, TAG_LIST_ITEM, &["", p])?;
        }
        push_rec(buf, TAG_LIST_CLOSE, &[])?;
    }
    if !sims.is_empty() {
        push_rec(buf, TAG_LIST_OPEN, &["s"])?;
        for s in sims {
            push_rec(buf, TAG_LIST_ITEM, &["", s])?;
        }
        push_rec(buf, TAG_LIST_CLOSE, &[])?;
    }
    for fsm in fsms {
        push_rec(buf, TAG_MERMAID, &["f", "", fsm])?;
    }
    Ok(())
}

fn fmt_case_val(cv: &CaseValue) -> String {
    match cv {
        CaseValue::Val(v) => v.to_string(),
        CaseValue::FileBytes(p) => format!("@file({p:?})"),
    }
}
