# site_workbench

Pure-Terrane, Z3-verified (`Only: alloc`) browser WebAssembly core for the Interactive Workbench
at **`terrane.westness.cc`**, replacing `site/playground-permalink.js`, `site/wasm-syntax.js`,
and `site/markdown-render.js` with a single compiled `wasm/workbench_core.wasm` module:
- `site_workbench/permalink` — RFC 1951 raw DEFLATE + RFC 4648 base64url `#code=...` URL codec
  with strict 64 KiB decompression-bomb ceiling (`std/compress/deflate`, `std/crypto/encoding`)
- `site_workbench/syntax` — live line-aligned syntax highlighters for `.trn`, VerifiedMark
  `.trn.v.md`, `SMT-LIB2`, and `.wit` plus spec boundary diagnostic line mapping
- `site_workbench/spec_md` — XSS-safe VerifiedMark `.trn.v.md` renderer with styled contracts,
  example tables, inline Mermaid `stateDiagram-v2` / `sequenceDiagram` SVG diagrams, and metadata
  JSON extraction
- `site_workbench/main` — unified WebAssembly export facade loaded via `terrane.boot.mjs`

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

## Entrypoint
- `main::render_spec_markdown`

## Limits
- Wasm size: <= 160 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Max file lines: <= 1,200
- Overflow: checked
