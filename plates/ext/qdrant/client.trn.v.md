# ext/qdrant/client

Pure-Terrane, Z3-verified Qdrant REST vector database client built on `ext/http/client` and
`ext/qdrant/cel`. Supports `api-key` auth, custom CA PEM TLS 1.3, `qdrant_healthz`,
`qdrant_create_collection`, `qdrant_upsert_point`, `qdrant_search`, `qdrant_search_cel`, and
`qdrant_delete_point`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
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
- Qdrant vector client; prefer `qdrant_search_cel` to combine vector similarity search with CEL payload filter compilation.

## Behavior

### `qdrant_config_default(endpoint: bytes) -> QdrantConfig`
Creates a `QdrantConfig` targeting `endpoint` (e.g. `"http://127.0.0.1:6333"`) with `timeout_ms = 10000`.
- Returns `result.timeout_ms == 10000`

### `qdrant_config_with_api_key(cfg: QdrantConfig, api_key: bytes) -> QdrantConfig`
Returns a copy of `cfg` sending the `api-key` HTTP header.
- Returns `len(result.api_key) == len(api_key)`

### `qdrant_config_with_ca_pem(cfg: QdrantConfig, ca_pem: bytes) -> QdrantConfig`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem`.
- Returns `len(result.ca_pem) == len(ca_pem)`

### `qdrant_healthz(cfg: QdrantConfig) -> bool`
Issues `GET /healthz` and returns `true` iff Qdrant replies HTTP 200.
- When `len(cfg.endpoint) == 0`, returns `not result`
- Unchecked: `performs live HTTP/HTTPS /healthz RPC over net effect; covered by E2E and container suites`

### `qdrant_create_collection(cfg: QdrantConfig, collection: bytes, vector_size: int, distance: bytes) -> QdrantResult`
Issues `PUT /collections/<collection>` configuring vector dimension `vector_size` and distance
metric (`"Cosine"`, `"Dot"`, or `"Euclid"`).
- When `len(collection) == 0 or vector_size < 1`, returns `not result.ok`

### `qdrant_upsert_point(cfg: QdrantConfig, collection: bytes, point_id: int, vector_json: bytes, payload_json: bytes) -> QdrantResult`
Issues `PUT /collections/<collection>/points?wait=true` upserting a single point with integer
`point_id`, JSON array `vector_json`, and JSON object `payload_json`.
- When `len(collection) == 0 or point_id < 0`, returns `not result.ok`

### `qdrant_search(cfg: QdrantConfig, collection: bytes, vector_json: bytes, filter_json: bytes, limit: int) -> QdrantResult`
Issues `POST /collections/<collection>/points/search` returning top-`limit` nearest neighbors with
payloads.
- When `len(collection) == 0`, returns `not result.ok`

### `qdrant_search_cel(cfg: QdrantConfig, collection: bytes, vector_json: bytes, cel_expr: bytes, limit: int) -> QdrantResult`
Compiles `cel_expr` via `ext/qdrant/cel::qdrant_build_search_body` and runs
`POST /collections/<collection>/points/search`.
- When `len(collection) == 0`, returns `not result.ok`

### `qdrant_delete_point(cfg: QdrantConfig, collection: bytes, point_id: int) -> QdrantResult`
Issues `POST /collections/<collection>/points/delete?wait=true` removing `point_id`.
- When `len(collection) == 0 or point_id < 0`, returns `not result.ok`
