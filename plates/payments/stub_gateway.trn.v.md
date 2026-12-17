# payments/stub_gateway

Deterministic in-memory implementation of `payments/gateway` approving valid orders up to
`$10,000.00` (`1_000_000` cents) and declining empty IDs, non-positive amounts, or oversized
charges.

## Permissions
- Only: `alloc`

## Limits
- Overflow: checked

## Behavior

### `charge_order(order_id: bytes, cents: int) -> bool`

Approves charges when `1 <= len(order_id) <= 64` and `1 <= cents <= 1_000_000`; declines otherwise.

- Given `len(order_id) <= 64`
- Returns `(len(order_id) == 0 or cents <= 0) implies (result == false)`
- Returns `(cents > 1000000) implies (result == false)`

| order_id | cents | returns |
| --- | --- | --- |
| "ord-1" | 2500 | true |
| "ord-max" | 1000000 | true |
| "ord-big" | 1000001 | false |
| "" | 2500 | false |
| "ord-1" | 0 | false |
| "ord-1" | -50 | false |
