# ext/pave/attrs

Declarative Pave HATEOAS attribute helpers extending `std/html/builder::HtmlBuilder`. Inherits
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

### `pave_get(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-get` attribute on the currently open HTML start tag (neutralizing unsafe schemes like `javascript:` to `#`).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_post(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-post` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_put(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-put` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_patch(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-patch` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_delete(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-delete` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_target(h: std/html/builder::HtmlBuilder, selector: bytes) -> unit`

Emits an HTML-escaped `pave-target` CSS selector attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_swap(h: std/html/builder::HtmlBuilder, strategy: bytes) -> unit`

Emits an HTML-escaped `pave-swap` strategy attribute (`innerHTML`, `outerHTML`, `beforeend`, etc.).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_swap_oob(h: std/html/builder::HtmlBuilder, value: bytes) -> unit`

Emits an HTML-escaped `pave-swap-oob` out-of-band swap attribute (`true`, `innerHTML:#banner`, etc.).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_trigger(h: std/html/builder::HtmlBuilder, spec: bytes) -> unit`

Emits an HTML-escaped `pave-trigger` event specification attribute (e.g. `"input delay:200ms"`).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_vals(h: std/html/builder::HtmlBuilder, json_vals: bytes) -> unit`

Emits an HTML-escaped `pave-vals` JSON attribute payload.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_confirm(h: std/html/builder::HtmlBuilder, message: bytes) -> unit`

Emits an HTML-escaped `pave-confirm` confirmation prompt attribute.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_boost(h: std/html/builder::HtmlBuilder) -> unit`

Emits `pave-boost="true"` on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_push_url(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-push-url` attribute on the currently open HTML start tag.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_reset(h: std/html/builder::HtmlBuilder) -> unit`

Emits `pave-reset="true"` on the currently open `<form>` tag to clear inputs on successful swap.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_sse(h: std/html/builder::HtmlBuilder, url: bytes) -> unit`

Emits a URL-sanitized `pave-sse` attribute on the currently open HTML start tag (neutralizing unsafe schemes like `javascript:` to `#`).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_sse_swap(h: std/html/builder::HtmlBuilder, event_name: bytes) -> unit`

Emits an HTML-escaped `pave-sse-swap` attribute naming the SSE event to swap into this element.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_sse_close(h: std/html/builder::HtmlBuilder, event_name: bytes) -> unit`

Emits an HTML-escaped `pave-sse-close` attribute naming the SSE event that closes the stream.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_indicator(h: std/html/builder::HtmlBuilder, selector: bytes) -> unit`

Emits an HTML-escaped `pave-indicator` CSS selector attribute designating loading-indicator elements
that receive the `pave-request` class while a request is in flight.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_disabled_elt(h: std/html/builder::HtmlBuilder, selector: bytes) -> unit`

Emits an HTML-escaped `pave-disabled-elt` selector (`"this"` or CSS selector) disabling controls
while a request is in flight to prevent double submission.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_encoding(h: std/html/builder::HtmlBuilder, encoding: bytes) -> unit`

Emits an HTML-escaped `pave-encoding` attribute (e.g. `"multipart/form-data"` for `FormData` file
uploads).

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`

### `pave_transition(h: std/html/builder::HtmlBuilder) -> unit`

Emits `pave-transition="true"` on the currently open HTML start tag to wrap DOM swaps in
`document.startViewTransition` when supported by the browser.

- Given `h.in_open_tag == 1`
- Returns `h.count >= old(h.count) and h.in_open_tag == 1 and h.depth == old(h.depth)`
