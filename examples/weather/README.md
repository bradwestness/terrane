# `examples/weather` — Real-World Open-Meteo Dashboard, RSS Feed & CLI

A full-featured Terrane web application and CLI backed by the live **Open-Meteo HTTPS API**
(`geocoding-api.open-meteo.com` and `api.open-meteo.com`) with zero API keys required.

## What It Demonstrates

- **Resilient Outbound HTTPS Client (`ext/http/client` + `ext/resilience`):** Fetches geocoding and
  7-day forecast JSON with `Retry-After`-aware exponential full-jitter retries, circuit breaker
  protection, and automatic `zstd`/`gzip`/`deflate` response decompression under Z3-proved
  decompression-bomb ceilings.
- **Persistent TTL Cache with Stale-on-Error Fallback (`ext/storage/cache` + `std/db/file_store`):**
  Caches forecasts on disk (`weather.tkv`), serves fresh cached forecasts immediately, and gracefully
  falls back to stale data if upstream Open-Meteo is unreachable—plus saved favorite cities.
- **Multi-Format Compile-Time Templates (`ext/pave`):** Renders both **HTML5 + Pave Wasm HATEOAS** pages/partials
  (`views/*.html`) and a **strict XML RSS 2.0 feed** (`views/feed.xml`) with automatic escaping,
  content-fingerprinted CSS, and 16 inline Lucide weather SVG icons.
- **Server Compression & Security Middleware (`ext/http/middleware`):** Negotiates `zstd > gzip >
  deflate` response compression with `Vary: Accept-Encoding` and standard security headers.
- **Declarative `## Config`, `/healthz`/`/readyz` & `terrane dev` Hot Reload:** Layered CLI/env
  configuration with automatic browser reload (`/__dev/boot`) during development.

## Project Layout

```text
examples/weather/
├── _plate.trn.v.md   # Permissions, ## Config, ## Assets, and ext/* dependencies
├── api.trn.v.md      # Open-Meteo geocoding/forecast client, JSON parser, TTL cache & favorites
├── web.trn.v.md      # Pave HTML + native Wasm HATEOAS + XML RSS 2.0 route handlers
├── main.trn.v.md     # Dual-mode CLI (`forecast`, `search`, `serve`) entrypoint
├── views/            # Compile-time verified HTML5 & XML RSS 2.0 templates
├── assets/           # Fingerprinted CSS + 16 Lucide weather SVG icons
└── .trn/             # Agent-authored hidden Terrane implementations
```

## Configuration

| Key | CLI Flag | Env Var | Default | Constraints |
| --- | --- | --- | --- | --- |
| `host` | `--host` | `WEATHER_HOST` | `127.0.0.1` | non-empty |
| `port` | `--port` | `WEATHER_PORT` | `8080` | `0..=65535` |
| `db_path` | `--db` | `WEATHER_DB` | `weather.tkv` | non-empty |
| `cache_ttl` | `--cache-ttl` | `WEATHER_CACHE_TTL` | `600` | `0..=86400` |
| `geo_base` | `--geo-base` | `WEATHER_GEO_BASE` | `https://geocoding-api.open-meteo.com` | non-empty |
| `api_base` | `--api-base` | `WEATHER_API_BASE` | `https://api.open-meteo.com` | non-empty |
| `unit` | `--unit` | `WEATHER_UNIT` | `f` | non-empty (`f` or `c`) |
| `dev` | `--dev` | `WEATHER_DEV` | `false` | live-reload toggle |

## HTTP Endpoints

| Method | Path | Description |
| --- | --- | --- |
| `GET` | `/` | Main weather dashboard with saved cities & city search |
| `GET` | `/search?q=...` | Pave live city geocoding results |
| `GET` | `/forecast?lat=...&lon=...&name=...&unit=f\|c` | Current conditions + 7-day forecast page/partial |
| `GET` | `/feed.xml?lat=...&lon=...&name=...` | Strict XML RSS 2.0 7-day forecast feed (`views/feed.xml`) |
| `POST` | `/favorites` / `/favorites/remove` | Save or remove pinned cities in `weather.tkv` |
| `GET` | `/healthz`, `/readyz` | Service health & readiness JSON probes |
| `GET` | `/static/*` | Content-fingerprinted CSS and static assets |

## Verify, Build, and Run

```bash
# 1. Verify all Z3 contracts, HTML5/XML views, and config wiring
terrane verify examples/weather

# 2. Run live with automatic rebuild + browser reload on save
terrane dev examples/weather -- serve --dev --port 8080
# Open http://127.0.0.1:8080

# 3. Build a standalone single-file native executable
terrane build examples/weather --native -o weather
./weather serve --port 8080 --unit f

# 4. Use from the CLI without starting a server
./weather search "Minneapolis"
./weather forecast "Minneapolis" --unit f

# 5. Cross-compile for other platforms
terrane build examples/weather --native --target linux-arm64 -o weather-linux-arm64
terrane build examples/weather --native --target macos-arm64 -o weather-macos-arm64
terrane build examples/weather --native --target windows-x86_64 -o weather.exe
```
