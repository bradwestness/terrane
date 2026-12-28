# ext/odata/playground

Env-gated, zero-CDN interactive OData v4 Query Builder & `$metadata` Explorer (`Only: alloc`).
Returns empty bytes when `playground_enabled == false` (fail-closed in production).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Keep `playground_enabled` wired to an explicit dev/staging toggle (`false` by default in production).

## Behavior

### `render_odata_playground(title: bytes, base_path: bytes, default_entity: bytes, default_select: bytes, playground_enabled: bool) -> bytes`
Renders a self-contained, zero-CDN HTML5 OData v4 Query Builder (`$select`, `$filter`, `$orderby`,
`$top`, `$skip`, `$count`) and `$metadata` XML viewer when `playground_enabled == true`, or `""`
when `false`.
- Returns `(playground_enabled == false implies len(result) == 0) and (playground_enabled == true implies len(result) >= 64)`

| title | base_path | default_entity | default_select | playground_enabled | returns |
| --- | --- | --- | --- | --- | --- |
| "Orders OData" | "/odata" | "Orders" | "id,customer" | false | "" |
