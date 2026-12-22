# cli/http/wire

Pure HTTP/1.1 request/response head codec, `std/http/server` response envelope decoder,
route pattern matcher, percent encoder/decoder, and static `## Routes` validator.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `http_percent_decode(raw: bytes) -> bytes`

Percent-decodes `%XX` hex sequences in `raw` into raw bytes.

- Given `len(raw) <= 65536`

| raw | returns |
| --- | --- |
| "hello%20world%2F1" | "hello world/1" |
| "plain+text%ZZ" | "plain+text%ZZ" |

### `http_percent_encode(raw: bytes) -> bytes`

RFC 3986 percent-encodes `raw` (leaving unreserved ASCII `A-Z`, `a-z`, `0-9`, `-`, `_`, `.`, `~` intact).

- Given `len(raw) <= 65536`

| raw | returns |
| --- | --- |
| "repo:foo/bar:pull" | "repo%3Afoo%2Fbar%3Apull" |
| "a-b_c.d~1" | "a-b_c.d~1" |

### `http_match_route(pattern: bytes, path: bytes) -> bytes`

Matches `path` against a route `pattern` supporting `:param` segments and trailing `*` wildcards.
Returns `[0x00]` on mismatch or `[0x01][u32 cnt]([u32 kl][k][u32 vl][v])*` on match.

- Given `len(pattern) <= 4096 and len(path) <= 4096`
- Returns `len(result) >= 1`

### `http_decode_envelope(env: bytes) -> bytes`

Decodes a `std/http/server` binary response envelope and optional safe trailer headers into
`[0x00][u16 status][u32 ct_len][ct][u32 body_len][body][u32 hcnt]([u32 nl][n][u32 vl][v])*`
or `[0x01][u32 err_len][err_msg]`.

- Given `len(env) <= 16777216`
- Returns `len(result) >= 1`

### `http_parse_request_head(head: bytes) -> bytes`

Parses an HTTP/1.1 request line and headers into `[0x00][u32 ml][method][u32 tl][target][u32 cl][u32 hl][headers]`
or `[0x01][u16 status][u32 el][err_msg]`. Rejects whitespace or control bytes in header field names (RFC 9112 §5.1),
conflicting `Content-Length` headers, and simultaneous `Transfer-Encoding` + `Content-Length`.

- Given `len(head) <= 65536`
- Returns `len(result) >= 1`

### `http_format_response_head(status: int, body_len: int, fuel: int, content_type: bytes, allow: bytes, headers_tlv: bytes) -> bytes`

Formats an HTTP/1.1 response status line and headers ending with `\r\n\r\n`.

- Given `0 <= status <= 999 and 0 <= body_len <= 1073741824 and 0 <= fuel <= 9000000000000000000 and len(content_type) <= 1024 and len(allow) <= 1024 and len(headers_tlv) <= 65536`
- Returns `len(result) >= 16`

### `http_validate_routes(req_tlv: bytes) -> bytes`

Statically validates `## Routes` entries against declared `## Behavior` exports, returning
`[u32 fail_cnt]([u32 mlen][msg])*`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 4`

### `http_sanitize_authority(raw: bytes, mode: int) -> bytes`

Validates and normalizes either an HTTP/HTTPS URL (`mode == 0`, returning `[0][u32 host][u32 url]`)
or a `host:port` / `[ipv6]:port` socket address (`mode == 1`, returning `[0][u32 host][u16 port][u32 norm]`).
Returns `[1]` on invalid input.

- Given `len(raw) <= 8192 and 0 <= mode <= 1`
- Returns `len(result) >= 1`

| raw | mode | returns |
| --- | --- | --- |
| "https://Example.COM:8443/a?b=1" | 0 | b"\x00\x0b\x00\x00\x00example.com\x1e\x00\x00\x00https://Example.COM:8443/a?b=1" |
| "ftp://example.com" | 0 | b"\x01" |
| "LocalHost:8080" | 1 | b"\x00\x09\x00\x00\x00localhost\x90\x1f\x0e\x00\x00\x00localhost:8080" |
| "[::1]:443" | 1 | b"\x00\x03\x00\x00\x00::1\xbb\x01\x09\x00\x00\x00[::1]:443" |
| "example.com:0" | 1 | b"\x01" |

### `http_build_live_req(req_tlv: bytes) -> bytes`

Builds either a raw HTTP/1.1 TCP request head (`mode == 0`, returning `[0][u32 addr][u32 head]`,
rejecting CR/LF header injection) or an escaped `curl --config -` payload (`mode == 1`, returning
`[0][u32 cfg]`) from `[u8 mode][u32 method][u32 url][u8 has_body][u32 body_len][u32 body_path][u32 hcnt][(u32 k, u32 v)*]`.
Returns `[1][utf8_err]` on invalid input.

- Given `len(req_tlv) <= 65536`
- Returns `len(result) >= 1`
