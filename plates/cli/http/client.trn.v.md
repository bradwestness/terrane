# cli/http/client

Pure HTTP/1.1 client response parser (including `Transfer-Encoding: chunked`),
multi-block `curl` header parser, `WWW-Authenticate: Bearer` challenge parser,
and HTTP redirect origin/URL resolver for OCI Distribution Spec v1.1.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `http_parse_bearer_challenge(header: bytes) -> bytes`

Parses `WWW-Authenticate: Bearer realm="...",service="...",scope="..."` into
`[0x00]` (not a valid Bearer challenge with `realm`) or
`[0x01][u32 rl][realm][u8 has_svc][u32 sl][svc][u8 has_sc][u32 scl][scope]`.

- Given `len(header) <= 8192`
- Returns `len(result) >= 1`

### `http_resolve_redirect(base: bytes, loc: bytes) -> bytes`

Resolves `loc` against `base` URL and checks same-origin equality, returning
`[u8 same_origin][u32 url_len][next_url]`.

- Given `len(base) <= 4096 and len(loc) <= 4096`
- Returns `len(result) >= 5`

### `http_parse_response(raw: bytes, is_head: bool) -> bytes`

Parses a raw HTTP/1.1 response (header block + body, decoding `Transfer-Encoding: chunked`
when `!is_head`) into `[0x00][u16 status][u32 hcnt]([u32 kl][k][u32 vl][v])*[u32 blen][body]`
or `[0x01][u32 elen][err_msg]`.

- Given `len(raw) <= 67108864`
- Returns `len(result) >= 1`

### `http_parse_curl_headers(hdr_text: bytes) -> bytes`

Extracts the final `HTTP/...` response status and lowercased headers from a `curl --dump-header`
file into `[0x00][u16 status][u32 hcnt]([u32 kl][k][u32 vl][v])*` or `[0x01][u32 elen][err_msg]`.

- Given `len(hdr_text) <= 262144`
- Returns `len(result) >= 1`
