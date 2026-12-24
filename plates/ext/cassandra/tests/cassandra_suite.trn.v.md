# ext/cassandra/tests/cassandra_suite

Unit tests covering CQL Native Protocol v4 framing (`STARTUP`, `AUTH_RESPONSE`, `QUERY`,
`PREPARE`, `EXECUTE` with `int`/`bigint`/`text`/`bool` TLV bindings, `BATCH`), `RESULT`
(`ROWS` + `PREPARED` v4 `pk_count` decoding), `CSR1` typed cell readers, and `DIALECT_CASSANDRA`
flat CQL CEL compilation + fail-closed `OR`/`NOT`/`LIKE` guards.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)
- `ext/cassandra` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_cql_v4_frames_and_result_decoders() -> bool`
Verifies `cql_encode_startup`, `cql_encode_auth_plain`, `cql_encode_execute_tlv` (with mixed
`TYPE_INT` 4-byte + `TYPE_BIGINT` 8-byte + `TYPE_VARCHAR`), `cql_encode_batch`, `RESULT ROWS`
decoding into `CSR1`, and `RESULT PREPARED` v4 decoding.

### `test_cassandra_cel_flat_cql_and_guards() -> bool`
Verifies `ext/cel/sql::compile_where(..., DIALECT_CASSANDRA)` emits flat CQL `WHERE` clauses
without parentheses and rejects unsupported `OR`, `NOT`, and `LIKE` predicates fail-closed.
