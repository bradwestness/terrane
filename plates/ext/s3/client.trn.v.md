# ext/s3/client

Pure-Terrane, Z3-verified S3 / Cloudflare R2 / MinIO HTTP(S) client built on `ext/http/client`,
`std/crypto/sigv4`, and `ext/s3/xml`. Supports `s3_create_bucket`, `s3_put_object`,
`s3_get_object`, `s3_head_object`, `s3_delete_object`, `s3_list_objects_v2`, and `s3_presign_get`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- AWS S3, Cloudflare R2, and MinIO client using built-in SigV4. Use `s3_presign_get` for direct browser downloads and `ext/s3/xml::s3_parse_list_keys` to iterate `s3_list_objects_v2` responses.

## Behavior

### `s3_config_default(endpoint: bytes, region: bytes, access_key: bytes, secret_key: bytes) -> S3Config`
Creates an `S3Config` targeting `endpoint` (e.g. `"http://127.0.0.1:9000"` or
`"https://s3.us-east-1.amazonaws.com"`) with `timeout_ms = 10000`.
- Returns `result.timeout_ms == 10000`

### `s3_config_with_ca_pem(cfg: S3Config, ca_pem: bytes) -> S3Config`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem` for TLS 1.3 verification.
- Returns `len(result.ca_pem) == len(ca_pem)`

### `s3_config_with_session_token(cfg: S3Config, token: bytes) -> S3Config`
Returns a copy of `cfg` carrying an STS session token (`X-Amz-Security-Token`).
- Returns `len(result.session_token) == len(token)`

### `s3_create_bucket(cfg: S3Config, bucket: bytes) -> S3Result`
Issues a SigV4-signed `PUT /<bucket>` request to create `bucket`. Fails closed on invalid bucket
name or endpoint URL.
- When `len(bucket) < 3`, returns `not result.ok`

### `s3_put_object(cfg: S3Config, bucket: bytes, key: bytes, content_type: bytes, body: bytes) -> S3Result`
Issues a SigV4-signed `PUT /<bucket>/<key>` request storing `body` with `Content-Type`.
- When `len(bucket) < 3 or len(key) == 0`, returns `not result.ok`

### `s3_get_object(cfg: S3Config, bucket: bytes, key: bytes) -> S3Result`
Issues a SigV4-signed `GET /<bucket>/<key>` request returning object bytes in `result.body` and
`ETag` in `result.etag`.
- When `len(bucket) < 3 or len(key) == 0`, returns `not result.ok`

### `s3_head_object(cfg: S3Config, bucket: bytes, key: bytes) -> S3Result`
Issues a SigV4-signed `HEAD /<bucket>/<key>` request returning HTTP status and `ETag`.
- When `len(bucket) < 3 or len(key) == 0`, returns `not result.ok`

### `s3_delete_object(cfg: S3Config, bucket: bytes, key: bytes) -> S3Result`
Issues a SigV4-signed `DELETE /<bucket>/<key>` request.
- When `len(bucket) < 3 or len(key) == 0`, returns `not result.ok`

### `s3_list_objects_v2(cfg: S3Config, bucket: bytes, prefix: bytes, max_keys: int) -> S3Result`
Issues a SigV4-signed `GET /<bucket>?list-type=2...` request and parses `<ListBucketResult>` XML
via `ext/s3/xml::s3_parse_list_keys`, returning newline-delimited object keys in `result.body`.
- When `len(bucket) < 3`, returns `not result.ok`

### `s3_presign_get(cfg: S3Config, bucket: bytes, key: bytes, expires_secs: int) -> bytes`
Generates a complete AWS SigV4 query-authenticated presigned `GET` URL for `(bucket, key)` valid
for `expires_secs` (`1..=604800`), or `""` on invalid bucket, key, or endpoint.
- When `len(bucket) < 3 or len(key) == 0`, returns `len(result) == 0`
- Unchecked: `uses live clock.now_ns to stamp X-Amz-Date; presign signing vector verified in std/crypto/sigv4 and E2E suite`
