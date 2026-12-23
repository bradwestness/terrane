# cli/plate/assets_synth

Compile-time static asset bundler for Plates declaring `## Assets` in `_plate.trn.v.md`.
Walks each mounted asset directory deterministically, computes 8-hex-char BLAKE3 content
fingerprints, infers MIME types, and synthesizes an in-memory, Z3-verifiable `<plate>/assets`
Terrane module + virtual `.trn.v.md` spec exposing `url`, `inline`, `etag`, `mime`, and `serve`
(with `ETag`, `304 Not Modified`, and `Cache-Control: public, max-age=31536000, immutable`).

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `mime_for_path(path: bytes) -> bytes`

Infers the HTTP `Content-Type` header value from a file path's lowercase extension (`.css`, `.svg`,
`.js`, `.mjs`, `.html`, `.json`, `.txt`, `.png`, `.jpg`, `.jpeg`, `.webp`, `.ico`, `.woff2`,
`.wasm`), defaulting to `"application/octet-stream"`.

| path | returns |
| --- | --- |
| "app.css" | "text/css; charset=utf-8" |
| "icons/sun.svg" | "image/svg+xml" |
| "htmx.min.js" | "application/javascript; charset=utf-8" |
| "logo.png" | "image/png" |
| "data.bin" | "application/octet-stream" |

### `fingerprint_url(url_prefix: bytes, rel_path: bytes, hash8: bytes) -> bytes`

Builds a content-fingerprinted static URL by inserting `.<hash8>` before the final extension of
`rel_path` (or appending it when no extension is present).

| url_prefix | rel_path | hash8 | returns |
| --- | --- | --- | --- |
| "/static/" | "app.css" | "a1b2c3d4" | "/static/app.a1b2c3d4.css" |
| "/static/" | "icons/sun.svg" | "deadbeef" | "/static/icons/sun.deadbeef.svg" |
| "/static/" | "LICENSE" | "01234567" | "/static/LICENSE.01234567" |

### `manifest_has_assets(mbuf: buf) -> bool`

Returns `true` iff parsed `_plate.trn.v.md` buffer `mbuf` declares at least one `## Assets` mount
(`REC_ASSET = 46`).

### `first_embed_url_prefix(mraw: bytes, mbuf: buf) -> bytes`

Returns the URL prefix of the first `(embed)` `## Assets` mount in `_plate.trn.v.md` (defaulting
to `"/static/"` when none is declared).

- Returns `len(result) >= 1`

### `plate_has_client_artifacts(plate_dir: bytes) -> bool`

Returns `true` iff `<plate_dir>/.trn/build/client` contains at least one compiled browser `.wasm`
or `.mjs` artifact.

- Unchecked: `filesystem directory inspection for auto-built client artifacts`

### `synthesize_assets_spec(ns: bytes) -> bytes`

Returns the canonical virtual `.trn.v.md` specification bytes for synthesized module `ns`
(`Only: alloc`, exporting `url`, `inline`, `etag`, `mime`, and `serve`).

### `synthesize_assets_module(ns: bytes, plate_dir: bytes, mraw: bytes, mbuf: buf) -> bytes`

Reads all declared `## Assets` directories under `plate_dir` in deterministic sorted order and
emits a complete, Z3-verifiable Terrane `.trn` module implementing `url`, `inline`, `etag`, `mime`,
and `serve` (or empty bytes if no assets are declared or an asset exceeds size limits).
