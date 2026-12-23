# ext/browser/graphics

Pure-Terrane, Z3-verified browser graphics and display APIs (`Only: alloc, dom`) lowered over
`ext/browser/js`: Canvas 2D (`CanvasRenderingContext2D` including zero-base64 RGBA `ImageData`),
`OffscreenCanvas`, WebGL / WebGL2, WebGPU (`navigator.gpu`), Fullscreen API, Picture-in-Picture,
and Screen Wake Lock.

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

### `canvas_2d(sel: bytes) -> int`
Acquires a `2d` rendering context handle from the `<canvas>` matching `sel` (`0` if unavailable).
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_fill_style(ctx: int, style: bytes) -> unit`
Sets `ctx.fillStyle = style`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_stroke_style(ctx: int, style: bytes) -> unit`
Sets `ctx.strokeStyle = style`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_line_width(ctx: int, width: int) -> unit`
Sets `ctx.lineWidth = width`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_font(ctx: int, font: bytes) -> unit`
Sets `ctx.font = font`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_clear_rect(ctx: int, x: int, y: int, w: int, h: int) -> unit`
Clears rectangle `(x, y, w, h)` on `ctx`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_fill_rect(ctx: int, x: int, y: int, w: int, h: int) -> unit`
Fills rectangle `(x, y, w, h)` on `ctx`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_stroke_rect(ctx: int, x: int, y: int, w: int, h: int) -> unit`
Strokes rectangle `(x, y, w, h)` on `ctx`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_begin_path(ctx: int) -> unit`
Calls `ctx.beginPath()`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_move_to(ctx: int, x: int, y: int) -> unit`
Calls `ctx.moveTo(x, y)`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_line_to(ctx: int, x: int, y: int) -> unit`
Calls `ctx.lineTo(x, y)`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_arc(ctx: int, x: int, y: int, r: int, start_rad: bytes, end_rad: bytes) -> unit`
Calls `ctx.arc(x, y, r, Number(start_rad), Number(end_rad))`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_close_path(ctx: int) -> unit`
Calls `ctx.closePath()`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_fill(ctx: int) -> unit`
Calls `ctx.fill()`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_stroke(ctx: int) -> unit`
Calls `ctx.stroke()`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_fill_text(ctx: int, text: bytes, x: int, y: int) -> unit`
Draws filled text `text` at `(x, y)` on `ctx`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_save(ctx: int) -> unit`
Pushes canvas state (`ctx.save()`).
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_restore(ctx: int) -> unit`
Pops canvas state (`ctx.restore()`).
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_translate(ctx: int, x: int, y: int) -> unit`
Translates the canvas origin by `(x, y)`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_scale(ctx: int, sx: bytes, sy: bytes) -> unit`
Scales the canvas transform by `(Number(sx), Number(sy))`.
- Unchecked: `browser Canvas 2D host FFI`

### `ctx_put_rgba(ctx: int, x: int, y: int, w: int, h: int, rgba: bytes) -> bool`
Blits raw RGBA bytes (`len(rgba) >= w * h * 4`) onto `ctx` at `(x, y)` via `ImageData` with zero base64.
- Unchecked: `browser Canvas 2D ImageData host FFI`

### `ctx_get_rgba(ctx: int, x: int, y: int, w: int, h: int) -> bytes`
Reads raw RGBA pixel bytes for rectangle `(x, y, w, h)` from `ctx` via `getImageData`.
- Unchecked: `browser Canvas 2D ImageData host FFI`

### `offscreen_new(w: int, h: int) -> int`
Constructs `new OffscreenCanvas(w, h)` (`0` if unsupported).
- Unchecked: `browser OffscreenCanvas host FFI`

### `offscreen_2d(osc: int) -> int`
Returns the `2d` context handle of an `OffscreenCanvas`.
- Unchecked: `browser OffscreenCanvas host FFI`

### `offscreen_transfer_from(sel: bytes) -> int`
Calls `canvas.transferControlToOffscreen()` on the `<canvas>` matching `sel` (`0` if unsupported).
- Unchecked: `browser OffscreenCanvas host FFI`

### `canvas_webgl(sel: bytes, webgl2: bool) -> int`
Acquires a `webgl2` (when `webgl2 == true`) or `webgl` context handle from `<canvas>` matching `sel`.
- Unchecked: `browser WebGL host FFI`

### `gl_viewport(gl: int, x: int, y: int, w: int, h: int) -> unit`
Calls `gl.viewport(x, y, w, h)`.
- Unchecked: `browser WebGL host FFI`

### `gl_clear_color(gl: int, r: bytes, g: bytes, b: bytes, a: bytes) -> unit`
Calls `gl.clearColor(Number(r), Number(g), Number(b), Number(a))`.
- Unchecked: `browser WebGL host FFI`

### `gl_clear(gl: int, mask: int) -> unit`
Calls `gl.clear(mask)` (e.g. `16384` for `COLOR_BUFFER_BIT`).
- Unchecked: `browser WebGL host FFI`

### `gl_compile_shader(gl: int, shader_type: int, src: bytes) -> int`
Creates, loads source, and compiles a WebGL shader (`35633` vertex, `35632` fragment), returning its handle.
- Unchecked: `browser WebGL host FFI`

### `gl_link_program(gl: int, vert_shader: int, frag_shader: int) -> int`
Creates a WebGL program, attaches both shaders, links it, and returns the program handle.
- Unchecked: `browser WebGL host FFI`

### `gl_use_program(gl: int, prog: int) -> unit`
Calls `gl.useProgram(prog)`.
- Unchecked: `browser WebGL host FFI`

### `gl_draw_arrays(gl: int, mode: int, first: int, count: int) -> unit`
Calls `gl.drawArrays(mode, first, count)`.
- Unchecked: `browser WebGL host FFI`

### `gpu_supported() -> bool`
Returns `true` iff `navigator.gpu` (WebGPU) is exposed by the browser.
- Unchecked: `browser WebGPU host FFI`

### `gpu_request_adapter(cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.gpu.requestAdapter()` and delivers the `GPUAdapter` handle (or `0`) to `cb`.
- Unchecked: `browser WebGPU host FFI`

### `gpu_request_device(adapter: int, cb: ext/browser/js::HandleCallback) -> bool`
Calls `adapter.requestDevice()` and delivers the `GPUDevice` handle (or `0`) to `cb`.
- Unchecked: `browser WebGPU host FFI`

### `gpu_canvas_context(sel: bytes) -> int`
Acquires a `webgpu` rendering context handle from `<canvas>` matching `sel` (`0` if unsupported).
- Unchecked: `browser WebGPU host FFI`

### `fullscreen_enter(sel: bytes, cb: ext/browser/js::TextCallback) -> bool`
Requests fullscreen on `sel` (or `document.documentElement` when `sel` is empty), delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser Fullscreen API host FFI`

### `fullscreen_exit() -> unit`
Exits fullscreen via `document.exitFullscreen()`.
- Unchecked: `browser Fullscreen API host FFI`

### `fullscreen_active() -> bool`
Returns `true` iff `document.fullscreenElement` is non-null.
- Unchecked: `browser Fullscreen API host FFI`

### `pip_enter(video_sel: bytes, cb: ext/browser/js::TextCallback) -> bool`
Calls `video.requestPictureInPicture()` on `<video>` matching `video_sel`, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser Picture-in-Picture host FFI`

### `pip_exit() -> unit`
Exits Picture-in-Picture via `document.exitPictureInPicture()`.
- Unchecked: `browser Picture-in-Picture host FFI`

### `wake_lock_request(cb: ext/browser/js::HandleCallback) -> bool`
Requests a screen Wake Lock via `navigator.wakeLock.request("screen")` and delivers the sentinel handle (or `0`) to `cb`.
- Unchecked: `browser Screen Wake Lock host FFI`

### `wake_lock_release(sentinel: int) -> unit`
Releases a screen Wake Lock sentinel handle and drops it.
- Unchecked: `browser Screen Wake Lock host FFI`
