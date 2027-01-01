# std/crypto/sigv4

Pure, Z3-verified AWS Signature Version 4 (`AWS4-HMAC-SHA256`) signing primitives (`Only: alloc`):
RFC 3986 URI encoding, UTC `YYYYMMDDTHHMMSSZ` timestamp formatting, derived signing-key chaining
(`AWS4` -> date -> region -> service -> `aws4_request`), canonical request & string-to-sign
construction, `Authorization` header generation (with optional STS `X-Amz-Security-Token`), and
SigV4 presigned URLs for AWS S3, Cloudflare R2, MinIO, DynamoDB, and SigV4-compatible APIs.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: bv

## Guidance
- Pure `Only: alloc` AWS Signature Version 4 request signer powering `ext/s3` and `ext/dynamodb`.

## Behavior

### `sigv4_creds(access_key: bytes, secret_key: bytes, region: bytes, service: bytes) -> SigV4Creds`
Constructs `SigV4Creds` without a session token.
- Returns `len(result.session_token) == 0`

### `sigv4_creds_with_token(access_key: bytes, secret_key: bytes, session_token: bytes, region: bytes, service: bytes) -> SigV4Creds`
Constructs `SigV4Creds` carrying an STS `session_token` (`X-Amz-Security-Token`).
- Returns `len(result.session_token) == len(session_token)`

### `sigv4_uri_encode(s: bytes, encode_slash: bool) -> bytes`
Percent-encodes `s` per AWS SigV4 RFC 3986 rules: unreserved bytes (`A-Z`, `a-z`, `0-9`, `-`, `_`,
`.`, `~`) pass through verbatim; `/` passes through when `encode_slash == false` and encodes as
`%2F` when `encode_slash == true`; all other bytes encode as uppercase `%XX`.

| s | encode_slash | returns |
| --- | --- | --- |
| "bucket/a b~c_1-2.txt" | false | "bucket/a%20b~c_1-2.txt" |
| "a/b+c=d" | true | "a%2Fb%2Bc%3Dd" |
| "" | true | "" |

### `sigv4_host_header(host: bytes, port: int, is_https: bool) -> bytes`
Formats the canonical `Host` header value matching `std/http/client_wire::format_http_request`
(omitting `:80` for HTTP and `:443` for HTTPS, and bracketing IPv6 literals containing `:`).

| host | port | is_https | returns |
| --- | --- | --- | --- |
| "s3.amazonaws.com" | 443 | true | "s3.amazonaws.com" |
| "127.0.0.1" | 9000 | false | "127.0.0.1:9000" |
| "example.com" | 80 | false | "example.com" |
| "::1" | 9000 | false | "[::1]:9000" |

### `sigv4_format_amz_date(unix_secs: int) -> bytes`
Formats UTC epoch seconds `unix_secs` into the 16-byte AWS `X-Amz-Date` format `YYYYMMDDTHHMMSSZ`.
- Returns `len(result) == 16`

| unix_secs | returns |
| --- | --- |
| 1440938160 | "20150830T123600Z" |
| 1369353600 | "20130524T000000Z" |

### `sigv4_signing_key(secret_key: bytes, date_yyyymmdd: bytes, region: bytes, service: bytes) -> bytes`
Derives the 32-byte AWS SigV4 signing key via four chained `HMAC-SHA256` calls
(`"AWS4" + secret_key` -> `date_yyyymmdd` -> `region` -> `service` -> `"aws4_request"`).
- Returns `len(result) == 32`

| secret_key | date_yyyymmdd | region | service | returns |
| --- | --- | --- | --- | --- |
| "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY" | "20150830" | "us-east-1" | "iam" | b"\xc4\xaf\xb1\xcc\x57\x71\xd8\x71\x76\x3a\x39\x3e\x44\xb7\x03\x57\x1b\x55\xcc\x28\x42\x4d\x1a\x5e\x86\xda\x6e\xd3\xc1\x54\xa4\xb9" |

### `sigv4_canonical_request(method: bytes, canonical_uri: bytes, canonical_query: bytes, canonical_headers: bytes, signed_headers: bytes, payload_hash: bytes) -> bytes`
Assembles the 6-part AWS SigV4 canonical request string separated by LF (`\n`).

| method | canonical_uri | canonical_query | canonical_headers | signed_headers | payload_hash | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "GET" | "/" | "a=1" | "host:h\n" | "host" | "UNSIGNED-PAYLOAD" | "GET\n/\na=1\nhost:h\n\nhost\nUNSIGNED-PAYLOAD" |

### `sigv4_string_to_sign(amz_date: bytes, date_yyyymmdd: bytes, region: bytes, service: bytes, canonical_req: bytes) -> bytes`
Assembles the `AWS4-HMAC-SHA256` string-to-sign containing `amz_date`, credential scope, and
hex-encoded `SHA-256(canonical_req)`.

| amz_date | date_yyyymmdd | region | service | canonical_req | returns |
| --- | --- | --- | --- | --- | --- |
| "20150830T123600Z" | "20150830" | "us-east-1" | "iam" | "" | "AWS4-HMAC-SHA256\n20150830T123600Z\n20150830/us-east-1/iam/aws4_request\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" |

### `sigv4_signature_hex(secret_key: bytes, amz_date: bytes, region: bytes, service: bytes, canonical_req: bytes) -> bytes`
Computes the 64-character lowercase hex AWS SigV4 signature for `canonical_req` (or `""` if
`len(amz_date) < 8`).

