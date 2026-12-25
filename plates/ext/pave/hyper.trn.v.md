# ext/pave/hyper

Pave HATEOAS hypermedia request inspection (`is_pave_request`, `is_pave_boosted`,
`pave_target_header`, `pave_trigger_id`), response header helpers (`pave_redirect`,
`pave_with_trigger`, `pave_with_reswap`, `pave_with_retarget`, `pave_with_push_url`), and the
embedded, zero-CDN, Z3-verified Terrane WebAssembly HATEOAS client (`pave_client_wasm_b64`,
`pave_client_script_tag`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `is_pave_request(headers: bytes) -> bool`

Returns `true` iff the incoming normalized request headers include `Pave-Request: true`.

| headers | returns |
| --- | --- |
| "host: localhost\npave-request: true\n" | true |
| "host: localhost\n" | false |

### `is_pave_boosted(headers: bytes) -> bool`

Returns `true` iff the incoming normalized request headers include `Pave-Boosted: true`.

| headers | returns |
| --- | --- |
| "pave-boosted: true\n" | true |
| "pave-request: true\n" | false |

### `is_pave_history_restore(headers: bytes) -> bool`

Returns `true` iff the incoming normalized request headers include
`Pave-History-Restore-Request: true`.

| headers | returns |
| --- | --- |
| "pave-history-restore-request: true\n" | true |
| "pave-request: true\n" | false |

### `pave_target_header(headers: bytes) -> bytes`

Returns the value of the `Pave-Target` request header, or empty bytes if absent.

| headers | returns |
| --- | --- |
| "pave-target: orders-list\n" | "orders-list" |
| "host: localhost\n" | "" |

### `pave_trigger_id(headers: bytes) -> bytes`

Returns the value of the `Pave-Trigger` request header, or empty bytes if absent.

| headers | returns |
| --- | --- |
| "pave-trigger: create-btn\n" | "create-btn" |
| "" | "" |

### `pave_current_url(headers: bytes) -> bytes`

Returns the value of the `Pave-Current-Url` request header, or empty bytes if absent.

| headers | returns |
| --- | --- |
| "pave-current-url: http://localhost/notes\n" | "http://localhost/notes" |
| "" | "" |

### `pave_redirect(url: bytes) -> bytes`

Encodes a `200 OK` empty response carrying `Pave-Redirect: <url>` when
`std/html/builder::html_safe_href(url)` holds (neutralizing unsafe schemes to `/`).

- Returns `len(result) >= 8`

### `pave_with_refresh(resp: bytes) -> bytes`

Attaches `Pave-Refresh: true` to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `pave_with_trigger(resp: bytes, event: bytes) -> bytes`

Attaches a `Pave-Trigger` response header to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `pave_with_reswap(resp: bytes, strategy: bytes) -> bytes`

Attaches a `Pave-Reswap` response header to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `pave_with_retarget(resp: bytes, selector: bytes) -> bytes`

Attaches a `Pave-Retarget` response header to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `pave_with_push_url(resp: bytes, url: bytes) -> bytes`

Attaches a `Pave-Push-Url` response header to `resp` when `url` is safe (falling back to `resp`
unchanged if unsafe).

- Returns `len(result) >= len(resp)`

### `pave_client_wasm_b64() -> bytes`

Returns the base64-encoded Z3-verified `ext/pave/client` WebAssembly binary (`Only: alloc, dom`).

- Returns `len(result) >= 64`

### `pave_client_script_tag() -> bytes`

Returns a single self-contained `<script>` tag embedding `ext/browser/bridge` (`window.TerraneWasm`)
and booting the verified `ext/pave/client` WebAssembly HATEOAS driver—zero external CDN scripts.

- Returns `len(result) >= 128`

### `pave_client_script_tag_nonce(nonce: bytes) -> bytes`

Returns the self-contained `<script nonce="...">` Pave client bootstrap tag with an HTML-escaped
CSP `nonce` attribute so apps can enforce strict nonce-based Content-Security-Policy without
`'unsafe-inline'`.

- Returns `len(result) >= 128`
