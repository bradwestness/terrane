# ext/kafka/tests/kafka_suite

Unit tests for `ext/kafka/batch`, `ext/kafka/wire`, and `ext/kafka/sasl` covering RecordBatch v2
(`none`, `gzip`, `zstd`) roundtrips with record headers and strict CRC32C corruption rejection,
all 15 Kafka binary wire protocol encoders/decoders (including KIP-848 flexible encoding), and
SASL `PLAIN`, `SCRAM-SHA-256`, `SCRAM-SHA-512`, and `OAUTHBEARER` mechanisms.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/kafka` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked

## Tests

### `test_batch_crc32c_and_codecs() -> bool`
Verifies RecordBatch v2 encoding and decoding across `CODEC_NONE`, `CODEC_GZIP`, and `CODEC_ZSTD`
with multiple records, headers, offset/timestamp deltas, and strict CRC32C corruption rejection.

### `test_wire_tier1_and_consumer_group_codecs() -> bool`
Verifies Tier 1, SASL, classic consumer group, and KIP-848 flexible wire encoders and decoders,
plus fail-closed rejection on truncated frames.

### `test_sasl_plain_scram256_scram512_and_oauthbearer() -> bool`
Verifies `PLAIN`, `OAUTHBEARER`, `SCRAM-SHA-256`, and `SCRAM-SHA-512` payloads, nonce-prefix
validation, and constant-time server-final signature verification.
