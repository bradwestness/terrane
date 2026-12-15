# compiler/doc_emit

Renders Rustdoc-style static HTML and CSS API documentation (`terrane doc`) directly from compact TLV-encoded spec/plate streams, with Z3-verified bounds safety and strict HTML escaping.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 25,000
- Overflow: checked

## Functions

### `emit_doc_css() -> bytes`

Returns the complete CSS stylesheet (`style.css`) used by `terrane doc` pages.

#### Contracts
- Returns `len(result) > 0`

### `escape_html(src: bytes) -> bytes`

HTML-escapes `&`, `<`, `>`, `"`, and `'` into entity references while preserving all other bytes verbatim.

#### Contracts
- Given `len(src) <= 11184810`
- Returns `len(result) >= len(src)`

#### Examples
| src | returns |
| --- | --- |
| "" | "" |
| "hello" | "hello" |
| "<script>alert(1)</script>" | "&lt;script&gt;alert(1)&lt;/script&gt;" |
| "a&b\"c'd" | "a&amp;b&quot;c&#39;d" |

#### Property (30 runs, `s`: ascii len `0..=64`)
- `len(escape_html(s))` >= `len(s)`

### `render_index_html(tlv: bytes) -> bytes`

Renders the searchable `index.html` landing page (sidebar, Lucide SVG icons, Plate cards, Module cards, and filter script) from a TLV-encoded index stream.

#### Contracts
- Returns `len(result) > 0`

### `render_module_from_spec(spec_src: bytes, spec_buf: buf, meta_tlv: bytes) -> bytes`

Renders a module documentation page (`modules/<slug>.html`) directly from raw `.trn.md` source bytes, `spec_parser.wasm`'s flat 6-word record buffer (with effective policy-composed header words `4..8`), and a compact sidebar/policy metadata TLV stream.

#### Contracts
- Returns `len(result) > 0`
