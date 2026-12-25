# ext/pave/client

Z3-verified Terrane WebAssembly HATEOAS client (`Only: alloc, dom`) replacing third-party JS
libraries for declarative `pave-get`, `pave-post`, `pave-put`, `pave-patch`, `pave-delete`,
`pave-target`, `pave-swap` (including in-place DOM `morph` and `transition:true` View Transitions),
`pave-trigger`, `pave-push-url`, `pave-boost`, `pave-indicator`, `pave-disabled-elt`,
`pave-encoding` (`FormData` file uploads), `pave-swap-oob`, `popstate` history restoration, `422`
validation swaps, and server response headers (`Pave-Redirect`, `Pave-Retarget`, `Pave-Reswap`,
`Pave-Trigger`, `Pave-Push-Url`, `Pave-Refresh`).

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/browser` (allow: `alloc, dom`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `should_swap_status(status: int) -> bool`

Returns `true` iff HTTP status code `status` should swap its HTML response into the target
(`200..399` or `422 Unprocessable Entity` for inline validation error re-renders).

- Returns `result == ((status >= 200 and status < 400) or status == 422)`

| status | returns |
| --- | --- |
| 200 | true |
| 201 | true |
| 302 | true |
| 400 | false |
| 404 | false |
| 422 | true |
| 500 | false |

### `is_safe_url(url: bytes) -> bool`

Returns `true` iff `url` is a safe navigation/history target (relative path `/`, `./`, `../`, `?`,
`#`, or `http://`/`https://`), rejecting dangerous schemes such as `javascript:`, `data:`, and
`vbscript:` case-insensitively.

| url | returns |
| --- | --- |
| "/notes/42" | true |
| "https://example.com/ok" | true |
| "javascript:alert(1)" | false |
| "JaVaScRiPt:alert(1)" | false |
| "data:text/html,hi" | false |
| "" | false |

### `has_flag(flags: bytes, ch: int) -> bool`

Returns `true` iff ASCII flag byte `ch` appears in packet flag string `flags`.

| flags | ch | returns |
| --- | --- | --- |
| "BT" | 66 | true |
| "BT" | 84 | true |
| "BT" | 72 | false |
| "" | 66 | false |

### `mode_has_transition(mode: bytes) -> bool`

Returns `true` iff swap strategy `mode` requests View Transitions (`transition:true`).

| mode | returns |
| --- | --- |
| "innerHTML transition:true" | true |
| "morph transition:true" | true |
| "innerHTML" | false |

### `mount() -> unit`

Seeds initial history state, registers delegated click (including boosted `a[href]`), form-submit
(including boosted `<form>` and `FormData` file uploads), input, change, and `window` `popstate`
HATEOAS listeners using first-class capturing closures over `ext/browser/dom`, and initializes
declarative `[pave-sse]` subscriptions.

### `dispatch_packet(pkt: bytes) -> unit`

Parses a Pave HATEOAS action packet (`method`, `url`, `target`, `swap`, `push_url`, `body`, `event`,
and optional `req_id`, `flags`, `trigger_id`), appends query parameters for `GET`/`HEAD` requests,
executes `dom::fetch_pave`, honors server `Pave-Refresh`, `Pave-Redirect` (with safe-URL
validation), `Pave-Retarget`, `Pave-Reswap`, `Pave-Push-Url`, and `Pave-Trigger` headers, swaps or
morphs HTML on `2xx`/`3xx`/`422` (with optional `document.startViewTransition`), and pushes history
state for non-restore navigations.
