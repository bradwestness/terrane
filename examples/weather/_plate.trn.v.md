# weather

Real-world Terrane Weather & 7-Day Forecast Dashboard backed by the live Open-Meteo HTTPS API
(`geocoding-api.open-meteo.com` + `api.open-meteo.com`).

Demonstrates end-to-end Terrane web application architecture using `plates/ext/`:
- Terrane Web UI (`ext/http/{middleware,server}` + `ext/htmx` + compile-time verified `views/*.{html,xml}` templates & `## Assets` static bundle + HTMX + Pico CSS + inline Lucide SVGs)
- Outbound HTTPS JSON client (`ext/http/client`) with automatic `gzip`/`deflate`/`zstd`
  decompression under Z3-proved bomb ceilings and `Retry-After`-aware full-jitter backoff
- Inbound HTTP/1.1 middleware (`ext/http/middleware`: `zstd > gzip > deflate` response
  compression, `Vary: Accept-Encoding`, security headers, HTMX detection, and `--dev` live-reload)
- Persistent local TTL cache with stale-on-error fallback (`ext/storage/cache`) and favorites (`std/db/file_store`)
- Ergonomic CLI flag/command handling (`ext/cli/app`)

## Permissions
- Only: `alloc, clock, rng, fs, http, io, net`

## Assets
- `/static/` <- `assets/`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)
- `std/http` (allow: `alloc, clock, fs, http, net`)
- `ext/http` (allow: `alloc, io, clock, rng, fs, http, net`)
- `ext/htmx` (allow: `alloc`)
- `ext/storage` (allow: `alloc, clock, fs`)
- `ext/cli` (allow: `alloc, io`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
