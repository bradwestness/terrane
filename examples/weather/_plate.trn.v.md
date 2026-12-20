# weather

Real-world Terrane Weather & 7-Day Forecast Dashboard backed by the live Open-Meteo HTTPS API
(`geocoding-api.open-meteo.com` + `api.open-meteo.com`).

Demonstrates end-to-end Terrane web application architecture:
- MASH-stack UI (`std/http/serve` + `std/html/builder` + HTMX + Pico CSS + inline Lucide SVGs)
- Outbound HTTPS JSON client (`std/http/fetch`) with `Accept-Encoding: gzip, deflate`, automatic
  response decompression (`std/compress/{gzip,deflate,zstd}`) with Z3-proved bomb ceilings, and
  transient retry/backoff
- Inbound HTTP/1.1 server response compression (`std/http/encoding`: `zstd > gzip > deflate`
  with `Vary: Accept-Encoding`), security headers, and per-connection `(arena_scope ...)` keep-alive
- Persistent local favorite cities & TTL response cache (`std/db/file_store`)

## Permissions
- Only: `alloc, clock, fs, http, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)
- `std/compress` (allow: `alloc`)
- `std/http` (allow: `alloc, clock, fs, http, net`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
