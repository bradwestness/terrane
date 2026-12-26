# ext/weir/stock

Z3-verified bounded **Stocks**, **Atomic Conservation Transfers**, and flap-free **Damping Valves**
(`Only: alloc`). Every `Stock` enforces `min_level <= level <= max_level` and exact stock-flow
accounting `level == initial + total_in - total_out` at compile time via Z3.

## Constants
- `STOCK_MAX_ABS = 1000000000000`
- `FLOW_OK = 0`
- `FLOW_ERR_NEGATIVE = 1`
- `FLOW_ERR_UNDERFLOW = 2`
- `FLOW_ERR_OVERFLOW = 3`
- `GATE_OPEN = 0`
- `GATE_THROTTLED = 1`
- `GATE_CLOSED = 2`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 500,000
- Max fn params: <= 8
- Max fn branches: <= 30
- Max file lines: <= 400
- Overflow: checked

## Guidance
- Model every bounded accumulator, ledger, queue, or buffer as a `Stock` (`stock_new`, `stock_inflow`, `stock_outflow`, `stock_transfer`) so Z3 proves `min_level <= level <= max_level` and exact conservation (`level == initial + total_in - total_out`).
- Protect every feedback control loop with a `DampingGate` (`damping_gate_new`, `damping_gate_step`, `damping_gate_allow_amount`) so hysteresis deadbands and cooldown windows prevent oscillation/flapping.

## Invariants
- `Stock`: `-1000000000000 <= min_level and min_level <= level and level <= max_level and max_level <= 1000000000000 and total_in >= 0 and total_out >= 0 and rejected >= 0 and level == initial + total_in - total_out`
- `DampingGate`: `0 <= state and state <= 2 and low_watermark < high_watermark and cooldown_ticks >= 1 and ticks_since_flip >= 0 and flip_count >= 0`

## Behavior

### `stock_new(initial: int, min_level: int, max_level: int) -> Stock`

Constructs a bounded `Stock` with exact accounting invariant `level == initial + total_in - total_out`.

- Given `-1000000000000 <= min_level <= initial and initial <= max_level <= 1000000000000`
- Returns `result.initial == initial and result.level == initial and result.min_level == min_level and result.max_level == max_level and result.total_in == 0 and result.total_out == 0 and result.rejected == 0`

### `stock_inflow(s: Stock, amount: int) -> int`

Applies an inflow of `amount` units to `s`. Rejects negative amounts (`FLOW_ERR_NEGATIVE`) or
inflows that would exceed `max_level` (`FLOW_ERR_OVERFLOW`, incrementing `s.rejected`), leaving
`s.level` unchanged on error.

- Given `s.total_in <= 1000000000000 and s.rejected <= 1000000000000 and amount <= 1000000000000`
- Returns `0 <= result <= 3 and s.min_level == old(s.min_level) and s.max_level == old(s.max_level) and s.total_out == old(s.total_out) and s.rejected <= old(s.rejected) + 1 and (result == 0 implies (amount >= 0 and s.level == old(s.level) + amount and s.total_in == old(s.total_in) + amount)) and (result != 0 implies (s.level == old(s.level) and s.total_in == old(s.total_in)))`

### `stock_outflow(s: Stock, amount: int) -> int`

Applies an outflow of `amount` units from `s`. Rejects negative amounts (`FLOW_ERR_NEGATIVE`) or
outflows that would drop below `min_level` (`FLOW_ERR_UNDERFLOW`, incrementing `s.rejected`),
leaving `s.level` unchanged on error.

- Given `s.total_out <= 1000000000000 and s.rejected <= 1000000000000 and amount <= 1000000000000`
- Returns `0 <= result <= 2 and s.min_level == old(s.min_level) and s.max_level == old(s.max_level) and s.total_in == old(s.total_in) and s.rejected <= old(s.rejected) + 1 and (result == 0 implies (amount >= 0 and s.level == old(s.level) - amount and s.total_out == old(s.total_out) + amount)) and (result != 0 implies (s.level == old(s.level) and s.total_out == old(s.total_out)))`

### `stock_inflow_clamped(s: Stock, amount: int) -> int`

Admits as much of `amount` (`>= 0`) as fits within `s.max_level - s.level`, returning the admitted
quantity (`0 <= result <= amount`) while recording any rejected excess in `s.rejected`.

- Given `0 <= amount <= 1000000000000 and s.total_in <= 1000000000000 and s.rejected <= 1000000000000 and s.max_level - s.level <= 2000000000000`
- Returns `0 <= result <= amount and s.min_level == old(s.min_level) and s.max_level == old(s.max_level) and s.total_out == old(s.total_out) and s.rejected <= old(s.rejected) + 1 and s.level == old(s.level) + result and s.total_in == old(s.total_in) + result and (amount <= s.max_level - old(s.level) implies result == amount) and (amount > s.max_level - old(s.level) implies result == s.max_level - old(s.level))`

### `stock_outflow_clamped(s: Stock, amount: int) -> int`

Drains as much of `amount` (`>= 0`) as is available above `s.min_level`, returning the drained
quantity (`0 <= result <= amount`) while recording any unfulfilled shortfall in `s.rejected`.

