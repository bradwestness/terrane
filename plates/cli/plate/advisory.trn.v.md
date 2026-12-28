# cli/plate/advisory

Pure (`Only: alloc`), Z3-verified Plate update discovery, capability-widening guard, first-party
OCI mapping, `plates/index.json` parser, and BLAKE3-indexed OSV security advisory matcher powering
`terrane outdated`, `terrane update`, and `terrane audit`.

## Constants
- `STATUS_UP_TO_DATE = 0`
- `STATUS_OUTDATED = 1`
- `STATUS_LOCAL_AHEAD = 2`
- `STATUS_SECURITY = 3`
- `STATUS_UNKNOWN = 4`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `default_first_party_oci_ref(plate_name: bytes, track: bytes) -> bytes`
Maps a first-party `ext/<name>` or `ffi/<name>` Plate to its canonical GHCR OCI reference
(`oci://ghcr.io/bradwestness/terrane/<kind>-<slug>:<track>`, defaulting empty `track` to `"v1"`),
or returns `""` for non-first-party or `std/*` Plates.

| plate_name | track | returns |
| --- | --- | --- |
| "ext/postgres" | "v1" | "oci://ghcr.io/bradwestness/terrane/ext-postgres:v1" |
| "ext/weir" | "" | "oci://ghcr.io/bradwestness/terrane/ext-weir:v1" |
| "ffi/sqlite" | "v2" | "oci://ghcr.io/bradwestness/terrane/ffi-sqlite:v2" |
| "std/core" | "v1" | "" |
| "acme/math" | "v1" | "" |

### `parse_caps_csv_mask(caps_csv: bytes) -> int`
Parses a comma/whitespace-separated Terrane capability list (`"pure"`, `"alloc"`, `"io"`,
`"clock"`, `"rng"`, `"async"`, `"fs"`, `"http"`, `"db"`, `"net"`, `"smt"`, `"wasm"`, `"proc"`,
`"dom"`, `"ffi"`) into its canonical 14-bit bitmask (`0..=16383`), or `-1` for `"*"` (unconstrained).

- Returns `-1 <= result <= 16383`

| caps_csv | returns |
| --- | --- |
| "" | 0 |
| "pure" | 0 |
| "alloc" | 1 |
| "alloc, io, fs" | 35 |
| "alloc, clock, fs, net, rng" | 301 |
| "*" | -1 |

### `caps_widened(old_caps_csv: bytes, new_caps_csv: bytes) -> bool`
Returns `true` iff `new_caps_csv` requests any capability bit absent from `old_caps_csv`. Returns
`false` when `old_caps_csv` is empty/`"*"` or when `new_caps_csv` keeps or narrows capabilities.

| old_caps_csv | new_caps_csv | returns |
| --- | --- | --- |
| "alloc" | "alloc" | false |
| "alloc, fs" | "alloc" | false |
| "alloc" | "alloc, net" | true |
| "pure" | "alloc" | true |
| "alloc" | "*" | true |
| "*" | "alloc, net" | false |

### `format_added_caps(old_caps_csv: bytes, new_caps_csv: bytes) -> bytes`
Returns a comma-separated list of capabilities present in `new_caps_csv` but absent from
`old_caps_csv` (or `"*"` if widening to unconstrained, or `""` if none were added).

| old_caps_csv | new_caps_csv | returns |
| --- | --- | --- |
| "alloc" | "alloc" | "" |
| "alloc" | "alloc, net, fs" | "fs, net" |
| "alloc, fs" | "alloc" | "" |
| "alloc" | "*" | "*" |

### `classify_plate_status(local_b3: bytes, local_published: bytes, head_b3: bytes, head_published: bytes, has_advisory: bool) -> int`
Classifies a Plate's update status against the remote track head and security advisory match:
`STATUS_SECURITY` (`3`) always dominates when `has_advisory` is `true`; empty `head_b3` returns
`STATUS_UNKNOWN` (`4`); identical digests return `STATUS_UP_TO_DATE` (`0`); differing digests return
`STATUS_LOCAL_AHEAD` (`2`) when both RFC 3339 timestamps are present and
`local_published > head_published`, else `STATUS_OUTDATED` (`1`).

- Returns `0 <= result <= 4 and (has_advisory implies result == 3)`

| local_b3 | local_published | head_b3 | head_published | has_advisory | returns |
| --- | --- | --- | --- | --- | --- |
| "aaaa" | "2026-12-28T00:00:00Z" | "aaaa" | "2026-12-28T00:00:00Z" | false | 0 |
| "aaaa" | "2026-12-28T00:00:00Z" | "bbbb" | "2027-01-14T00:00:00Z" | false | 1 |
| "bbbb" | "2027-01-20T00:00:00Z" | "aaaa" | "2027-01-14T00:00:00Z" | false | 2 |
| "aaaa" | "2026-12-28T00:00:00Z" | "aaaa" | "2026-12-28T00:00:00Z" | true | 3 |
| "aaaa" | "" | "" | "" | false | 4 |

### `status_label(status: int) -> bytes`
Maps a `STATUS_*` constant (`0..=4`) to its canonical CLI/JSON status string.
- Returns `len(result) >= 7`

| status | returns |
| --- | --- |
| 0 | "up-to-date" |
| 1 | "update-available" |
| 2 | "local-ahead" |
| 3 | "security" |
| 4 | "unknown" |

### `lookup_plate_index_json(index_json: bytes, plate_name: bytes) -> bytes`
Looks up `plate_name` inside a `terrane-plates-index/1` JSON document (`{"plates":[...]}`),
returning `[0, u32 track, u32 blake3, u32 tag, u32 published, u32 source, u32 caps]` on match
or `[1]` when absent or invalid.
- Returns `len(result) >= 1`
- Unchecked: `RFC 8259 array scan via std/json/parser; covered by unit & E2E suites`

### `match_advisories_json(advisories_json: bytes, plate_name: bytes, local_blake3: bytes) -> bytes`
Matches `(plate_name, local_blake3)` against a `terrane-advisories/1` OSV-compatible JSON index
(`{"advisories":[...]}`), returning TLV
`[u32 count]([u32 id][u32 severity][u32 summary][u32 fixed_blake3][u32 fixed_source])*`.
- Returns `len(result) >= 4`
- Unchecked: `RFC 8259 advisory scan via std/json/parser; covered by unit & E2E suites`
