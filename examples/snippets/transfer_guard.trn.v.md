# examples/transfer_guard

Pure financial transfer guard demonstrating live Z3 counterexamples and one-click fixes in the browser playground.

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 2 KB
- Overflow: checked

## Behavior

### `clamp_transfer(amount: int, balance: int, daily_limit: int) -> int`

Clamps a requested transfer `amount` (in cents) so it never exceeds either the account `balance`
or the remaining `daily_limit`.

- Given `0 <= amount <= 1000000 and 0 <= balance <= 1000000 and 0 <= daily_limit <= 1000000`
- Returns `0 <= result <= amount and result <= balance and result <= daily_limit`

| amount | balance | daily_limit | returns |
| --- | --- | --- | --- |
| 5000 | 12000 | 10000 | 5000 |
| 15000 | 12000 | 10000 | 10000 |
| 15000 | 3000 | 10000 | 3000 |
| 0 | 500 | 500 | 0 |
