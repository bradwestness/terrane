# payments/gateway

Spec-only payment processor interface. Any concrete implementation bound via `## Bindings`
must stay within `Only: alloc` and prove with Z3 that empty order IDs and non-positive
amounts are always declined.

## Permissions
- Only: `alloc`

## Limits
- Overflow: checked

## Interface

### `charge_order(order_id: bytes, cents: int) -> bool`

Attempts to charge `cents` for `order_id`. Must decline empty order IDs or non-positive amounts.

- Given `len(order_id) <= 64`
- Returns `(len(order_id) == 0 or cents <= 0) implies (result == false)`
