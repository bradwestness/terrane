# ext/browser/ux

Pure-Terrane, Z3-verified browser input, observer, layout, timer, mobile PWA, navigation,
connectivity, gamepad, and device-sensor APIs (`Only: alloc, dom`) lowered over `ext/browser/js`:
Keyboard/Pointer/Touch/Drag-and-Drop events, `ResizeObserver`/`IntersectionObserver`/`MutationObserver`,
`matchMedia`, `focus`/`scrollIntoView`/`getBoundingClientRect`, cancellable `setTimeout`/`setInterval`/
`requestAnimationFrame`, Web Share, App Badging, Vibration, Page Visibility, `popstate`/History,
online/offline events, Gamepad, and `devicemotion`/`deviceorientation`.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `on_key(sel: bytes, event: bytes, cb: ext/browser/js::TextCallback) -> unit`
Subscribes to keyboard event `event` (`"keydown"`/`"keyup"`) on `sel` (or `window` when `sel` is
empty), delivering `"<key>|<code>|<ctrl>|<shift>|<alt>|<meta>"`.
- Unchecked: `browser KeyboardEvent host FFI`

### `on_pointer(sel: bytes, event: bytes, cb: ext/browser/js::TextCallback) -> unit`
Subscribes to pointer event `event` on `sel`, delivering `"<clientX>|<clientY>|<button>|<pointerType>"`.
- Unchecked: `browser PointerEvent host FFI`

### `on_touch(sel: bytes, event: bytes, cb: ext/browser/js::TextCallback) -> unit`
Subscribes to touch event `event` on `sel`, delivering `"<touchCount>|<clientX>|<clientY>"`.
- Unchecked: `browser TouchEvent host FFI`

### `on_drag_drop(sel: bytes, cb: ext/browser/js::TextCallback) -> unit`
Wires `dragover` and `drop` on `sel` (calling `preventDefault()`), delivering `"<fileCount>|<plainText>"`.
- Unchecked: `browser Drag-and-Drop host FFI`

### `observe_resize(sel: bytes, cb: ext/browser/js::TextCallback) -> int`
Observes element `sel` via `ResizeObserver`, delivering `"<width>|<height>"` and returning the observer handle.
- Unchecked: `browser ResizeObserver host FFI`

### `observe_intersection(sel: bytes, cb: ext/browser/js::TextCallback) -> int`
Observes element `sel` via `IntersectionObserver`, delivering `"<0|1>|<ratioStr>"` and returning the observer handle.
- Unchecked: `browser IntersectionObserver host FFI`

### `observe_mutation(sel: bytes, child_list: bool, subtree: bool, attrs: bool, cb: ext/browser/js::TextCallback) -> int`
Observes element `sel` via `MutationObserver`, delivering the mutation record count and returning the observer handle.
- Unchecked: `browser MutationObserver host FFI`

### `observer_disconnect(obs: int) -> unit`
Calls `obs.disconnect()` and drops observer handle `obs`.
- Unchecked: `browser Observer host FFI`

### `match_media(query: bytes) -> bool`
Returns `window.matchMedia(query).matches` (`false` if unsupported).
- Unchecked: `browser matchMedia host FFI`

### `on_media_change(query: bytes, cb: ext/browser/js::TextCallback) -> int`
Subscribes `cb("1" | "0")` to `window.matchMedia(query)` `"change"` events and returns the `MediaQueryList` handle.
- Unchecked: `browser matchMedia host FFI`

### `focus_el(sel: bytes) -> unit`
Focuses the first element matching `sel`.
- Unchecked: `browser focus host FFI`

### `scroll_into_view(sel: bytes, smooth: bool) -> unit`
Scrolls the first element matching `sel` into view (`"smooth"` or `"auto"`).
- Unchecked: `browser scrollIntoView host FFI`

### `get_rect(sel: bytes) -> bytes`
Returns `"<x>|<y>|<width>|<height>"` from `el.getBoundingClientRect()` (or `""` if not found).
- Unchecked: `browser getBoundingClientRect host FFI`

### `timeout_set(ms: int, cb: ext/browser/js::TextCallback) -> int`
Schedules `window.setTimeout` and returns its cancellable integer timer ID.
- Unchecked: `browser setTimeout host FFI`

