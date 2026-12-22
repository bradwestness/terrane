# weather/api

Open-Meteo HTTPS client (`ext/http/client`), persistent TTL forecast cache (`ext/storage/cache`),
and favorite cities store (`std/db/file_store`).

## Permissions
- Only: `alloc, clock, rng, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/db` (allow: `alloc, fs`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, net`)
- `ext/storage` (allow: `alloc, clock, fs`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `search_cities_json(geo_base: bytes, query: bytes) -> ApiFetch`

Queries `<geo_base>/v1/search?name=<encoded>&count=6&language=en&format=json` and returns
validated Open-Meteo geocoding JSON.

- Unchecked: `example application I/O or stateful demo handler`

### `get_forecast_cached(api_base: bytes, db_path: bytes, cache_ttl_s: int, lat: bytes, lon: bytes, tunit: bytes, force_refresh: bool) -> ForecastResult`

Returns Open-Meteo current + 7-day forecast JSON from the local TTL cache when fresh (unless
`force_refresh` is true), otherwise fetches live from `<api_base>/v1/forecast`, updates the
cache, and falls back to stale cached data if upstream is temporarily unavailable.

- Unchecked: `example application I/O or stateful demo handler`

### `load_favorites(db_path: bytes) -> bytes`

Loads the newline-delimited favorite cities (`lat|lon|name|region`) from `db_path`, seeding
default cities (`Minneapolis`, `Tokyo`, `London`) on first run.

- Unchecked: `example application I/O or stateful demo handler`

### `add_favorite(db_path: bytes, lat: bytes, lon: bytes, name: bytes, region: bytes) -> bytes`

Adds or deduplicates a city in the persistent favorites list (capped at 12 entries) and returns
the updated newline-delimited list.

- Unchecked: `example application I/O or stateful demo handler`

### `remove_favorite(db_path: bytes, lat: bytes, lon: bytes) -> bytes`

Removes the favorite matching `(lat, lon)` from `db_path` and returns the updated list.

- Unchecked: `example application I/O or stateful demo handler`

### `json_span_obj(src: bytes, start: int, end: int, key: bytes, out_span: buf) -> bool`

Finds object field `key` within `src[start..end)` and writes `[val_start, val_end]` to `out_span`.

- Unchecked: `example application I/O or stateful demo handler`
