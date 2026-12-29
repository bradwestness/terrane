# site_workbench/permalink

Pure-Terrane RFC 1951 raw DEFLATE + RFC 4648 unpadded base64url `#code=...` permalink codec for
the Interactive Workbench, enforcing a hard 64 KiB decompressed ceiling against zip bombs.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `encode_permalink_json(payload_json: bytes) -> bytes`

Compresses `payload_json` (up to `65536` bytes) with RFC 1951 raw DEFLATE, encodes it as unpadded
base64url, and prefixes `"#code="`. Returns `""` if `payload_json` is empty or exceeds `65536` bytes.

- Returns `len(result) == 0 or len(result) >= 6`

| payload_json | returns |
| --- | --- |
| "" | "" |
| "{\"v\":1,\"p\":\"a\"}" | "#code=AQ8A8P97InYiOjEsInAiOiJhIn0" |

### `decode_permalink_hash(hash: bytes) -> bytes`

Validates a `"#code=<base64url>"` fragment (up to `32768` encoded chars), decodes base64url,
raw-DEFLATE inflates with a strict `65536`-byte ceiling, verifies the payload starts with `'{'`,
and returns the JSON bytes (or `""` on any malformed input).

- Returns `len(result) <= 65536`

| hash | returns |
| --- | --- |
| "" | "" |
| "#playground" | "" |
| "#code=" | "" |
| "#code=!!!bad!!!" | "" |
| "#code=AAAA" | "" |
| "#code=q1YqU7Iy1FEqULJSSlSqBQA" | "{\"v\":1,\"p\":\"a\"}" |
