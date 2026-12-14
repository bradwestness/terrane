//! Per-function HTML card renderer for `terrane doc` (signatures, prose docs,
//! parameter tables, Z3 contracts, examples, fuzz properties, chaos simulations,
//! and Mermaid finite state machines).

use crate::ast::{CaseValue, ExportSpec, Scenario};
use crate::docgen_assets::esc;
use std::fmt::Write;
use terrane_ir::format_expr;

pub(crate) fn render_export_card(out: &mut String, exp: &ExportSpec, scenarios: &[Scenario]) {
    let _ = write!(
        out,
        r#"<section class="fn-card" id="fn.{}"><pre class="sig">fn <span class="fn-name">{}</span>("#,
        esc(&exp.name),
        esc(&exp.name)
    );
    for (i, p) in exp.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(
            out,
            "{}: <span class=\"ty\">{}</span>",
            esc(&p.name),
            esc(&p.ty.to_string())
        );
    }
    let _ = write!(
        out,
        ") -&gt; <span class=\"ty\">{}</span></pre>",
        esc(&exp.ret.to_string())
    );

    if let Some(doc) = &exp.doc {
        let _ = write!(out, r#"<p class="fn-doc">{}</p>"#, esc(doc));
    }

    if exp.params.iter().any(|p| p.doc.is_some()) {
        out.push_str("<div class=\"sub-h\">Parameters</div><table><thead><tr><th>Name</th><th>Type</th><th>Description</th></tr></thead><tbody>");
        for p in &exp.params {
            let _ = write!(
                out,
                "<tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>",
                esc(&p.name),
                esc(&p.ty.to_string()),
                esc(p.doc.as_deref().unwrap_or("—"))
            );
        }
        out.push_str("</tbody></table>");
    }

    if !exp.requires.is_empty() || !exp.ensures.is_empty() {
        out.push_str("<div class=\"sub-h\">Z3 Contracts</div><ul class=\"contract-list\">");
        for req in &exp.requires {
            let _ = write!(
                out,
                "<li><span class=\"kw-req\">Given</span><code>{}</code></li>",
                esc(&format_expr(req))
            );
        }
        for ens in &exp.ensures {
            let _ = write!(
                out,
                "<li><span class=\"kw-ens\">Returns</span><code>{}</code></li>",
                esc(&format_expr(ens))
            );
        }
        out.push_str("</ul>");
    }

    render_export_scenarios(out, exp, scenarios);
    out.push_str("</section>");
}

fn render_export_scenarios(out: &mut String, exp: &ExportSpec, scenarios: &[Scenario]) {
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut props: Vec<String> = Vec::new();
    let mut sims: Vec<String> = Vec::new();
    let mut fsm_blocks: Vec<String> = Vec::new();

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
                    "{} runs ({} in {}..={}): {}({}) == {}",
                    prop.seeds,
                    prop.var,
                    prop.lo,
                    prop.hi,
                    prop.callee,
                    args,
                    format_expr(&prop.expected)
                ));
            }
            Scenario::Simulate(sim) if sim.callee == exp.name => {
                let a = sim
                    .args
                    .iter()
                    .map(fmt_case_val)
                    .collect::<Vec<_>>()
                    .join(", ");
                sims.push(format!(
                    "{} seeds (start {}): {}({}) {:?} {}",
                    sim.seeds,
                    sim.seed_start,
                    sim.callee,
                    a,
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
                fsm_blocks.push(m);
            }
            _ => {}
        }
    }

    render_scenario_tables(out, &rows, &props, &sims, &fsm_blocks);
}

fn render_scenario_tables(
    out: &mut String,
    rows: &[(String, String)],
    props: &[String],
    sims: &[String],
    fsm_blocks: &[String],
) {
    if !rows.is_empty() {
        out.push_str("<div class=\"sub-h\">Examples</div><table><thead><tr><th>Arguments</th><th>Returns</th></tr></thead><tbody>");
        for (a, r) in rows {
            let _ = write!(
                out,
                "<tr><td><code>{}</code></td><td><code>{}</code></td></tr>",
                esc(a),
                esc(r)
            );
        }
        out.push_str("</tbody></table>");
    }
    if !props.is_empty() {
        out.push_str("<div class=\"sub-h\">Property Fuzzing</div><ul class=\"contract-list\">");
        for p in props {
            let _ = write!(out, "<li><code>{}</code></li>", esc(p));
        }
        out.push_str("</ul>");
    }
    if !sims.is_empty() {
        out.push_str("<div class=\"sub-h\">Chaos Simulation</div><ul class=\"contract-list\">");
        for s in sims {
            let _ = write!(out, "<li><code>{}</code></li>", esc(s));
        }
        out.push_str("</ul>");
    }
    for fsm in fsm_blocks {
        let _ = write!(
            out,
            "<div class=\"sub-h\">State Machine</div><pre class=\"mermaid\">{}</pre>",
            esc(fsm)
        );
    }
}

pub(crate) fn fmt_case_val(cv: &CaseValue) -> String {
    match cv {
        CaseValue::Val(v) => v.to_string(),
        CaseValue::FileBytes(p) => format!("@file({p:?})"),
    }
}
