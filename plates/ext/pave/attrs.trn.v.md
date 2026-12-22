# ext/pave/attrs

Declarative Pave / HTMX attribute helpers extending `std/html/builder::HtmlBuilder`. Inherits
`HtmlBuilder`'s representation invariant automatically across Plates and preserves Z3-verified
open-tag (`in_open_tag == 1`) and balanced nesting (`depth == old(depth)`) framing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/html` (allow: `alloc`)

## Limits
- Wasm size: <= 12 KB
- Fuel: <= 250,000
- Overflow: checked

## Behavior

### `hx_get(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `hx-get` attribute on the currently open HTML start tag (neutralizing unsafe schemes like `javascript:` to `#`).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_post(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `hx-post` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_put(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `hx-put` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_patch(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `hx-patch` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_delete(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `hx-delete` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_target(h: std/html/builder::HtmlBuilder, selector: bytes) -> unit`

Emits an HTML-escaped `hx-target` CSS selector attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_swap(h: std/html/builder::HtmlBuilder, strategy: bytes) -> unit`

Emits an HTML-escaped `hx-swap` strategy attribute (`innerHTML`, `outerHTML`, `beforeend`, etc.).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_swap_oob(h: std/html/builder::HtmlBuilder, value: bytes) -> unit`

Emits an HTML-escaped `hx-swap-oob` out-of-band swap attribute (`true`, `innerHTML:#banner`, etc.).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_trigger(h: std/html/builder::HtmlBuilder, spec: bytes) -> unit`

Emits an HTML-escaped `hx-trigger` event specification attribute.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_vals(h: std/html/builder::HtmlBuilder, json_vals: bytes) -> unit`

Emits an HTML-escaped `hx-vals` JSON attribute payload.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_confirm(h: std/html/builder::HtmlBuilder, message: bytes) -> unit`

Emits an HTML-escaped `hx-confirm` confirmation prompt attribute.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_boost(h: std/html/builder::HtmlBuilder) -> unit`

Emits `hx-boost="true"` on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `hx_ext(h: std/html/builder::HtmlBuilder, ext_name: bytes) -> unit`

Emits an HTML-escaped `hx-ext` attribute (e.g. `"sse"`) on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `sse_connect(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `sse-connect` attribute on the currently open HTML start tag (neutralizing unsafe schemes like `javascript:` to `#`).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `sse_swap(h: std/html/builder::HtmlBuilder, event_name: bytes) -> unit`

Emits an HTML-escaped `sse-swap` attribute naming the SSE event to swap into this element.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `sse_close(h: std/html/builder::HtmlBuilder, event_name: bytes) -> unit`

Emits an HTML-escaped `sse-close` attribute naming the SSE event that cleanly closes the EventSource.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`
