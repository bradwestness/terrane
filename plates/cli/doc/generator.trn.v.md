# cli/doc/generator

Self-hosted static HTML API documentation generator (`terrane doc`). Discovers `_plate.trn.v.md`
manifests and `*.trn.v.md` specs under `in_prefix` via `std/fs/file`, parses every spec via
`compiler/spec_parser`, composes ancestor Plate capability/budget ceilings via
`compiler/plate_linker`, renders `style.css`, `index.html`, and `modules/<slug>.html` via
`compiler/doc_emit`, and writes all output files under `out_prefix`.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `namespace_to_slug(ns: bytes) -> bytes`

Converts a hierarchical module namespace into a filesystem-safe HTML filename slug (`/` becomes `__`; non-alphanumeric bytes other than `_` and `-` become `-`).

- Given `len(ns) <= 4096`
- Returns `len(result) >= len(ns) and len(result) <= len(ns) * 2`

| ns | returns |
| --- | --- |
| "ring_math" | "ring_math" |
| "compiler/doc_emit" | "compiler__doc_emit" |
| "std/core/cursor" | "std__core__cursor" |
| "a.b c" | "a-b-c" |
| "" | "" |

### `generate_docs(in_prefix: bytes, out_prefix: bytes, version: bytes, logo_name: bytes) -> bytes`

Walks `in_prefix` in the capability-confined filesystem, generates `style.css`, `index.html`, and per-Terrane `modules/<slug>.html` pages under `out_prefix` (embedding optional `version` via `TAG_VERSION = 25` and optional `logo_name` via `TAG_LOGO = 26`), and returns `[0, u32_le(modules), u32_le(plates), u32_le(functions)]` on success or `[1, utf8_error...]` on failure.

- Given `len(in_prefix) <= 256 and len(out_prefix) <= 256 and len(version) <= 64 and len(logo_name) <= 64`
- Returns `len(result) >= 1`

| in_prefix | out_prefix | version | logo_name | returns |
| --- | --- | --- | --- | --- |
| "empty" | "out" | "0.1.0" | "" | b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" |
| "empty" | "out" | "0.1.0" | "logo.png" | b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" |
