# invalid_01/main

## Permissions
- Only: `pure`

## Behavior

### `noop(x: int) -> int`
- Returns `result == x`

### `main() -> unit`
Attempts to write a file inside second child of `do`.

- Unchecked: `capability violation fixture`
