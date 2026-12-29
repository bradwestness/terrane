# site_workbench/main

Unified pure-Terrane browser WebAssembly export facade (`site-dist/wasm/workbench_core.wasm`,
`Only: alloc`) exposing the VerifiedMark spec renderer, live syntax highlighters, diagnostic
boundary line locator, and `#code=...` DEFLATE+base64url permalink codec to the Interactive
Workbench via `terrane.boot.mjs`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `ext/slipform` (allow: `alloc`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `encode_permalink_json(payload_json: bytes) -> bytes`
Compresses `payload_json` into a `#code=<deflate-raw-base64url>` hash.
- Returns `len(result) == 0 or len(result) >= 6`

| payload_json | returns |
| --- | --- |
| "{\"v\":1,\"p\":\"a\"}" | "#code=AQ8A8P97InYiOjEsInAiOiJhIn0" |

### `decode_permalink_hash(hash: bytes) -> bytes`
Validates and inflates a `#code=...` hash back to JSON (<= 64 KiB).
- Returns `len(result) <= 65536`

| hash | returns |
| --- | --- |
| "#code=AQ8A8P97InYiOjEsInAiOiJhIn0" | "{\"v\":1,\"p\":\"a\"}" |

### `highlight_trn_lines(source: bytes, err_lines_csv: bytes) -> bytes`
Highlights `.trn` source into `pg-code-line` spans.
- Returns `len(result) >= 0`

| source | err_lines_csv | returns |
| --- | --- | --- |
| "(ret 1)" | "" | "<span class=\"pg-code-line\"><span class=\"tok-pun\">(</span><span class=\"tok-kw\">ret</span> <span class=\"tok-num\">1</span><span class=\"tok-pun\">)</span></span>" |

### `highlight_spec_lines(source: bytes, err_lines_csv: bytes) -> bytes`
Highlights VerifiedMark `.trn.v.md` source into `pg-code-line` spans.
- Returns `len(result) >= 0`

| source | err_lines_csv | returns |
| --- | --- | --- |
| "# demo" | "" | "<span class=\"pg-code-line\"><span class=\"tok-kw\"># </span><span class=\"tok-ty\">demo</span></span>" |

### `highlight_smt2(source: bytes) -> bytes`
Highlights SMT-LIB2 verification condition bundles.
- Returns `len(result) >= 0`

| source | returns |
| --- | --- |
| "(check-sat)" | "<span class=\"tok-pun\">(</span><span class=\"tok-kw\">check-sat</span><span class=\"tok-pun\">)</span>" |

### `highlight_wit(source: bytes) -> bytes`
Highlights generated `.wit` interfaces.
- Returns `len(result) >= 0`

| source | returns |
| --- | --- |
| "package a:b;" | "<span class=\"tok-kw\">package</span> a<span class=\"tok-pun\">:</span>b<span class=\"tok-pun\">;</span>" |

### `find_spec_boundary_line(spec_text: bytes, message: bytes) -> int`
Finds the 1-based spec line for a boundary verification failure message.
- Returns `result >= 1`

| spec_text | message | returns |
| --- | --- | --- |
| "# demo\n- Only: `pure`\n" | "capability" | 2 |

### `extract_spec_meta_json(markdown: bytes) -> bytes`
Extracts structured JSON metadata from a VerifiedMark `.trn.v.md` spec.
- Returns `len(result) >= 2`

| markdown | returns |
| --- | --- |
| "# demo\n" | "{\"name\":\"demo\",\"permissions\":[],\"limits\":[],\"functions\":[]}" |

### `render_spec_markdown(markdown: bytes) -> bytes`
Renders a VerifiedMark `.trn.v.md` spec into XSS-safe HTML with inline Mermaid SVGs.
- Returns `len(result) >= 0`

| markdown | returns |
| --- | --- |
| "# demo\n" | "<h1>demo</h1>\n" |
