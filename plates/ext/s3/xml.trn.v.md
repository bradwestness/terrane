# ext/s3/xml

Pure, Z3-verified S3 path/query builders and XXE-immune XML response parsers (`Only: alloc`) built
on `std/crypto/sigv4` and `std/xml/doc`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `std/xml` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `s3_is_valid_bucket(bucket: bytes) -> bool`
Returns `true` iff `bucket` is a valid S3 bucket name (`3..=63` lowercase ASCII letters, digits,
`-`, or `.`, starting and ending with an alphanumeric byte, with no `..` sequence).

| bucket | returns |
| --- | --- |
| "my-bucket.1" | true |
| "ab" | false |
| "BadUpper" | false |
| "a..b" | false |
| "../evil" | false |

### `s3_encode_key_path(bucket: bytes, key: bytes) -> bytes`
Encodes a path-style S3 canonical URI (`/<bucket>` when `key` is empty, or
`/<bucket>/<sigv4_uri_encode(key, false)>` stripping any single leading `/`). Returns `""` if
`bucket` is invalid.

| bucket | key | returns |
| --- | --- | --- |
| "demo-bucket" | "" | "/demo-bucket" |
| "demo-bucket" | "dir/hello world.txt" | "/demo-bucket/dir/hello%20world.txt" |
| "demo-bucket" | "/leading/a.txt" | "/demo-bucket/leading/a.txt" |
| "bad/bucket" | "k" | "" |

### `s3_list_v2_query(prefix: bytes, max_keys: int) -> bytes`
Builds the canonical ASCII-sorted `ListObjectsV2` query string
(`list-type=2[&max-keys=N][&prefix=<encoded>]`).

| prefix | max_keys | returns |
| --- | --- | --- |
| "" | 0 | "list-type=2" |
| "logs/2026 " | 50 | "list-type=2&max-keys=50&prefix=logs%2F2026%20" |

### `s3_parse_list_keys(xml_body: bytes) -> bytes`
Parses an S3 `<ListBucketResult>` XML document via `std/xml/doc::parse_xml` (rejecting DOCTYPE/XXE)
and returns all `<Contents><Key>...</Key></Contents>` values joined by `\n` (trailing `\n` when
non-empty), or `""` if empty or invalid XML.

| xml_body | returns |
| --- | --- |
| "<ListBucketResult><Contents><Key>a.txt</Key></Contents><Contents><Key>dir/b.txt</Key></Contents></ListBucketResult>" | "a.txt\ndir/b.txt\n" |
| "<ListBucketResult/>" | "" |
| "<!DOCTYPE x><ListBucketResult/>" | "" |

### `s3_parse_error_code(xml_body: bytes) -> bytes`
Parses an S3 `<Error><Code>...</Code></Error>` XML document and returns the `<Code>` text, or `""`
if absent or invalid XML.

| xml_body | returns |
| --- | --- |
| "<Error><Code>NoSuchKey</Code><Message>missing</Message></Error>" | "NoSuchKey" |
| "<ok/>" | "" |
