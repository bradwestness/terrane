# weather/api

Open-Meteo HTTPS client, compressed response decoder (with Z3-proved bomb limits),
persistent TTL forecast cache, favorite cities store, and JSON span extractors.

## Permissions
- Only: `alloc, clock, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)
- `std/compress` (allow: `alloc`)
- `std/http` (allow: `alloc, clock, fs, http, net`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `url_encode(src: bytes) -> bytes`

Percent-encodes `src` for safe inclusion in URL query parameters (`A-Z`, `a-z`, `0-9`, `-`,
`_`, `.`, `~` unchanged; all other bytes encoded as `%XX`).

| src | returns |
| --- | --- |
| "Minneapolis" | "Minneapolis" |
| "New York" | "New%20York" |
| "a+b&c=1" | "a%2Bb%26c%3D1" |
| "" | "" |

### `fetch_json_compressed(url: bytes) -> ApiFetch`

Executes an HTTP/HTTPS `GET` request advertising `Accept-Encoding: gzip, deflate`, retries
transient transport/5xx/429 responses via `std/http/fetch::request_with_retry`, and
transparently decompresses `gzip`, `deflate` (RFC 1950 zlib or raw DEFLATE), or `zstd`
responses under a strict Z3-proved `std/http/encoding::compute_bomb_limit` ceiling.

### `search_cities_json(geo_base: bytes, query: bytes) -> ApiFetch`

Queries `<geo_base>/v1/search?name=<encoded>&count=6&language=en&format=json` and returns
validated Open-Meteo geocoding JSON.

### `get_forecast_cached(api_base: bytes, db_path: bytes, cache_ttl_s: int, lat: bytes, lon: bytes, tunit: bytes, force_refresh: bool) -> ForecastResult`

Returns Open-Meteo current + 7-day forecast JSON from the local TTL cache when fresh (unless
`force_refresh` is true), otherwise fetches live from `<api_base>/v1/forecast`, updates the
cache, and falls back to stale cached data if upstream is temporarily unavailable.

### `load_favorites(db_path: bytes) -> bytes`

Loads the newline-delimited favorite cities (`lat|lon|name|region`) from `db_path`, seeding
default cities (`Minneapolis`, `Tokyo`, `London`) on first run.

### `add_favorite(db_path: bytes, lat: bytes, lon: bytes, name: bytes, region: bytes) -> bytes`

Adds or deduplicates a city in the persistent favorites list (capped at 12 entries) and returns
the updated newline-delimited list.

### `remove_favorite(db_path: bytes, lat: bytes, lon: bytes) -> bytes`

Removes the favorite matching `(lat, lon)` from `db_path` and returns the updated list.

### `json_span_obj(src: bytes, start: int, end: int, key: bytes, out_span: buf) -> bool`

Finds object field `key` within `src[start..end)` and writes `[val_start, val_end]` to `out_span`.

### `json_raw_field(src: bytes, start: int, end: int, key: bytes, fallback: bytes) -> bytes`

Returns the trimmed raw JSON value text of `key` within object `src[start..end)` (useful for
decimal numbers like `"35.0"`), or `fallback` if missing.

### `json_str_field(src: bytes, start: int, end: int, key: bytes, fallback: bytes) -> bytes`

Returns the unescaped string value of `key` within object `src[start..end)`, or `fallback`.

### `json_i64_field(src: bytes, start: int, end: int, key: bytes, fallback: int) -> int`

Returns the integer value of `key` within object `src[start..end)`, or `fallback`.

### `json_arr_raw(src: bytes, start: int, end: int, idx: int, fallback: bytes) -> bytes`

Returns the raw JSON value text at element `idx` of array `src[start..end)`, or `fallback`.

### `json_arr_str(src: bytes, start: int, end: int, idx: int, fallback: bytes) -> bytes`

Returns the unescaped string element `idx` of array `src[start..end)`, or `fallback`.

### `json_arr_i64(src: bytes, start: int, end: int, idx: int, fallback: int) -> int`

Returns the integer element `idx` of array `src[start..end)`, or `fallback`.
