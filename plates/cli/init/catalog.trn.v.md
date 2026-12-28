# cli/init/catalog

Self-hosted library catalog generator powering `terrane std list [filter] [--json]`
and MCP `terrane_std_catalog` across `std/`, `ext/`, and `ffi/`. Scans mounted `.trn.v.md`
specs via `std/fs/file`, parses module headers, doc summaries, `## Guidance` agent steering,
and exported signatures via `compiler/spec_parser`, composes ancestor `_plate.trn.v.md`
capability ceilings via `compiler/plate_linker`, and renders either human-readable text or
RFC 8259 JSON.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `format_caps_csv(cap_flags: int) -> bytes`

Formats packed `spec_parser` capability flags into a human-readable comma-separated permission summary (`"pure"`, `"alloc"`, `"alloc, fs"`, `"unconstrained"`, etc.).

- Returns `len(result) >= 4`

| cap_flags | returns |
| --- | --- |
| 0 | "unconstrained" |
| 1 | "pure" |
| 3 | "alloc" |
| 67 | "alloc, fs" |
| 43 | "alloc, clock, async" |

### `list_std_catalog(filter: bytes, json: bool) -> bytes`

Lists all verified `std/` modules in the mounted filesystem whose namespace matches optional substring `filter`, formatted as RFC 8259 JSON (`json == true`) or plain text (`json == false`). Returns `[0][utf8 output]` on success or `[1][utf8 error]` on failure.

- Given `len(filter) <= 256`
- Returns `len(result) >= 1`

| filter | json | returns |
| --- | --- | --- |
| "" | true | b"\x00{\"ok\":true,\"count\":0,\"modules\":[]}" |
| "" | false | b"\x00No std modules found.\n" |

### `list_std_catalog_at(prefix: bytes, filter: bytes, json: bool) -> bytes`

Same as `list_std_catalog`, scanning specs under `prefix` (e.g. `"plates/std"` on bare metal). Returns `[0][utf8 output]` on success or `[1][utf8 error]` on failure.

- Given `len(prefix) <= 1024 and len(filter) <= 256`
- Returns `len(result) >= 1`

| prefix | filter | json | returns |
| --- | --- | --- | --- |
| "" | "" | true | b"\x00{\"ok\":true,\"count\":0,\"modules\":[]}" |
| "missing" | "" | false | b"\x00No std modules found.\n" |

### `list_catalog_roots(roots_nl: bytes, filter: bytes, json: bool) -> bytes`

Scans one or more newline-separated plate directories (`roots_nl`, e.g. `"plates/std\nplates/ext\nplates/ffi"`), matching `filter` case-insensitively against module namespaces, summaries, and `## Guidance` blocks, and emits JSON (including `"guidance"` when present) or plain text. Returns `[0][utf8 output]` on success or `[1][utf8 error]` on failure.

- Given `len(roots_nl) <= 4096 and len(filter) <= 256`
- Returns `len(result) >= 1`

| roots_nl | filter | json | returns |
| --- | --- | --- | --- |
| "" | "" | true | b"\x00{\"ok\":true,\"count\":0,\"modules\":[]}" |
| "missing" | "" | false | b"\x00No std modules found.\n" |
