# std/core/ascii

Pure, zero-allocation ASCII byte classification and conversion helpers (`is_ws`, `is_digit`, `is_upper`, `is_lower`, `is_alpha`, `is_alnum`, `is_hex`, `hex_val`, `to_lower`, `is_ident_start`, `is_ident_cont`).

## Limits
- Wasm size: <= 2 KB
- Fuel: <= 5,000
- Overflow: checked

## Guidance
- Pure `Only: pure` ASCII character classification and case folding (`is_digit`, `is_alpha`, `is_alnum`, `is_ws`, `is_hex`, `to_lower`, `to_upper`). Never duplicate ASCII range checks inline.

## Behavior

### `is_ws(b: int) -> bool`

Returns `true` if `b` is an ASCII whitespace byte (`' '`, `'\t'`, `'\n'`, or `'\r'`).

- Returns `result == (b == 32 or b == 9 or b == 10 or b == 13)`

| b | returns |
| --- | --- |
| 32 | true |
| 9 | true |
| 10 | true |
| 13 | true |
| 65 | false |

### `is_digit(b: int) -> bool`

Returns `true` if `b` is an ASCII decimal digit (`'0'..='9'`).

- Returns `result == (48 <= b and b <= 57)`

| b | returns |
| --- | --- |
| 48 | true |
| 57 | true |
| 47 | false |
| 58 | false |

### `is_upper(b: int) -> bool`

Returns `true` if `b` is an ASCII uppercase letter (`'A'..='Z'`).

- Returns `result == (65 <= b and b <= 90)`

| b | returns |
| --- | --- |
| 65 | true |
| 90 | true |
| 97 | false |

### `is_lower(b: int) -> bool`

Returns `true` if `b` is an ASCII lowercase letter (`'a'..='z'`).

- Returns `result == (97 <= b and b <= 122)`

| b | returns |
| --- | --- |
| 97 | true |
| 122 | true |
| 65 | false |

### `is_alpha(b: int) -> bool`

Returns `true` if `b` is an ASCII letter (`'A'..='Z'` or `'a'..='z'`).

- Returns `result == ((65 <= b and b <= 90) or (97 <= b and b <= 122))`

| b | returns |
| --- | --- |
| 65 | true |
| 122 | true |
| 48 | false |
| 95 | false |

### `is_alnum(b: int) -> bool`

Returns `true` if `b` is an ASCII letter or decimal digit.

- Returns `result == ((48 <= b and b <= 57) or (65 <= b and b <= 90) or (97 <= b and b <= 122))`

| b | returns |
| --- | --- |
| 48 | true |
| 65 | true |
| 122 | true |
| 95 | false |

### `is_hex(b: int) -> bool`

Returns `true` if `b` is an ASCII hexadecimal digit (`'0'..='9'`, `'A'..='F'`, or `'a'..='f'`).

- Returns `result == ((48 <= b and b <= 57) or (65 <= b and b <= 70) or (97 <= b and b <= 102))`

| b | returns |
| --- | --- |
| 48 | true |
| 70 | true |
| 102 | true |
| 71 | false |
| 103 | false |

### `hex_val(b: int) -> int`

Decodes an ASCII hexadecimal digit into `0..=15`, or returns `-1` for any non-hex byte.

- Returns `-1 <= result <= 15`
- When `48 <= b and b <= 57`, returns `result == b - 48`
- When `65 <= b and b <= 70`, returns `result == b - 55`
- When `97 <= b and b <= 102`, returns `result == b - 87`

| b | returns |
| --- | --- |
| 48 | 0 |
| 57 | 9 |
| 65 | 10 |
| 70 | 15 |
| 97 | 10 |
| 102 | 15 |
| 71 | -1 |

### `to_lower(b: int) -> int`

Converts an ASCII uppercase letter (`'A'..='Z'`) to lowercase (`'a'..='z'`), leaving all other values unchanged.

- Given `0 <= b <= 255`
- Returns `0 <= result <= 255`
- When `65 <= b and b <= 90`, returns `result == b + 32`
- When `b < 65 or b > 90`, returns `result == b`

| b | returns |
| --- | --- |
| 65 | 97 |
| 90 | 122 |
| 97 | 97 |
| 48 | 48 |

### `is_ident_start(b: int) -> bool`

Returns `true` if `b` is a valid identifier starting byte (`'A'..='Z'`, `'a'..='z'`, or `'_'`).

- Returns `result == ((65 <= b and b <= 90) or (97 <= b and b <= 122) or b == 95)`

| b | returns |
| --- | --- |
| 65 | true |
| 95 | true |
| 48 | false |

### `is_ident_cont(b: int) -> bool`

Returns `true` if `b` is a valid identifier continuation byte (`'A'..='Z'`, `'a'..='z'`, `'0'..='9'`, or `'_'`).

- Returns `result == ((48 <= b and b <= 57) or (65 <= b and b <= 90) or (97 <= b and b <= 122) or b == 95)`

| b | returns |
| --- | --- |
| 65 | true |
| 48 | true |
| 95 | true |
| 45 | false |
