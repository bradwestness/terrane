# Pave (`plates/ext/pave/`)

**Pave** is the paved path for building compile-time verified MVC / hypermedia web applications in Terrane.

It pairs Terrane's compile-time verified multi-format templates (`views/*.{html,xml,rss,atom,svg,txt,md,json}`) and BLAKE3-fingerprinted static assets (`## Assets`) with four focused, Z3-verified `Only: alloc` modules:

| Module | Purpose |
| :--- | :--- |
| [`page.trn.v.md`](page.trn.v.md) | `html_ok`, `partial_ok`, `xml_ok`, `rss_ok`, `page_or_partial`, `redirect_see_other`, `redirect_smart`, `route_path`, `query_or`, `form_or` |
| [`hx.trn.v.md`](hx.trn.v.md) | HTMX request inspection (`is_hx_request`, `is_hx_boosted`, `hx_target_header`, `hx_trigger_id`) and `HX-*` response headers (`hx_redirect`, `hx_with_trigger`, `hx_with_reswap`, `hx_with_retarget`, `hx_with_push_url`) |
| [`attrs.trn.v.md`](attrs.trn.v.md) | Z3-verified `hx-*` attribute builders over `std/html/builder::HtmlBuilder` with cross-plate `## Invariants` |
| [`dev.trn.v.md`](dev.trn.v.md) | `terrane dev` browser live-reload endpoint (`/__dev/boot`) and reload script helpers |

## Documentation & Examples

- **Full Guide:** [`docs/Pave-Web-Framework.md`](../../../docs/Pave-Web-Framework.md)
- **Full-Stack Notes App (Pave + SQLite + CLI + JSON API):** [`examples/notes/`](../../../examples/notes/) (`views/*.html` + `assets/` + `ext/pave/page` + embedded SQLite 3.55.0 + JSON REST API + CLI)
- **Polyglot Full-Text Search UI:** [`examples/polyglot/`](../../../examples/polyglot/) (`views/*.html` + `assets/` + AOT-compiled Rust `fst` + Snowball + BM25 search engine)
- **Weather Dashboard:** [`examples/weather/`](../../../examples/weather/) (`views/*.{html,xml}` + `assets/` + `ext/pave/{page,hx,dev}` + `ext/http/{client,middleware,server}` + `ext/storage/cache`)

## Verify & Test

```bash
terrane verify plates/ext/pave
terrane test plates/ext/pave
```
