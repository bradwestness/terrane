# ext/pave/static

Capability-confined runtime disk static asset server (`static_resolve_safe_path`,
`static_mime_type`, `static_parse_range`, `static_file_etag`, `static_etag_matches`,
`static_file_size`, `static_serve_file`) with Z3-proved path-traversal rejection, O(1) BLAKE3
`ETag`/`304 Not Modified`, and `206 Partial Content` byte-range streaming directly from disk in
bounded 64 KB chunks without buffering large media files in RAM.

## Permissions
- Only: `alloc, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, fs, net`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `static_resolve_safe_path(root_dir: bytes, url_prefix: bytes, target: bytes) -> bytes`

Resolves HTTP request `target` under `url_prefix` into a sandbox-confined relative disk path inside
`root_dir`. Rejects NUL bytes, backslashes, leading/double slashes, dotfiles (`.` / `..` / `.env`),
and percent-encoded traversal sequences (`%2e`, `%2f`, `%5c`, `%00`), returning empty bytes when
`target` is outside `url_prefix` or attempts traversal.

### `static_mime_type(path: bytes) -> bytes`

Infers the HTTP `Content-Type` header value from `path`'s file extension (case-insensitive),
falling back to `application/octet-stream`.

### `static_parse_range(range_hdr: bytes, total_len: int) -> ByteRange`

Parses an RFC 9110 §14 `Range: bytes=...` header (`start-end`, `start-`, or `-suffix`) against
`total_len`, returning `ByteRange { valid, satisfiable, start, end }`. Whenever `valid` and
`satisfiable` are both `true`, Z3 proves `0 <= start <= end < total_len`.

- Given `total_len >= 0`
- Returns `not (result.valid and result.satisfiable) or (0 <= result.start and result.start <= result.end and result.end < total_len)`

### `static_file_etag(rel_path: bytes, file_size: int, head_bytes: bytes) -> bytes`

Computes a deterministic quoted BLAKE3 ETag (`"<16-hex>"`) from `rel_path`, `file_size`, and
leading file bytes `head_bytes` (O(1) regardless of total media size).

- Returns `len(result) == 18`

### `static_etag_matches(if_none_match: bytes, etag: bytes) -> bool`

Returns `true` iff `if_none_match` contains `*` or matches `etag` (including weak `W/` prefix).

### `static_file_size(fd: int) -> int`

Determines the exact byte size of an open read-only native file descriptor `fd` in `O(log N)`
1-byte `pread` probes (up to 16 GiB) with zero RAM buffering.

- Returns `result >= 0`

### `static_serve_file(cfd: int, root_dir: bytes, url_prefix: bytes, target: bytes, req_headers: bytes, cache_control: bytes, keep_alive: bool) -> int`

Serves a disk file under `(root_dir, url_prefix)` directly to socket `cfd` in 64 KB chunks:
returns `0` if `target` does not start with `url_prefix`, `403` on path traversal under
`url_prefix`, `404` when missing, `304` on matching `If-None-Match`, `416` on unsatisfiable
`Range`, `206` for byte-range streaming (`Content-Range: bytes start-end/total`), or `200` for
full streaming delivery.
