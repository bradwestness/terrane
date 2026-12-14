# compiler/ir_checker

Iterative, zero-recursion structural IR checker validating capabilities and effects (including payload-enum `alloc`), module-level `const` declarations, structured loops, and typed holes over `(src: bytes, ast: buf)` from `compiler/sexpr_lexer` and `compiler/sexpr_parser`.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 128 KB
- Fuel: <= 10,000

## Functions

### `check_module(src: bytes, ast: buf) -> buf`

Validates a parsed Terrane module's structure, effects/capabilities, constants, loops, and typed holes, returning a structured diagnostic summary buffer.

### `effect_bit(h: int, length: int) -> int`

Maps a hashed effect identifier (`io`, `clock`, `rng`, `alloc`, `async`) and byte length to its capability bitmask.

#### Contracts
- Returns `0 <= result <= 16`

#### Examples
| h | length | returns |
| --- | --- | --- |
| 92357207 | 2 | 1 |
| 207625634015985 | 5 | 2 |
| 12098948538 | 3 | 4 |
| 207625044966224 | 5 | 8 |
| 207625060925823 | 5 | 16 |
| 0 | 0 | 0 |

### `host_op_effect_bit(h: int, length: int) -> int`

Maps a hashed host intrinsic or structured-async form name (e.g. `io.write_bytes`, `clock.now_ms`, `rng.next_i64`, `async.sleep_ms`, `scope`, `join`, `race`) to its required effect bit.

#### Contracts
- Returns `0 <= result <= 16`

#### Examples
| h | length | returns |
| --- | --- | --- |
| 5215548067070484 | 12 | 1 |
| 386503186720061 | 9 | 2 |
| 6379559233253083 | 12 | 4 |
| 207625044966224 | 5 | 8 |
| 2609150679696376 | 11 | 8 |
| 1839627564808509 | 14 | 16 |
| 1565104370295650 | 11 | 16 |
| 207630325783599 | 5 | 16 |
| 1584944291283 | 4 | 16 |
| 1584962034962 | 4 | 16 |
| 12345 | 3 | 0 |

### `is_ident_start(ch: int) -> bool`

Returns `true` if byte `ch` is a valid starting character for a Terrane identifier.

### `is_ident_cont(ch: int) -> bool`

Returns `true` if byte `ch` is a valid continuation character for a Terrane identifier.
