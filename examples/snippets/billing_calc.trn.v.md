# examples/billing_calc

Pure invoice discount calculator confined to `Only: pure` — demonstrates compile-time blocking of unauthorized `fs` access.

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 2 KB
- Overflow: checked

## Behavior

### `net_cents(subtotal: int, discount_bps: int) -> int`

Applies a basis-point discount (`0..=10000`, where `10000` = 100%) to `subtotal` cents using
truncating integer arithmetic, guaranteeing the net total never goes negative or exceeds `subtotal`.

- Given `0 <= subtotal <= 100000000 and 0 <= discount_bps <= 10000`
- Returns `0 <= result <= subtotal`

| subtotal | discount_bps | returns |
| --- | --- | --- |
| 10000 | 0 | 10000 |
| 10000 | 1500 | 8500 |
| 10000 | 10000 | 0 |
| 250 | 500 | 238 |
