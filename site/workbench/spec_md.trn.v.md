# site_workbench/spec_md

Pure-Terrane, XSS-safe VerifiedMark `.trn.v.md` Markdown renderer (`render_spec_markdown`) and
structured metadata extractor (`extract_spec_meta_json`) for the Interactive Workbench, including
inline SVG rendering for executable Mermaid `stateDiagram-v2` and `sequenceDiagram` blocks.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Overflow: checked

## Behavior

### `extract_spec_meta_json(markdown: bytes) -> bytes`

Extracts `{"name":"...","permissions":[...],"limits":[...],"functions":[...]}` JSON metadata from
a VerifiedMark `.trn.v.md` specification.

- Returns `len(result) >= 2`

| markdown | returns |
| --- | --- |
| "# demo\n" | "{\"name\":\"demo\",\"permissions\":[],\"limits\":[],\"functions\":[]}" |

### `render_spec_markdown(markdown: bytes) -> bytes`

Renders a VerifiedMark `.trn.v.md` document into XSS-safe HTML with styled function signatures
(`md-fn-sig`), capability/contract tags (`md-tag-*`), pipe tables (`md-table`), fenced code blocks,
and inline SVG Mermaid `stateDiagram-v2` / `sequenceDiagram` diagrams.

- Returns `len(result) >= 0`

| markdown | returns |
| --- | --- |
| "# demo\n" | "<h1>demo</h1>\n" |
