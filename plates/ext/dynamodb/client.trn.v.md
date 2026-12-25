# ext/dynamodb/client

Pure-Terrane, Z3-verified Amazon DynamoDB HTTP(S) client (`DynamoDB_20120810.*`) signed with AWS
SigV4 (`std/crypto/sigv4`), supporting `ddb_create_table`, `ddb_put_item`, `ddb_get_item`,
`ddb_delete_item`, `ddb_query`, `ddb_scan`, and CEL-filtered `ddb_scan_cel`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc`)
- `std/json` (allow: `alloc`)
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
- AWS SigV4 DynamoDB client (`ddb_config_default`, optional `ddb_config_with_session_token`). Pair with `ext/dynamodb/codec::ddb_flatten_item` and `ddb_scan_cel` for ergonomic attribute handling.

## Behavior

### `ddb_config_default(endpoint: bytes, region: bytes, access_key: bytes, secret_key: bytes) -> DynamoConfig`
Creates a `DynamoConfig` targeting `endpoint` with `timeout_ms = 10000`.
- Returns `result.timeout_ms == 10000`

### `ddb_config_with_ca_pem(cfg: DynamoConfig, ca_pem: bytes) -> DynamoConfig`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem`.
- Returns `len(result.ca_pem) == len(ca_pem)`

### `ddb_config_with_session_token(cfg: DynamoConfig, token: bytes) -> DynamoConfig`
Returns a copy of `cfg` carrying an STS session token.
- Returns `len(result.session_token) == len(token)`

### `ddb_request(cfg: DynamoConfig, op: bytes, payload_json: bytes) -> DynamoResult`
Issues a SigV4-signed DynamoDB JSON RPC (`POST /`, `X-Amz-Target: DynamoDB_20120810.<op>`,
`Content-Type: application/x-amz-json-1.0`). Fails closed on empty `op` or invalid JSON payload.
- When `len(op) == 0`, returns `not result.ok`

### `ddb_create_table(cfg: DynamoConfig, table: bytes, pk_name: bytes, pk_type: bytes) -> DynamoResult`
Creates a `PAY_PER_REQUEST` DynamoDB table with hash partition key `(pk_name, pk_type)` (`"S"` or
`"N"`).
- When `len(table) == 0 or len(pk_name) == 0`, returns `not result.ok`

### `ddb_put_item(cfg: DynamoConfig, table: bytes, item_json: bytes) -> DynamoResult`
Calls `DynamoDB_20120810.PutItem` inserting AttributeValue object `item_json` into `table`.
- When `len(table) == 0`, returns `not result.ok`

### `ddb_get_item(cfg: DynamoConfig, table: bytes, key_json: bytes) -> DynamoResult`
Calls `DynamoDB_20120810.GetItem` fetching item matching `key_json` from `table`.
- When `len(table) == 0`, returns `not result.ok`

### `ddb_delete_item(cfg: DynamoConfig, table: bytes, key_json: bytes) -> DynamoResult`
Calls `DynamoDB_20120810.DeleteItem` removing item matching `key_json` from `table`.
- When `len(table) == 0`, returns `not result.ok`

### `ddb_query(cfg: DynamoConfig, table: bytes, key_cond_expr: bytes, expr_attr_vals_json: bytes) -> DynamoResult`
Calls `DynamoDB_20120810.Query` with `KeyConditionExpression` and `ExpressionAttributeValues`.
- When `len(table) == 0 or len(key_cond_expr) == 0`, returns `not result.ok`

### `ddb_scan(cfg: DynamoConfig, table: bytes, limit: int) -> DynamoResult`
Calls `DynamoDB_20120810.Scan` on `table` (including `Limit` when `limit > 0`).
- When `len(table) == 0`, returns `not result.ok`

### `ddb_scan_cel(cfg: DynamoConfig, table: bytes, cel_expr: bytes, limit: int) -> DynamoResult`
Scans `table` via `ddb_scan` and filters returned items using `ext/dynamodb/codec::ddb_filter_items_cel`,
returning the JSON array of matching flattened items in `result.body`.
- When `len(table) == 0 or len(cel_expr) == 0`, returns `not result.ok`
