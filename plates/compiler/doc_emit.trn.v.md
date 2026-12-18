# compiler/doc_emit

Renders Rustdoc-style static HTML/CSS API documentation (`terrane doc`) and OpenAPI 3.1 + JSON Schema 2020-12 documents (`terrane openapi`) directly from parsed `.trn.v.md` spec streams, with Z3-verified bounds safety and strict HTML/JSON escaping.

## Dependencies
- `std` (allow: `pure`)

## Limits
- Wasm size: <= 56 KB
- Overflow: checked

## Behavior

### `emit_doc_css() -> bytes`

Returns the complete CSS stylesheet (`style.css`) used by `terrane doc` pages, including light/dark theme variables (`prefers-color-scheme` + `[data-theme]`) and custom themed thin scrollbars.

- Returns `len(result) > 0`

### `escape_html(src: bytes) -> bytes`

HTML-escapes `&`, `<`, `>`, `"`, and `'` into entity references while preserving all other bytes verbatim.

- Given `len(src) <= 11184810`
- Returns `len(result) >= len(src)`

| src | returns |
| --- | --- |
| "" | "" |
| "hello" | "hello" |
| "<script>alert(1)</script>" | "&lt;script&gt;alert(1)&lt;/script&gt;" |
| "a&b\"c'd" | "a&amp;b&quot;c&#39;d" |

#### Fuzz (30 runs, `s`: ascii(0..=64))
- `len(escape_html(s)) >= len(s)`

### `render_index_html(tlv: bytes) -> bytes`

Renders the searchable `index.html` landing page (sidebar with optional logo, light/dark theme toggle, project-site link, Lucide SVG icons, Plate cards, Terrane cards, filter script, and versioned footer) from a TLV-encoded index stream (supporting optional `TAG_VERSION = 25` and `TAG_LOGO = 26`).

- Returns `len(result) > 0`

| tlv | returns |
| --- | --- |
| b"\x01\x01\xff" | b"\x00" |

### `render_module_from_spec(spec_src: bytes, spec_buf: buf, meta_tlv: bytes) -> bytes`

Renders a Terrane documentation page (`modules/<slug>.html`) directly from raw `.trn.v.md` source bytes, `spec_parser.wasm`'s flat 6-word record buffer (with effective policy-composed header words `4..8`), and a compact sidebar/policy/version/logo metadata TLV stream (supporting optional `TAG_VERSION = 25` and `TAG_LOGO = 26`).

- Returns `len(result) > 0`

| spec_src | spec_buf | meta_tlv | returns |
| --- | --- | --- | --- |
| "" | [] | b"\x63" | b"\x00" |

### `emit_openapi_json(spec_src: bytes, spec_buf: buf) -> bytes`

Emits an OpenAPI 3.1.0 + JSON Schema 2020-12 JSON document directly from raw `.trn.v.md` source bytes and `spec_parser.wasm`'s flat 6-word record buffer (`## Routes`, `## Behavior` docstrings/params/contracts, `#### Scenario:` request bodies & HTTP status codes, `## Permissions`, and `## Limits`). Returns empty bytes if `spec_buf` is invalid or declares zero `## Routes`.

- Returns `len(result) >= 0`

| spec_src | spec_buf | returns |
| --- | --- | --- |
| "# empty\n" | [0, 0, 2, 7, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "" |
