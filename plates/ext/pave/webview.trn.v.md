# ext/pave/webview

Pure, `Only: alloc` (zero `ffi`) WebView view-controller bridge shared by **Pave Desktop**
(`WebKitGTK`, `WKWebView`, `WebView2`) and **Pave Mobile** (`Android WebView`, `iOS WKWebView`).

Enables the exact same compile-time `views/*.html` + partial-fragment controller architecture as
Pave Web without requiring a localhost HTTP server or embedding raw HTML/JS strings inside `.trn`:
- Declarative `pave-action="export-csv"` (with optional `pave-payload="..."`, `pave-confirm="..."`,
  `pave-debounce="<ms>"`, `pave-indicator="<sel>"`, and `pave-disabled-elt="<sel>"`) on buttons,
  inputs, and `<form pave-action="...">` elements in compiled `views/*.html` templates.
- Generic flicker-free partial DOM swapping (`webview_swap_js`, `webview_swap_outer_js`,
  `webview_swap_append_js`, `webview_swap_prepend_js`, `webview_swap_oob_js`, `webview_set_text_js`,
  `webview_toast_js`) honoring `pave-preserve` on Light-DOM `<pave-*>` Web Components.
- Live light/dark theme synchronization (`webview_theme_js`) and query-style action dispatch
  (`webview_action_name`, `webview_action_payload`, compatible with `ext/pave/page::form_or`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/pave/components` (allow: `alloc`)

## Limits
- Wasm size: <= 44 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Guidance
- Author Pave Desktop and Pave Mobile UIs as compile-time verified `views/*.html` templates and partials (never concatenate HTML or ad-hoc JS patch strings inside `.trn`).
- Inject `@raw(pave_runtime)` once via `webview_runtime_tags()` (which bundles the `pave-action` + `__paveSwap` WebView bridge with `ext/pave/components` Light-DOM Web Components).
- Use `pave-action="<name>"` on buttons/forms and swap compiled partial views with `webview_swap_js("target-id", partial_html)` (or `ffi/pave_desktop/app::desktop_app_swap`).

## Behavior

### `webview_bridge_js() -> bytes`

Returns the compact, idempotent inline JavaScript WebView runtime defining `window.paveSend`,
delegated `pave-action` click/form dispatch, `window.__paveSwap` (preserving `[pave-preserve]`
elements), and `window.__paveTheme`.

- Returns `len(result) >= 256`

### `webview_bridge_script_tag() -> bytes`

Returns `<script>...</script>` wrapping `webview_bridge_js()`.

- Returns `len(result) >= 256`

### `webview_runtime_tags() -> bytes`

Returns the combined `<script>` tags for both `ext/pave/webview` (`window.paveSend`, `pave-action`,
`window.__paveSwap`, `window.__paveTheme`) and `ext/pave/components` (`<pave-copy>`, `<pave-dialog>`,
`<pave-toast>`, `<pave-tabs>`, `<pave-hotkey>`) for single-tag injection into `views/*.html`.

- Returns `len(result) >= 512`

### `webview_swap_js(target_id: bytes, fragment_html: bytes) -> bytes`

Builds a safely JS-escaped `window.__paveSwap(target_id, fragment_html, 0)` call that replaces the
`innerHTML` of `#<target_id>` while preserving any `[pave-preserve]` elements by `id`.

- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Returns `len(result) >= 24`

### `webview_swap_outer_js(target_id: bytes, fragment_html: bytes) -> bytes`

Builds a safely JS-escaped `window.__paveSwap(target_id, fragment_html, 1)` call that replaces the
`outerHTML` of `#<target_id>`.

- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Returns `len(result) >= 24`

### `webview_set_text_js(target_id: bytes, text: bytes) -> bytes`

Builds a safely JS-escaped `window.__paveSwap(target_id, text, 2)` call that updates `textContent`
of `#<target_id>`.

- Given `len(target_id) <= 128 and len(text) <= 4096`
- Returns `len(result) >= 24`

### `webview_swap_append_js(target_id: bytes, fragment_html: bytes) -> bytes`

Builds a safely JS-escaped `window.__paveSwap(target_id, fragment_html, 3)` call that appends
`fragment_html` inside the end of `#<target_id>` (`beforeend`).

- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Returns `len(result) >= 24`

### `webview_swap_prepend_js(target_id: bytes, fragment_html: bytes) -> bytes`

Builds a safely JS-escaped `window.__paveSwap(target_id, fragment_html, 4)` call that prepends
`fragment_html` inside the start of `#<target_id>` (`afterbegin`).

- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Returns `len(result) >= 24`

### `webview_swap_oob_js(fragments_html: bytes) -> bytes`

Builds a safely JS-escaped `window.__paveSwapOob(fragments_html)` call that parses one or more
elements with `id` (and optional `pave-swap-oob="innerHTML|outerHTML|beforeend|afterbegin|true"`)
and updates all matching targets in a single evaluation while preserving `[pave-preserve]` nodes.

- Given `len(fragments_html) <= 32768`
- Returns `len(result) >= 24`

### `webview_toast_js(message: bytes, kind: bytes, timeout_ms: int) -> bytes`

Builds a safely JS-escaped `window.__paveToast(message, kind, ms)` call that mounts a `<pave-toast>`
status banner inside `#pave-toasts` (auto-creating the container if absent) with `timeout_ms`
clamped to `0..=60000`.

- Given `len(message) <= 2048 and len(kind) <= 32`
- Returns `len(result) >= 24`

### `webview_theme_js(is_dark: bool) -> bytes`

Returns the JavaScript snippet updating the document theme (`dark` or `light`) via
`window.__paveTheme` (falling back to `document.documentElement.dataset.theme`).

- Returns `len(result) >= 32`

### `webview_action_name(raw: bytes) -> bytes`

Extracts the action name before the first `?` delimiter in a WebView action token (e.g.
`"set-threshold?85"` -> `"set-threshold"`).

| raw | returns |
| --- | --- |
| "export-csv" | "export-csv" |
| "set-threshold?85" | "set-threshold" |
| "save?title=hi&v=2" | "save" |
| "" | "" |

### `webview_action_payload(raw: bytes) -> bytes`

Extracts the optional payload after the first `?` delimiter in a WebView action token (empty bytes
when absent; compatible with `ext/pave/page::form_or` for form-encoded payloads).

| raw | returns |
| --- | --- |
| "export-csv" | "" |
| "set-threshold?85" | "85" |
| "save?title=hi&v=2" | "title=hi&v=2" |
| "" | "" |
