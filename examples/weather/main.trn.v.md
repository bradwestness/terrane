# weather/main

Standalone native CLI & HTTP/1.1 Weather Dashboard server (`examples/weather`).

## Permissions
- Only: `alloc, async, clock, rng, fs, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/http` (allow: `alloc, clock, fs, net`)
- `ext/cli` (allow: `alloc, io`)
- `ext/http` (allow: `alloc, async, io, clock, rng, fs, net`)
- `ext/pave` (allow: `alloc, net`)
- `ext/config` (allow: `alloc, fs, io`)
- `ext/host` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `main(args: bytes) -> int`

Parses CLI options (`--host`, `--port`, `--db`, `--cache-ttl`, `--geo-base`, `--api-base`,
`--dev`, `--help`, `--version`) and runs either the live Pave Weather Dashboard server (default / `serve`,
with optional `--dev` browser live-reload endpoint `/__dev/boot` for `terrane dev`) or a one-shot
terminal weather summary (`now <city>`).

- Returns `result == 0 or result == 1 or result == 2`
