# weather

Real-world Terrane Weather & 7-Day Forecast Dashboard backed by the live Open-Meteo HTTPS API
(`geocoding-api.open-meteo.com` + `api.open-meteo.com`).

Demonstrates end-to-end Terrane web application architecture using **Pave** (`plates/ext/pave/`) and `plates/ext/`:
- **Pave** web framework (`ext/pave/{page,hyper,dev}` + compile-time verified `views/*.{html,xml}` templates & `## Assets` static bundle + native Terrane Wasm HATEOAS + Pico CSS + inline Lucide SVGs)
- Outbound HTTPS JSON client (`ext/http/client`) with automatic `gzip`/`deflate`/`zstd`
  decompression under Z3-proved bomb ceilings and `Retry-After`-aware full-jitter backoff
- Inbound HTTP/1.1 middleware (`ext/http/middleware`: `zstd > gzip > deflate` response
  compression, `Vary: Accept-Encoding`, and security headers)
- Persistent local TTL cache with stale-on-error fallback (`ext/storage/cache`) and favorites (`std/db/file_store`)
- Ergonomic CLI flag/command handling (`ext/cli/app`)

## Permissions
- Only: `alloc, async, clock, rng, fs, io, net`

## Assets
- `/static/` <- `assets/`

## Config
| Key | Type | Default | Env | Flag | Constraints |
| --- | --- | --- | --- | --- | --- |
| `host` | `bytes` | `"127.0.0.1"` | `WEATHER_HOST` | `--host` | non-empty |
| `port` | `int` | `8080` | `WEATHER_PORT` | `--port` | `0..=65535` |
| `db_path` | `bytes` | `"weather.tkv"` | `WEATHER_DB` | `--db` | non-empty |
| `cache_ttl` | `int` | `600` | `WEATHER_CACHE_TTL` | `--cache-ttl` | `0..=86400` |
| `geo_base` | `bytes` | `"https://geocoding-api.open-meteo.com"` | `WEATHER_GEO_BASE` | `--geo-base` | non-empty |
| `api_base` | `bytes` | `"https://api.open-meteo.com"` | `WEATHER_API_BASE` | `--api-base` | non-empty |
| `unit` | `bytes` | `"f"` | `WEATHER_UNIT` | `--unit` | non-empty |
| `dev` | `bool` | `false` | `WEATHER_DEV` | `--dev` | |

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)
- `std/http` (allow: `alloc, clock, fs, net`)
- `ext/http` (allow: `alloc, async, io, clock, rng, fs, net`)
- `ext/pave` (allow: `alloc, net`)
- `ext/storage` (allow: `alloc, clock, fs`)
- `ext/cli` (allow: `alloc, io`)
- `ext/config` (allow: `alloc, fs, io`)
- `ext/host` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
