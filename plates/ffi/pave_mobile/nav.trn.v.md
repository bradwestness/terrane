# ffi/pave_mobile/nav

Pure, Z3-verified (`Only: alloc`) bounded mobile navigation stack (`MobileNav`, max depth `32`)
for driving Android hardware Back (`MOBILE_EVENT_BACK`) and iOS edge-swipe navigation without
ever popping past the root screen.

## Constants
- `NAV_MAX_DEPTH = 32`

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Invariants
- `MobileNav`: `1 <= depth <= 32 and len(offs) == 32 and len(lens) == 32`

## Behavior

### `mobile_nav_new(root_route: bytes) -> MobileNav`
Creates a `MobileNav` initialized with `root_route` (defaulting to `"/"` when empty) at `depth == 1`.
- Given `len(root_route) <= 256`
- Returns `result.depth == 1`

### `mobile_nav_push(nav: MobileNav, route: bytes) -> bool`
Pushes non-empty `route` onto the stack (up to `NAV_MAX_DEPTH = 32`), returning `false` when full
or empty.
- Given `len(route) <= 256`
- Returns `result == (old(nav.depth) < 32 and len(route) > 0) and (result implies nav.depth == old(nav.depth) + 1) and (not result implies nav.depth == old(nav.depth))`

### `mobile_nav_pop(nav: MobileNav) -> bool`
Pops the top route when `nav.depth > 1`, returning `false` at root (`nav.depth == 1`).
- Returns `result == (old(nav.depth) > 1) and (result implies nav.depth == old(nav.depth) - 1) and (not result implies nav.depth == old(nav.depth))`

### `mobile_nav_replace(nav: MobileNav, route: bytes) -> bool`
Replaces the current top route without changing stack depth (returns `false` if `route` is empty).
- Given `len(route) <= 256`
- Returns `result == (len(route) > 0) and nav.depth == old(nav.depth)`

### `mobile_nav_reset(nav: MobileNav, route: bytes) -> unit`
Resets the stack to a single root entry (`route`, or `"/"` if empty) with `depth == 1`.
- Given `len(route) <= 256`
- Returns `nav.depth == 1`

### `mobile_nav_current(nav: MobileNav) -> bytes`
Returns the active top route string.
- Unchecked: `reads top route slice from MobileNav backing StrBuf`

### `mobile_nav_depth(nav: MobileNav) -> int`
Returns the current stack depth (`1..=32`).
- Returns `result == nav.depth and 1 <= result <= 32`

### `mobile_nav_can_go_back(nav: MobileNav) -> bool`
Returns `true` iff `nav.depth > 1`.
- Returns `result == (nav.depth > 1)`
