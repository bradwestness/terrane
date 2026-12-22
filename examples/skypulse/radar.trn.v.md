# skypulse/radar

Shared **Isomorphic Terrane** (`Only: alloc`, zero imports) telemetry chart & burst-detector
module that runs **both** natively on the SkyPulse server (for initial SSR) **and** compiled to
standalone Core WebAssembly 1.0 (`assets/radar.wasm`, ~6 KB, zero host imports) inside the
browser!

Computes rolling peak/average velocity and burst state (`0 = CALM`, `1 = STEADY`, `2 = SURGE`)
from the 30-second firehose ring buffer and renders a crisp, Z3-verified multi-series inline SVG
area+line radar chart (total events/sec + posts/sec + interactive hover markers) directly inside
WebAssembly linear memory.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `burst_level(series_csv: bytes) -> int`

Analyzes a comma-separated list of up to 30 non-negative integer samples (`total/s`) and returns
`0` (CALM), `1` (STEADY), or `2` (SURGE — latest sample >= 1.5x rolling average and >= 10/s).

- Returns `0 <= result <= 2`

| series_csv | returns |
| --- | --- |
| "" | 0 |
| "5,5,5" | 1 |
| "2,2,2,20" | 2 |

### `render_radar_svg(totals_csv: bytes, posts_csv: bytes, hover_idx: int) -> bytes`

Renders a complete `<svg viewBox="0 0 600 132">...</svg>` live firehose radar chart with shaded
total-events area, bright cyan posts/sec polyline, dashed reference gridlines, peak label, and an
optional highlighted hover crosshair at bucket `hover_idx` (`0..=29`, or `-1` for none).

- Returns `len(result) >= 32`
