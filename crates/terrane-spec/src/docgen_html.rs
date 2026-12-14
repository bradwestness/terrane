//! HTML renderer for Terrane's Rustdoc-style static API documentation (`terrane doc`).

use crate::ast::{Budget, CapabilityPolicy, Scenario, SequenceScenario, Spec};
use crate::docgen::DocModule;
use crate::docgen_assets::{
    ICON_BOOK, ICON_LAYERS, ICON_SEARCH, ICON_SHIELD, MERMAID_SCRIPT, SEARCH_SCRIPT, esc,
    write_head,
};
use crate::docgen_export::{fmt_case_val, render_export_card};
use crate::plate::PlateManifest;
use std::fmt::Write;

pub(crate) fn render_index_html(plates: &[PlateManifest], modules: &[DocModule]) -> String {
    let mut out = String::new();
    write_head(&mut out, "Terrane API Documentation", "style.css");
    out.push_str(r#"<div class="layout"><aside class="sidebar">"#);
    let _ = write!(
        out,
        r#"<a class="brand" href="index.html">{ICON_BOOK} Terrane Docs <span class="brand-badge">.trn.md</span></a>"#
    );
    let _ = write!(
        out,
        r#"<label class="search-box">{ICON_SEARCH}<input id="q" type="search" placeholder="Filter modules &amp; functions (/)"></label>"#
    );
    out.push_str(r#"<div class="side-h">Modules</div><ul class="nav-list">"#);
    for m in modules {
        let _ = write!(
            out,
            r#"<li><a href="modules/{}.html">{}</a></li>"#,
            esc(&m.slug),
            esc(&m.spec.name)
        );
    }
    out.push_str(r#"</ul></aside><main class="main">"#);
    out.push_str("<h1>Terrane API Reference</h1>");
    let total_fns: usize = modules.iter().map(|m| m.spec.exports.len()).sum();
    let _ = write!(
        out,
        r#"<p class="lead">Generated directly from Executable Markdown (<code>.trn.md</code>) boundary specs — {} modules, {} Plates, and {} verified functions.</p>"#,
        modules.len(),
        plates.len(),
        total_fns
    );
    render_plate_cards(&mut out, plates);
    render_module_cards(&mut out, modules);
    out.push_str("</main></div>");
    out.push_str(SEARCH_SCRIPT);
    out.push_str("</body></html>");
    out
}

fn render_plate_cards(out: &mut String, plates: &[PlateManifest]) {
    if plates.is_empty() {
        return;
    }
    let _ = write!(out, "<h2>{ICON_LAYERS} Plates</h2><div class=\"grid\">");
    for pl in plates {
        let _ = write!(
            out,
            r#"<div class="card" data-search="{}"><h3><code>{}</code></h3>"#,
            esc(&pl.name.to_ascii_lowercase()),
            esc(&pl.name)
        );
        render_cap_pills(out, &pl.capabilities);
        if !pl.includes.is_empty() {
            let inc = pl.includes.join(", ");
            let _ = write!(out, "<p>Includes: <code>{}</code></p>", esc(&inc));
        }
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

fn render_module_cards(out: &mut String, modules: &[DocModule]) {
    let _ = write!(out, "<h2>{ICON_BOOK} Modules</h2><div class=\"grid\">");
    for m in modules {
        let fn_names: String = m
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
        .to_ascii_lowercase();
        let _ = write!(
            out,
            r#"<div class="card" data-search="{}"><h3><a href="modules/{}.html"><code>{}</code></a></h3>"#,
            esc(&hay),
            esc(&m.slug),
            esc(&m.spec.name)
        );
        if let Some(doc) = &m.spec.doc {
            let first = doc.split('\n').next().unwrap_or(doc);
            let _ = write!(out, "<p>{}</p>", esc(first));
        }
        render_cap_pills(out, &m.effective_spec.capabilities);
        let _ = write!(
            out,
            "<p>{} exported function(s)</p></div>",
            m.spec.exports.len()
        );
    }
    out.push_str("</div>");
}

pub(crate) fn render_module_html(m: &DocModule, all_modules: &[DocModule]) -> String {
    let mut out = String::new();
    let title = format!("{} — Terrane Docs", m.spec.name);
    write_head(&mut out, &title, "../style.css");
    out.push_str(r#"<div class="layout"><aside class="sidebar">"#);
    let _ = write!(
        out,
        r#"<a class="brand" href="../index.html">{ICON_BOOK} Terrane Docs</a>"#
    );

    if !m.spec.exports.is_empty() {
        out.push_str(r#"<div class="side-h">Functions</div><ul class="nav-list">"#);
        for exp in &m.spec.exports {
            let _ = write!(
                out,
                r##"<li><a href="#fn.{}">{}</a></li>"##,
                esc(&exp.name),
                esc(&exp.name)
            );
        }
        out.push_str("</ul>");
    }

    out.push_str(r#"<div class="side-h">All Modules</div><ul class="nav-list">"#);
    for other in all_modules {
        let cls = if other.slug == m.slug {
            " class=\"active\""
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<li><a{cls} href="{}.html">{}</a></li>"#,
            esc(&other.slug),
            esc(&other.spec.name)
        );
    }
    out.push_str(r#"</ul></aside><main class="main">"#);

    let _ = write!(out, "<h1>{}</h1>", esc(&m.spec.name));
    if let Some(doc) = &m.spec.doc {
        let _ = write!(out, r#"<p class="lead">{}</p>"#, esc(doc));
    }

    let _ = write!(out, "<h2>{ICON_SHIELD} Permissions &amp; Limits</h2>");
    render_cap_pills(&mut out, &m.effective_spec.capabilities);
    render_budget_pills(&mut out, &m.effective_spec.budget, &m.policies);

    render_deps_and_consts(&mut out, &m.spec);
    render_top_level_diagrams(&mut out, &m.spec);

    if !m.spec.exports.is_empty() {
        out.push_str("<h2>Functions</h2>");
        for exp in &m.spec.exports {
            render_export_card(&mut out, exp, &m.spec.scenarios);
        }
    }

    out.push_str("</main></div>");
    out.push_str(MERMAID_SCRIPT);
    out.push_str("</body></html>");
    out
}

fn render_deps_and_consts(out: &mut String, spec: &Spec) {
    if !spec.deps.is_empty() {
        out.push_str("<h2>Dependencies</h2><table><thead><tr><th>Plate</th><th>Attenuation</th><th>Hash Pin</th></tr></thead><tbody>");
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
            let pin = dep.hash.as_deref().unwrap_or("—");
            let _ = write!(
                out,
                "<tr><td><code>{}</code></td><td><code>{}</code></td><td><code>{}</code></td></tr>",
                esc(&dep.plate),
                esc(&allow),
                esc(pin)
            );
        }
        out.push_str("</tbody></table>");
    }

    if !spec.constants.is_empty() {
        out.push_str(
            "<h2>Constants</h2><table><thead><tr><th>Name</th><th>Value</th></tr></thead><tbody>",
        );
        for (k, v) in &spec.constants {
            let _ = write!(
                out,
                "<tr><td><code>{}</code></td><td><code>{}</code></td></tr>",
                esc(k),
                esc(&v.to_string())
            );
        }
        out.push_str("</tbody></table>");
    }
}

fn render_top_level_diagrams(out: &mut String, spec: &Spec) {
    for sc in &spec.scenarios {
        match sc {
            Scenario::Topology(top) => {
                out.push_str("<h2>Topology</h2><pre class=\"mermaid\">flowchart LR\n");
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
                        out,
                        "  {}[\"{}\"] -->|{}| {}[\"{}\"]",
                        esc(&edge.from.replace('/', "_")),
                        esc(&edge.from),
                        esc(&lbl),
                        esc(&edge.to.replace('/', "_")),
                        esc(&edge.to)
                    );
                }
                out.push_str("</pre>");
            }
            Scenario::Sequence(seq) => {
                render_sequence_mermaid(out, seq);
            }
            _ => {}
        }
    }
}

fn render_sequence_mermaid(out: &mut String, seq: &SequenceScenario) {
    let title = seq.label.as_deref().unwrap_or("Sequence");
    let _ = writeln!(
        out,
        "<h2>Sequence: {}</h2><pre class=\"mermaid\">sequenceDiagram",
        esc(title)
    );
    for step in &seq.steps {
        let args = step
            .args
            .iter()
            .map(fmt_case_val)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "  Client->>Service: {}({})",
            esc(&step.callee),
            esc(&args)
        );
        if let Some(ret) = &step.expected_return {
            let _ = writeln!(out, "  Service-->>Client: {}", esc(&fmt_case_val(ret)));
        }
    }
    out.push_str("</pre>");
}

fn render_cap_pills(out: &mut String, caps: &CapabilityPolicy) {
    out.push_str("<div class=\"pills\">");
    if caps.has_allowlist && caps.allow.is_empty() {
        out.push_str("<span class=\"pill pill-pure\">pure (no effects)</span>");
    } else if !caps.allow.is_empty() {
        for eff in &caps.allow {
            let _ = write!(
                out,
                "<span class=\"pill pill-cap\">{}</span>",
                esc(&eff.to_string())
            );
        }
    } else {
        out.push_str("<span class=\"pill\">unrestricted</span>");
    }
    out.push_str("</div>");
}

fn render_budget_pills(out: &mut String, budget: &Budget, policies: &[String]) {
    if budget.max_wasm_bytes.is_none()
        && budget.max_arena_bytes.is_none()
        && budget.max_fuel.is_none()
        && policies.is_empty()
    {
        return;
    }
    out.push_str("<div class=\"pills\">");
    if let Some(w) = budget.max_wasm_bytes {
        let _ = write!(
            out,
            "<span class=\"pill pill-limit\">Wasm &le; {w} B</span>"
        );
    }
    if let Some(a) = budget.max_arena_bytes {
        let _ = write!(
            out,
            "<span class=\"pill pill-limit\">Memory &le; {a} B</span>"
        );
    }
    if let Some(f) = budget.max_fuel {
        let _ = write!(out, "<span class=\"pill pill-limit\">Fuel &le; {f}</span>");
    }
    for pol in policies {
        let _ = write!(
            out,
            "<span class=\"pill pill-policy\">policy: {}</span>",
            esc(pol)
        );
    }
    out.push_str("</div>");
}
