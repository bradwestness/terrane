# orders_api/tests/reject_bad_route

Negative route-validation test asserting `terrane verify` statically rejects `## Routes` referencing an undeclared handler function.

## Permissions
- Only: `alloc`

## Routes
- `GET /ghost` -> `missing_handler`

## Expect Failure
- Stage: `export`
- Contains: `unknown handler`

## Tests

### `health() -> bytes`
