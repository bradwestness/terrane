# caesar_cipher

Practical UTF-8 byte-buffer text processor: Caesar letter cipher and word counter,
proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## Functions

### `shift_ascii(src: bytes, shift: int) -> bytes`

Shifts ASCII letters in `src` forward by `shift` positions modulo 26 while preserving case, digits, and punctuation.

- Param `src`: Input UTF-8 byte slice to transform.
- Param `shift`: Alphabet rotation offset (`0..=25`).

#### Contracts
- Given `0 <= shift <= 25`

#### Examples
| src | shift | returns |
| --- | --- | --- |
| "Hello, Terrane!" | 13 | "Uryyb, Greenar!" |
| "Uryyb, Greenar!" | 13 | "Hello, Terrane!" |
| "abc XYZ 123" | 1 | "bcd YZA 123" |
| "" | 5 | "" |

#### Case: multiline ROT13
- `shift`: `13`
- `src`:
```text
Hello, Terrane!
Line two: 123.
```
- `returns`:
```text
Uryyb, Greenar!
Yvar gjb: 123.
```

### `count_words(src: bytes) -> int`

Counts whitespace-delimited words in `src` in a single allocation-free linear pass.

- Param `src`: Input byte slice to scan.

#### Contracts
- Returns `>= 0`

#### Examples
| src | returns |
| --- | --- |
| "" | 0 |
| "   \t\n  " | 0 |
| "Hello, Terrane!" | 2 |
| "one two  three\nfour" | 4 |
