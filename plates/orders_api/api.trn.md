# orders_api/api

Orders JSON HTTP API handlers (`health`, `create_order`, `get_order`, `pay_order`,
`delete_order`) backed by `std/json`, `std/http/server`, capability-confined `std/db`,
and the pluggable `payments/gateway` interface (bound at compile time via `_plate.trn.md`).

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/db` (allow: `alloc, db`)
- `payments` (allow: `alloc`)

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

#### Scenario: returns 200 ok health payload
- When `health()`
- Then `status == 200`
- Then `returns contains "\"status\":\"ok\""`

### `create_order(body: bytes) -> bytes`

Parses JSON `{"id":"<alnum 1..=32>","cents":<int > 0>}`, inserts the unpaid order into `std/db/store`, and returns `201 Created`, `400 Bad Request` on invalid input, or `409 Conflict` if the order ID already exists.

- Given `len(body) <= 4096`
- Returns `len(result) >= 24`

#### Scenario: creates a new unpaid order in db
- Given `db["order:ord-1"] is absent`
- When `create_order("{\"id\":\"ord-1\",\"cents\":2500}")`
- Then `status == 201`
- Then `returns contains "\"cents\":2500"`
- Then `db["order:ord-1"] == "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":false}"`

#### Scenario: rejects duplicate order id with 409
- Given `db["order:ord-1"] = "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":false}"`
- When `create_order("{\"id\":\"ord-1\",\"cents\":2500}")`
- Then `status == 409`

#### Scenario: rejects non-positive cents with 400
- When `create_order("{\"id\":\"ord-2\",\"cents\":0}")`
- Then `status == 400`
- Then `db["order:ord-2"] is absent`

### `get_order(id: bytes) -> bytes`

Fetches order `id` from `std/db/store` and returns `200 OK` JSON, `400 Bad Request` on invalid ID, or `404 Not Found` if missing.

- Given `len(id) <= 64`
- Returns `len(result) >= 24`

#### Scenario: fetches existing order from db
- Given `db["order:ord-1"] = "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":false}"`
- When `get_order("ord-1")`
- Then `status == 200`
- Then `returns contains "\"id\":\"ord-1\""`

#### Scenario: returns 404 when order is missing
- Given `db["order:missing"] is absent`
- When `get_order("missing")`
- Then `status == 404`

### `pay_order(id: bytes) -> bytes`

Charges the bound `payments/gateway` for an existing unpaid order `id` and marks it paid via `std/db/store::compare_and_swap`, returning `200 OK` with updated JSON, `402 Payment Required` if declined by the payment gateway, `404 Not Found` if missing, or `409 Conflict` if already paid.

- Given `len(id) <= 64`
- Returns `len(result) >= 24`

#### Scenario: charges gateway and marks order paid
- Given `db["order:ord-1"] = "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":false}"`
- When `pay_order("ord-1")`
- Then `status == 200`
- Then `returns contains "\"paid\":true"`
- Then `db["order:ord-1"] == "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":true}"`

#### Scenario: declines oversized payment without mutating db
- Given `db["order:ord-big"] = "{\"id\":\"ord-big\",\"cents\":2000000,\"paid\":false}"`
- When `pay_order("ord-big")`
- Then `status == 402`
- Then `db["order:ord-big"] == "{\"id\":\"ord-big\",\"cents\":2000000,\"paid\":false}"`

#### Scenario: rejects already paid order with 409
- Given `db["order:ord-1"] = "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":true}"`
- When `pay_order("ord-1")`
- Then `status == 409`

### `delete_order(id: bytes) -> bytes`

Deletes order `id` from `std/db/store`, returning `204 No Content` on success, `400 Bad Request` on invalid ID, or `404 Not Found` if missing.

- Given `len(id) <= 64`
- Returns `len(result) >= 8`

#### Scenario: deletes existing order from db
- Given `db["order:ord-1"] = "{\"id\":\"ord-1\",\"cents\":2500,\"paid\":true}"`
- When `delete_order("ord-1")`
- Then `status == 204`
- Then `db["order:ord-1"] is absent`