| secret_key | amz_date | region | service | canonical_req | returns |
| --- | --- | --- | --- | --- | --- |
| "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY" | "20150830T123600Z" | "us-east-1" | "iam" | "GET\n/\nAction=ListUsers&Version=2010-05-08\ncontent-type:application/x-www-form-urlencoded; charset=utf-8\nhost:iam.amazonaws.com\nx-amz-date:20150830T123600Z\n\ncontent-type;host;x-amz-date\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" | "5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7" |
| "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY" | "20130524T000000Z" | "us-east-1" | "s3" | "GET\n/test.txt\n\nhost:examplebucket.s3.amazonaws.com\nrange:bytes=0-9\nx-amz-content-sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\nx-amz-date:20130524T000000Z\n\nhost;range;x-amz-content-sha256;x-amz-date\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" | "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41" |
| "k" | "short" | "us-east-1" | "s3" | "" | "" |

### `sigv4_authorization(creds: SigV4Creds, amz_date: bytes, method: bytes, canonical_uri: bytes, canonical_query: bytes, canonical_headers: bytes, signed_headers: bytes, payload_hash: bytes) -> bytes`
Computes the complete `Authorization` header value
`AWS4-HMAC-SHA256 Credential=<ak>/<date>/<region>/<service>/aws4_request, SignedHeaders=<signed_headers>, Signature=<sig_hex>` (or `""` if `len(amz_date) < 8` or any header-interpolated field contains CR, LF, or NUL).
- When `len(amz_date) < 8`, returns `len(result) == 0`
- Returns `len(result) >= 0`

#### Case: signs canonical IAM request
- `creds`: `SigV4Creds { access_key: "AKIDEXAMPLE", secret_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", session_token: "", region: "us-east-1", service: "iam" }`
- `amz_date`: `"20150830T123600Z"`
- `method`: `"GET"`
- `canonical_uri`: `"/"`
- `canonical_query`: `"Action=ListUsers&Version=2010-05-08"`
- `canonical_headers`: `"content-type:application/x-www-form-urlencoded; charset=utf-8\nhost:iam.amazonaws.com\nx-amz-date:20150830T123600Z\n"`
- `signed_headers`: `"content-type;host;x-amz-date"`
- `payload_hash`: `"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"`
- `returns`: `"AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/iam/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"`

#### Case: rejects CRLF in amz_date
- `creds`: `SigV4Creds { access_key: "AKID", secret_key: "SECRET", session_token: "", region: "us-east-1", service: "s3" }`
- `amz_date`: `"20150830T123600Z\r\nX-Injected: 1"`
- `method`: `"GET"`
- `canonical_uri`: `"/"`
- `canonical_query`: `""`
- `canonical_headers`: `"host:s3.amazonaws.com\n"`
- `signed_headers`: `"host"`
- `payload_hash`: `"UNSIGNED-PAYLOAD"`
- `returns`: `""`

### `sigv4_sign_headers(creds: SigV4Creds, amz_date: bytes, method: bytes, host_hdr: bytes, canonical_uri: bytes, canonical_query: bytes, amz_target: bytes, body: bytes) -> bytes`
Hashes `body` with SHA-256, builds strictly sorted canonical headers (`host`, `x-amz-content-sha256`,
`x-amz-date`, optional `x-amz-security-token`, optional `x-amz-target`), signs the request, and
returns `\r\n`-delimited HTTP request headers (`X-Amz-Date`, `X-Amz-Content-Sha256`, optional
`X-Amz-Security-Token`, optional `X-Amz-Target`, and `Authorization`) ready for
`ext/http/client::client_send` (or `""` if `len(amz_date) < 8` or any header field contains CR, LF, or NUL).
- When `len(amz_date) < 8`, returns `len(result) == 0`
- Returns `len(result) >= 0`

#### Case: signs empty GET request headers
- `creds`: `SigV4Creds { access_key: "AKIDEXAMPLE", secret_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", session_token: "", region: "us-east-1", service: "s3" }`
- `amz_date`: `"20150830T123600Z"`
- `method`: `"GET"`
- `host_hdr`: `"example.s3.amazonaws.com"`
- `canonical_uri`: `"/"`
- `canonical_query`: `""`
- `amz_target`: `""`
- `body`: `""`
- `returns`: `"X-Amz-Date: 20150830T123600Z\r\nX-Amz-Content-Sha256: e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\r\nAuthorization: AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature=258c17e05655f555de77990b37a8dfa346b54cb7840bb0123e0cbb260c355d46"`

#### Case: rejects CRLF in amz_target
- `creds`: `SigV4Creds { access_key: "AKID", secret_key: "SECRET", session_token: "", region: "us-east-1", service: "dynamodb" }`
- `amz_date`: `"20150830T123600Z"`
- `method`: `"POST"`
- `host_hdr`: `"dynamodb.us-east-1.amazonaws.com"`
- `canonical_uri`: `"/"`
- `canonical_query`: `""`
- `amz_target`: `"DynamoDB.GetItem\r\nX-Evil: 1"`
- `body`: `"{}"`
- `returns`: `""`

### `sigv4_presign_url(creds: SigV4Creds, amz_date: bytes, expires_secs: int, method: bytes, scheme_host: bytes, host_hdr: bytes, canonical_uri: bytes) -> bytes`
Builds a complete AWS SigV4 query-authenticated presigned URL (`UNSIGNED-PAYLOAD`,
`X-Amz-SignedHeaders=host`, `expires_secs` clamped to `1..=604800`, with optional STS
`X-Amz-Security-Token`). Returns `""` if `len(amz_date) < 8` or `len(scheme_host) == 0`.
- When `len(amz_date) < 8 or len(scheme_host) == 0`, returns `len(result) == 0`
- When `len(amz_date) >= 8 and len(scheme_host) > 0`, returns `len(result) > 0`
