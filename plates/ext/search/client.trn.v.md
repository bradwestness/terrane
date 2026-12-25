# ext/search/client

Pure-Terrane, Z3-verified Elasticsearch / OpenSearch REST JSON client built on `ext/http/client`
and `ext/search/cel`. Supports API key / Bearer auth, custom CA PEM TLS 1.3, `es_ping`,
`es_create_index`, `es_index_doc`, `es_get_doc`, `es_delete_doc`, `es_refresh`, `es_search`,
`es_search_cel`, and `es_bulk`.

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
- Elasticsearch / OpenSearch REST client; use `es_bulk` for batch ingestion and `es_search_cel` to compile CEL expressions safely into Query DSL.

## Behavior

### `es_config_default(endpoint: bytes) -> SearchConfig`
Creates a `SearchConfig` targeting `endpoint` with `timeout_ms = 10000`.
- Returns `result.timeout_ms == 10000`

### `es_config_with_api_key(cfg: SearchConfig, api_key: bytes) -> SearchConfig`
Returns a copy of `cfg` sending `Authorization: ApiKey <api_key>`.
- Returns `len(result.api_key) == len(api_key)`

### `es_config_with_ca_pem(cfg: SearchConfig, ca_pem: bytes) -> SearchConfig`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem`.
- Returns `len(result.ca_pem) == len(ca_pem)`

### `es_ping(cfg: SearchConfig) -> bool`
Issues `GET /` and returns `true` iff the server replies HTTP 200.
- When `len(cfg.endpoint) == 0`, returns `not result`
- Unchecked: `performs live HTTP/HTTPS / RPC over net effect; covered by E2E suite`

### `es_create_index(cfg: SearchConfig, index: bytes, settings_json: bytes) -> SearchResult`
Issues `PUT /<index>` with optional `settings_json` (`"{}"` if empty).
- When `len(index) == 0`, returns `not result.ok`

### `es_index_doc(cfg: SearchConfig, index: bytes, doc_id: bytes, doc_json: bytes) -> SearchResult`
Issues `PUT /<index>/_doc/<doc_id>` indexing JSON document `doc_json`.
- When `len(index) == 0 or len(doc_id) == 0`, returns `not result.ok`

### `es_get_doc(cfg: SearchConfig, index: bytes, doc_id: bytes) -> SearchResult`
Issues `GET /<index>/_doc/<doc_id>`.
- When `len(index) == 0 or len(doc_id) == 0`, returns `not result.ok`

### `es_delete_doc(cfg: SearchConfig, index: bytes, doc_id: bytes) -> SearchResult`
Issues `DELETE /<index>/_doc/<doc_id>`.
- When `len(index) == 0 or len(doc_id) == 0`, returns `not result.ok`

### `es_refresh(cfg: SearchConfig, index: bytes) -> SearchResult`
Issues `POST /<index>/_refresh`.
- When `len(index) == 0`, returns `not result.ok`

### `es_search(cfg: SearchConfig, index: bytes, query_body_json: bytes) -> SearchResult`
Issues `POST /<index>/_search` with JSON query body `query_body_json`.
- When `len(index) == 0`, returns `not result.ok`

### `es_search_cel(cfg: SearchConfig, index: bytes, cel_expr: bytes, size: int) -> SearchResult`
Compiles `cel_expr` via `ext/search/cel::es_build_search_body` and runs `POST /<index>/_search`.
- When `len(index) == 0`, returns `not result.ok`

### `es_bulk(cfg: SearchConfig, ndjson_body: bytes) -> SearchResult`
Issues `POST /_bulk` with `Content-Type: application/x-ndjson`.
- When `len(ndjson_body) == 0`, returns `not result.ok`
