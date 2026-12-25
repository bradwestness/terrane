# ext/http/brotli

Strictly opt-in zero-allocation Brotli (`Content-Encoding: br`) response compression bridge for
`ext/http/app`. Kept as a separate module so `ext/http/app` applications that do not import
`ext/http/brotli` pay zero bytes for the 122 KB RFC 7932 Appendix A Brotli static dictionary.

## Permissions
- Only: `alloc, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/brotli` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 200
- Overflow: checked

## Guidance
- Opt-in Brotli (`br`) + gzip negotiation over `ext/http/app`; allocate `brotli_scratch_new()` ONCE per worker outside `(arena_scope ...)` and pass it into `res_send_jb_auto_compress` / `res_json_auto_compress_slice`.

## Behavior

### `brotli_scratch_new() -> ext/brotli/codec::BrotliScratch`

Allocates a reusable per-worker `BrotliScratch` (LZ77 hash table, command buffers, prefix
codebooks, and 64 KiB output buffer) so `res_json_auto_compress_slice` and
`res_send_jb_auto_compress` compress repeated JSON responses with zero per-request allocations.

- Returns `len(result.head) == 4096 and len(result.out) == 65536`

### `res_json_auto_compress_slice(res: ext/http/app::Response, req: ext/http/app::Request, status: int, body: bytes, off: int, length: int, br_sc: ext/brotli/codec::BrotliScratch) -> unit`

Emits `body[off..off + length)` as `application/json`, negotiating `br > gzip > identity` on
`status == 200`: compresses with reusable `br_sc` (`Content-Encoding: br`) when `req` accepts `br`,
otherwise delegates to `ext/http/app::res_json_auto_gzip_slice` (reusable `DeflateScratch` gzip or
uncompressed JSON).

- Given `0 <= off and 0 <= length and off <= len(body) and length <= len(body) - off`
- Unchecked: `negotiates br > gzip > identity and writes templated HTTP/1.1 response into Response`

### `res_send_jb_auto_compress(res: ext/http/app::Response, req: ext/http/app::Request, status: int, b: std/json/builder::JsonBuilder, br_sc: ext/brotli/codec::BrotliScratch) -> unit`

Emits the JSON accumulated in `b` (typically obtained from `ext/http/app::res_jb`) as
`application/json` with zero-allocation `br > gzip > identity` compression via `br_sc`.

- Unchecked: `emits b.data[0..b.count) via res_json_auto_compress_slice`
