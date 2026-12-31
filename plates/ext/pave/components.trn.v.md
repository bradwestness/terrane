# ext/pave/components

Light-DOM ("HTML") Web Components kit (`<pave-copy>`, `<pave-dialog>`, `<pave-toast>`,
`<pave-tabs>`, `<pave-hotkey>`, `<pave-dropdown>`, `<pave-confirm>`) — the idiomatic Pave escape
hatch for the 5% of instant local client interactions that do not belong in HATEOAS server
round-trips.

Zero Node.js, zero npm, zero Shadow DOM CSS barriers: every custom element progressively enhances
standard server-rendered HTML, inherits page CSS and live dark/light tokens automatically, plays
cleanly with `pave-swap="morph"` and `pave-preserve`, and works identically across **Pave (Web)**
and **Pave Desktop** (including `window.paveSend(...)` actions).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Guidance
- Use Pave HATEOAS (`pave-get`/`pave-post`/`pave-swap`/`pave-sse`) for 95% of UI, and Light-DOM Web Components (`ext/pave/components` or custom Light-DOM elements, optionally backed by `client/*.trn` `@wasm`) for the 5% requiring instant local client state or browser APIs.
- Embed once in your layout `<head>` or end of `<body>` via `pave_components_script_tag_nonce(nonce)` (paired with `ext/pave/guard::csp_nonce`).
- Mark stateful custom element subtrees with `pave-preserve` (or `pave-preserve="children"` to still morph attributes) when morphing parent fragments via `ext/pave/client`.

## Behavior

### `pave_components_js() -> bytes`

Returns the compact, idempotent, zero-dependency JavaScript runtime registering the 7 Light-DOM
custom elements (`<pave-copy>`, `<pave-dialog>`, `<pave-toast>`, `<pave-tabs>`, `<pave-hotkey>`,
`<pave-dropdown>`, `<pave-confirm>`).

- Returns `len(result) >= 256`

### `pave_components_script_tag() -> bytes`

Returns a self-contained `<script>...</script>` tag registering the Pave Light-DOM Web Components.

- Returns `len(result) >= 256`

### `pave_components_script_tag_nonce(nonce: bytes) -> bytes`

Returns a CSP-safe `<script nonce="...">...</script>` tag registering the Pave Light-DOM Web
Components (attribute-escaping `nonce`, or emitting `<script>` when `nonce` is empty).

- Given `len(nonce) <= 256`
- Returns `len(result) >= 256`

### `pave_copy_html(value: bytes, label: bytes) -> bytes`

Renders an XSS-safe Light-DOM `<pave-copy value="..."><button type="button">...</button></pave-copy>`
component for one-click clipboard copy.

- Given `len(value) <= 4096 and len(label) <= 256`
- Returns `len(result) >= 32`

| value | label | returns |
| --- | --- | --- |
| "terrane install ." | "Copy" | "<pave-copy value=\"terrane install .\"><button type=\"button\">Copy</button></pave-copy>" |
| "a\"b<c>" | "<ok>" | "<pave-copy value=\"a&quot;b&lt;c&gt;\"><button type=\"button\">&lt;ok&gt;</button></pave-copy>" |

### `pave_toast_html(message: bytes, kind: bytes, timeout_ms: int) -> bytes`

Renders an XSS-safe Light-DOM `<pave-toast>` status alert (`role="status"`, `aria-live="polite"`,
clamped `0..=60000` ms auto-dismiss timeout, sanitized CSS kind class, and `[data-pave-dismiss]`
close button).

- Given `len(message) <= 2048 and len(kind) <= 32`
- Returns `len(result) >= 32`

### `pave_hotkey_html(key_combo: bytes, target_sel: bytes, action: bytes) -> bytes`

Renders an XSS-safe `<pave-hotkey key="..." target="..." action="..."></pave-hotkey>` declarative
keyboard shortcut element.

- Given `len(key_combo) <= 64 and len(target_sel) <= 256 and len(action) <= 32`
- Returns `len(result) >= 24`

| key_combo | target_sel | action | returns |
| --- | --- | --- | --- |
| "mod+k" | "#search" | "focus" | "<pave-hotkey key=\"mod+k\" target=\"#search\" action=\"focus\"></pave-hotkey>" |

### `pave_dropdown_html(label: bytes, menu_html: bytes) -> bytes`

Renders an accessible Light-DOM `<pave-dropdown>` toggle button (`aria-expanded="false"`,
`aria-haspopup="menu"`, XSS-escaped `label`) paired with a hidden `[data-pave-menu]` container
wrapping compiled `menu_html`.

- Given `len(label) <= 256 and len(menu_html) <= 16384`
- Returns `len(result) >= 32`

### `pave_confirm_html(message: bytes, confirm_label: bytes, inner_html: bytes) -> bytes`

Renders an accessible Light-DOM `<pave-confirm message="..." confirm-label="...">` wrapper around
compiled `inner_html` (button or `<form>`) that gates destructive clicks or submissions behind a
native `<dialog>` confirmation modal instead of `window.confirm()`.

- Given `len(message) <= 512 and len(confirm_label) <= 64 and len(inner_html) <= 8192`
- Returns `len(result) >= 32`
