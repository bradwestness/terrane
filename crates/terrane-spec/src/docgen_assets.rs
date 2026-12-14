//! Static CSS, inline Lucide SVG icons, client-side search/Mermaid scripts,
//! and HTML escaping utilities for `terrane doc`.

use std::fmt::Write;

pub(crate) const ICON_BOOK: &str = r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20"/></svg>"#;
pub(crate) const ICON_LAYERS: &str = r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/></svg>"#;
pub(crate) const ICON_SHIELD: &str = r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/></svg>"#;
pub(crate) const ICON_SEARCH: &str = r#"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>"#;

pub(crate) const DOC_STYLE_CSS: &str = r":root{--bg:#0d1117;--panel:#161b22;--border:#30363d;--fg:#e6edf3;--muted:#8b949e;--accent:#3fb950;--blue:#58a6ff;--purple:#bc8cff;--amber:#d29922;--code-bg:#0a0e14}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.6 -apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif}
a{color:var(--blue);text-decoration:none}a:hover{text-decoration:underline}
code,pre{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:13px}
.layout{display:grid;grid-template-columns:270px minmax(0,1fr);min-height:100vh}
.sidebar{background:var(--panel);border-right:1px solid var(--border);padding:20px 16px;position:sticky;top:0;height:100vh;overflow-y:auto}
.brand{display:flex;align-items:center;gap:8px;font-weight:700;font-size:16px;color:var(--fg);margin-bottom:16px}
.brand-badge{background:rgba(63,185,80,.15);color:var(--accent);border:1px solid rgba(63,185,80,.35);padding:1px 7px;border-radius:999px;font-size:11px;font-weight:600}
.search-box{display:flex;align-items:center;gap:8px;background:var(--bg);border:1px solid var(--border);border-radius:8px;padding:6px 10px;margin-bottom:16px;color:var(--muted)}
.search-box input{background:transparent;border:0;outline:0;color:var(--fg);width:100%;font-size:13px}
.side-h{font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted);margin:14px 0 6px}
.nav-list{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:2px}
.nav-list a{display:block;padding:4px 8px;border-radius:6px;color:var(--fg);font-size:13px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.nav-list a:hover,.nav-list a.active{background:rgba(88,166,255,.12);color:var(--blue);text-decoration:none}
.main{padding:32px 44px;max-width:1020px;width:100%}
h1{font-size:28px;margin:0 0 8px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace}
h2{font-size:18px;margin:28px 0 12px;padding-bottom:6px;border-bottom:1px solid var(--border);display:flex;align-items:center;gap:8px}
h3{font-size:15px;margin:0 0 8px}
.lead{color:#c9d1d9;margin:0 0 18px}
.pills{display:flex;flex-wrap:wrap;gap:6px;margin:10px 0 18px}
.pill{display:inline-flex;align-items:center;gap:5px;padding:2px 9px;border-radius:999px;font-size:12px;border:1px solid var(--border);background:var(--panel);color:var(--fg)}
.pill-pure{border-color:rgba(63,185,80,.4);color:var(--accent);background:rgba(63,185,80,.1)}
.pill-cap{border-color:rgba(88,166,255,.4);color:var(--blue);background:rgba(88,166,255,.1)}
.pill-limit{border-color:rgba(210,153,34,.4);color:var(--amber);background:rgba(210,153,34,.08)}
.pill-policy{border-color:rgba(188,140,255,.4);color:var(--purple);background:rgba(188,140,255,.1)}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(290px,1fr));gap:14px}
.card{background:var(--panel);border:1px solid var(--border);border-radius:10px;padding:14px 16px}
.card p{margin:6px 0 0;color:var(--muted);font-size:13px}
.fn-card{background:var(--panel);border:1px solid var(--border);border-radius:10px;padding:16px 18px;margin-bottom:16px}
.sig{background:var(--code-bg);border:1px solid var(--border);border-radius:8px;padding:10px 14px;overflow-x:auto;color:#d2a8ff;margin:0 0 10px}
.sig .fn-name{color:#79c0ff;font-weight:700}.sig .ty{color:#3fb950}
.fn-doc{margin:0 0 12px;color:#c9d1d9}
.sub-h{font-size:12px;text-transform:uppercase;letter-spacing:.06em;color:var(--muted);margin:14px 0 6px}
table{width:100%;border-collapse:collapse;font-size:13px;margin:6px 0 12px}
th,td{border:1px solid var(--border);padding:6px 10px;text-align:left;vertical-align:top}
th{background:rgba(255,255,255,.03);color:var(--muted);font-weight:600}
.contract-list{list-style:none;margin:0 0 10px;padding:0;display:flex;flex-direction:column;gap:5px}
.contract-list li{background:var(--code-bg);border:1px solid var(--border);border-radius:6px;padding:6px 10px;font-size:13px}
.kw-req{color:var(--amber);font-weight:600;margin-right:6px}.kw-ens{color:var(--accent);font-weight:600;margin-right:6px}
pre.mermaid{background:#0b1017;border:1px solid var(--border);border-radius:8px;padding:14px;overflow-x:auto}
@media(max-width:860px){.layout{grid-template-columns:1fr}.sidebar{position:static;height:auto;border-right:0;border-bottom:1px solid var(--border)}.main{padding:20px}}";

pub(crate) const SEARCH_SCRIPT: &str = r"<script>
const q=document.getElementById('q');
if(q){
  document.addEventListener('keydown',e=>{if(e.key==='/'&&document.activeElement!==q){e.preventDefault();q.focus();}});
  q.addEventListener('input',()=>{
    const needle=q.value.trim().toLowerCase();
    document.querySelectorAll('[data-search]').forEach(el=>{
      el.style.display=!needle||el.dataset.search.includes(needle)?'':'none';
    });
  });
}
</script>";

pub(crate) const MERMAID_SCRIPT: &str = r#"<script type="module">
if(document.querySelector('pre.mermaid')){
  const m=await import('https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs');
  m.default.initialize({startOnLoad:true,theme:'dark',securityLevel:'strict'});
}
</script>"#;

pub(crate) fn write_head(out: &mut String, title: &str, css_href: &str) {
    let _ = write!(
        out,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><link rel=\"stylesheet\" href=\"{}\"></head><body>",
        esc(title),
        esc(css_href)
    );
}

pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}
