# ext/odata/http

Pure `Only: alloc` HTTP route & envelope helpers for OData v4 services built on `ext/http/app` +
`std/http/server`. Serves the OData v4 Service Document (`GET <base>`), CSDL XML contract
(`GET <base>/$metadata`), and env-gated Query Builder Playground (`GET <base>/playground`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Pair with `ext/http/app::res_send_envelope(res, env)` to wire `GET /odata`, `GET /odata/$metadata`, and env-gated `GET /odata/playground` in one call while keeping `ext/odata` strictly `Only: alloc`.

## Behavior

### `odata_handle_meta_route(method: bytes, path: bytes, base_path: bytes, service_root: bytes, title: bytes, entity_sets_csv: bytes, default_entity: bytes, default_select: bytes, csdl_xml: bytes, playground_enabled: bool) -> bytes`
Handles `GET <base_path>` (Service Document JSON), `GET <base_path>/$metadata` (`application/xml`),
and `GET <base_path>/playground` (`text/html` when `playground_enabled == true`, or `404` OData
error JSON when `false`). Returns `""` for entity-set routes or non-`GET` requests.

| method | path | base_path | service_root | title | entity_sets_csv | default_entity | default_select | csdl_xml | playground_enabled | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| "POST" | "/odata/Orders" | "/odata" | "http://x/odata" | "Shop" | "Orders" | "Orders" | "id" | "<edmx/>" | true | "" |
| "GET" | "/odata/Orders" | "/odata" | "http://x/odata" | "Shop" | "Orders" | "Orders" | "id" | "<edmx/>" | false | "" |
| "GET" | "/odata/$metadata" | "/odata" | "http://x/odata" | "Shop" | "Orders" | "Orders" | "id" | "x" | false | b"\xc8\x00\x1e\x00application/xml; charset=utf-8\x01\x00\x00\x00x" |