- Given `0 <= amount <= 1000000000000 and s.total_out <= 1000000000000 and s.rejected <= 1000000000000 and s.level - s.min_level <= 2000000000000`
- Returns `0 <= result <= amount and s.min_level == old(s.min_level) and s.max_level == old(s.max_level) and s.total_in == old(s.total_in) and s.rejected <= old(s.rejected) + 1 and s.level == old(s.level) - result and s.total_out == old(s.total_out) + result and (amount <= old(s.level) - s.min_level implies result == amount) and (amount > old(s.level) - s.min_level implies result == old(s.level) - s.min_level)`

### `stock_transfer(src: Stock, dst: Stock, amount: int) -> TransferOutcome`

Atomically transfers `amount` units from `src` to `dst`, proving strict conservation of total level
(`src.level + dst.level == old(src.level) + old(dst.level)`) on both success and atomic rejection.

- Given `src.total_out <= 1000000000000 and dst.total_in <= 1000000000000 and src.rejected <= 1000000000000 and dst.rejected <= 1000000000000 and amount <= 1000000000000 and -1000000000000 <= src.level <= 1000000000000 and -1000000000000 <= dst.level <= 1000000000000 and -1000000000000 <= src.min_level <= 1000000000000 and -1000000000000 <= dst.max_level <= 1000000000000`
- Returns `0 <= result.code <= 3 and result.src_level == src.level and result.dst_level == dst.level and src.min_level == old(src.min_level) and src.max_level == old(src.max_level) and dst.min_level == old(dst.min_level) and dst.max_level == old(dst.max_level) and src.total_in == old(src.total_in) and dst.total_out == old(dst.total_out) and src.rejected <= old(src.rejected) + 1 and dst.rejected <= old(dst.rejected) + 1 and src.level + dst.level == old(src.level) + old(dst.level) and (result.code == 0 implies (amount >= 0 and result.moved == amount and src.level == old(src.level) - amount and dst.level == old(dst.level) + amount and src.total_out == old(src.total_out) + amount and dst.total_in == old(dst.total_in) + amount)) and (result.code != 0 implies (result.moved == 0 and src.level == old(src.level) and dst.level == old(dst.level) and src.total_out == old(src.total_out) and dst.total_in == old(dst.total_in)))`

### `stock_headroom(s: Stock) -> int`

Returns remaining inflow capacity `s.max_level - s.level >= 0`.

- Given `-1000000000000 <= s.min_level and s.max_level <= 1000000000000`
- Returns `result >= 0 and result == s.max_level - s.level`

### `stock_available(s: Stock) -> int`

Returns drainable balance `s.level - s.min_level >= 0`.

- Given `-1000000000000 <= s.min_level and s.max_level <= 1000000000000`
- Returns `result >= 0 and result == s.level - s.min_level`

### `stock_utilization_bps(s: Stock) -> int`

Returns fill percentage in basis points (`0..=10000`) relative to `[min_level, max_level]`.

- Given `0 <= s.min_level and s.max_level <= 1000000000000`
- Returns `0 <= result <= 10000 and (s.level == s.max_level implies result == 10000)`

### `damping_gate_new(low_wm: int, high_wm: int, cooldown_ticks: int) -> DampingGate`

Creates a hysteresis + cooldown feedback damping gate starting in `GATE_OPEN`.

- Given `-1000000000000 <= low_wm and low_wm < high_wm and high_wm <= 1000000000000 and 1 <= cooldown_ticks <= 1000000`
- Returns `result.state == 0 and result.low_watermark == low_wm and result.high_watermark == high_wm and result.cooldown_ticks == cooldown_ticks and result.ticks_since_flip == cooldown_ticks and result.flip_count == 0`

### `damping_gate_step(g: DampingGate, observed_level: int) -> int`

Advances the damping gate by one tick given `observed_level`. Proves flap-freedom: state never
changes while `ticks_since_flip < cooldown_ticks` or while `low_watermark < observed_level < high_watermark`,
and transitions cleanly to `GATE_CLOSED` (`2`) on high-watermark breach when cooled down.

- Given `g.ticks_since_flip <= 1000000000 and g.flip_count <= 1000000000`
- Returns `0 <= result <= 2 and result == g.state and g.low_watermark == old(g.low_watermark) and g.high_watermark == old(g.high_watermark) and g.cooldown_ticks == old(g.cooldown_ticks) and g.ticks_since_flip <= old(g.ticks_since_flip) + 1 and g.flip_count <= old(g.flip_count) + 1 and (old(g.ticks_since_flip) < g.cooldown_ticks implies (g.state == old(g.state) and g.flip_count == old(g.flip_count))) and ((observed_level > g.low_watermark and observed_level < g.high_watermark) implies (g.state == old(g.state) and g.flip_count == old(g.flip_count))) and ((old(g.ticks_since_flip) >= g.cooldown_ticks and old(g.state) != 2 and observed_level >= g.high_watermark) implies result == 2)`

### `damping_gate_allow_amount(g: DampingGate, requested: int) -> int`

Scales `requested` flow (`>= 0`) according to `g.state`: full flow when `GATE_OPEN`, half when
`GATE_THROTTLED`, and `0` when `GATE_CLOSED`.

- Given `0 <= requested <= 1000000000000`
- Returns `0 <= result <= requested and (g.state == 2 implies result == 0) and (g.state == 0 implies result == requested)`

### `stock_to_json(name: bytes, s: Stock) -> bytes`

Serializes a named `Stock` snapshot as a compact RFC 8259 JSON object.

- Returns `len(result) >= 2`
- Unchecked: `JSON serialization helper; covered by ext/weir unit tests`
