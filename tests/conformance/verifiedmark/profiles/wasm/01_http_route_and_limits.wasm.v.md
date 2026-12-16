# Shop/Api

Sample WebAssembly Profile (`verifiedmark-wasm/0.1`) HTTP service specification.

## Permissions
- Only: `alloc, http`

## Dependencies
- `std` (allow: `alloc, http`)

## Limits
- Profile: `standard`
- Wasm size: <= 32 KB
- Memory: <= 128 KB
- Fuel: <= 500,000
- Overflow: checked

## Routes
- `GET /health` -> `handle_health`
- `GET /items/:id` -> `handle_item`

## Behavior

### `handle_health() -> bytes`

Returns a `200 OK` response envelope.

- Returns `len(result) >= 8`

### `handle_item(id: bytes, headers: bytes) -> bytes`

Returns an item payload for the requested `:id` segment.

- Returns `len(result) >= 8`
