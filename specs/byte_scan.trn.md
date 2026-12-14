# byte_scan

Low-level compiler primitives: UTF-8 byte scanning with comment skipping (`break`/`continue`),
unsigned LEB128 bit-packing (`band`/`bor`/`shr_u`), and linear-memory byte transformation.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 1 KB
- Fuel: <= 20,000

## Functions

### `leb128_len(value: int) -> int`

Computes the exact encoded byte length of a non-negative integer in unsigned LEB128 representation.

- Param `value`: Non-negative 64-bit integer to measure.

#### Contracts
- Given `value >= 0`
- Returns `1 <= result <= 10`

#### Examples
| value | returns |
| --- | --- |
| 0 | 1 |
| 127 | 1 |
| 128 | 2 |
| 16383 | 2 |
| 16384 | 3 |
| 2097151 | 3 |
| 2097152 | 4 |