### `timeout_clear(id: int) -> unit`
Cancels a scheduled timeout via `window.clearTimeout(id)`.
- Unchecked: `browser clearTimeout host FFI`

### `interval_set(ms: int, cb: ext/browser/js::TextCallback) -> int`
Schedules `window.setInterval` and returns its cancellable integer interval ID.
- Unchecked: `browser setInterval host FFI`

### `interval_clear(id: int) -> unit`
Cancels an active interval via `window.clearInterval(id)`.
- Unchecked: `browser clearInterval host FFI`

### `raf_request(cb: ext/browser/js::TextCallback) -> int`
Requests an animation frame via `window.requestAnimationFrame` and returns its cancellable integer ID.
- Unchecked: `browser requestAnimationFrame host FFI`

### `raf_cancel(id: int) -> unit`
Cancels a pending animation frame via `window.cancelAnimationFrame(id)`.
- Unchecked: `browser cancelAnimationFrame host FFI`

### `web_share(title: bytes, text: bytes, url: bytes, cb: ext/browser/js::TextCallback) -> bool`
Invokes native OS share sheet via `navigator.share({ title, text, url })`, delivering `"ok"` or `"err"`.
- Unchecked: `browser Web Share host FFI`

### `badge_set(count: int) -> bool`
Sets the PWA app icon badge count via `navigator.setAppBadge(count)`.
- Unchecked: `browser App Badging host FFI`

### `badge_clear() -> bool`
Clears the PWA app icon badge via `navigator.clearAppBadge()`.
- Unchecked: `browser App Badging host FFI`

### `vibrate(ms: int) -> bool`
Triggers device haptic vibration via `navigator.vibrate(ms)`.
- Unchecked: `browser Vibration API host FFI`

### `visibility_state() -> bytes`
Returns `document.visibilityState` (`"visible"` / `"hidden"`).
- Unchecked: `browser Page Visibility host FFI`

### `on_visibility(cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb(document.visibilityState)` to `visibilitychange` on `document`.
- Unchecked: `browser Page Visibility host FFI`

### `on_popstate(cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb(location.pathname + location.search)` to `window` `"popstate"` events.
- Unchecked: `browser History popstate host FFI`

### `history_replace(url: bytes) -> unit`
Replaces the current history entry via `history.replaceState(null, "", url)`.
- Unchecked: `browser History API host FFI`

### `history_back() -> unit`
Navigates back one history entry via `history.back()`.
- Unchecked: `browser History API host FFI`

### `is_online() -> bool`
Returns `navigator.onLine`.
- Unchecked: `browser Navigator onLine host FFI`

### `on_online_change(cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb("1")` on `window` `"online"` and `cb("0")` on `"offline"`.
- Unchecked: `browser online/offline host FFI`

### `gamepad_summary(index: int) -> bytes`
Reads `navigator.getGamepads()[index]` and returns `"<id>|<axesCount>|<buttonsCount>|<btn0Pressed>"`,
or `""` if no gamepad is connected at `index`.
- Unchecked: `browser Gamepad API host FFI`

### `on_device_motion(cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb("<ax>|<ay>|<az>")` to `window` `"devicemotion"` acceleration readings.
- Unchecked: `browser DeviceMotion host FFI`

### `on_device_orientation(cb: ext/browser/js::TextCallback) -> unit`
Subscribes `cb("<alpha>|<beta>|<gamma>")` to `window` `"deviceorientation"` readings.
- Unchecked: `browser DeviceOrientation host FFI`

### `mount_theme_toggle(btn_sel: bytes, storage_key: bytes, follow_system: bool) -> unit`
Wires a zero-boilerplate light/dark theme toggle button matching `btn_sel` against `localStorage`
key `storage_key` (defaulting to `"theme"` when empty) and `<html data-theme="light|dark">`:
reads the current `data-theme` attribute (falling back to `window.matchMedia("(prefers-color-scheme: dark)")`),
syncs `aria-label`, `title`, and `aria-pressed` on mount and on live OS `prefers-color-scheme` changes,
and toggles the theme on click. When `follow_system` is `true`, toggling back to the active OS
preference clears `data-theme` and removes `storage_key` from `localStorage` so the page resumes
tracking OS dark mode automatically; when `false`, clicking always persists an explicit `"light"`
or `"dark"` override.
- Unchecked: `browser theme toggle DOM/matchMedia/localStorage host FFI`
