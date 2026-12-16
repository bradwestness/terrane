# orders_api/api

Orders JSON HTTP API handlers (`health`, `create_order`, `get_order`, `pay_order`,
`delete_order`) backed by `std/json`, `std/http/server`, and capability-confined `std/db`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/db` (allow: `alloc, db`)

## Routes
- `GET /health` -> `health`
- `POST /orders` -> `create_order`
- `GET /orders/:id` -> `get_order`
- `POST /orders/:id/pay` -> `pay_order`
- `DELETE /orders/:id` -> `delete_order`

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `health() -> bytes`

Returns `200 OK` JSON health status `{"service":"orders_api","status":"ok"}`.

- Returns `len(result) >= 24`

### `create_order(body: bytes) -> bytes`

Parses JSON `{"id":"<alnum 1..=32>","cents":<int > 0>}`, inserts the unpaid order into `std/db/store`, and returns `201 Created`, `400 Bad Request` on invalid input, or `409 Conflict` if the order ID already exists.

- Given `len(body) <= 4096`
- Returns `len(result) >= 24`

### `get_order(id: bytes) -> bytes`

Fetches order `id` from `std/db/store` and returns `200 OK` JSON, `400 Bad Request` on invalid ID, or `404 Not Found` if missing.

- Given `len(id) <= 64`
- Returns `len(result) >= 24`

### `pay_order(id: bytes) -> bytes`

Marks an existing unpaid order `id` as paid via `std/db/store::compare_and_swap`, returning `200 OK` with updated JSON, `404 Not Found` if missing, or `409 Conflict` if already paid.

- Given `len(id) <= 64`
- Returns `len(result) >= 24`

### `delete_order(id: bytes) -> bytes`

Deletes order `id` from `std/db/store`, returning `204 No Content` on success, `400 Bad Request` on invalid ID, or `404 Not Found` if missing.

- Given `len(id) <= 64`
- Returns `len(result) >= 8`
