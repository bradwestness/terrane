# std/compress/zstd_fse

Shared pure-Terrane, Z3-verified RFC 8878 Zstandard primitives: overflow-safe XXH64 checksum
(`xxh64_low32`), FSE table construction (`fse_build`, `fse_build_predef`, `fse_build_rle`),
bounded `OutBuf`, and predefined RFC 8878 distribution/baseline tables.

## Constants
- `ERR_OK = 0`
- `ERR_INVALID = 1`
- `ERR_TRUNCATED = 2`
- `ERR_LIMIT = 3`
- `ERR_CHECKSUM = 4`
- `ERR_UNSUPPORTED = 5`
- `MAX_DECOMPRESS_BYTES = 67108864`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Behavior

### `xxh64_low32(src: bytes) -> int`

Computes the low 32 bits of XXH64(`src`, seed=`0`), matching the RFC 8878 Zstandard 4-byte
`Content_Checksum` trailer.

- Returns `0 <= result <= 4294967295`

| src | returns |
| --- | --- |
| "" | 1373170073 |
| "hello" | 2292149667 |
| "terrane" | 3456647720 |

### `pow2_24(k: int) -> int`

Computes `1 << k` for `0 <= k <= 24`.

- Given `0 <= k <= 24`
- Returns `1 <= result <= 16777216`

### `floor_log2(x: int) -> int`

Computes `floor(log2(x))` for `1 <= x <= 65536`.

- Given `1 <= x <= 65536`
- Returns `0 <= result <= 16`

### `out_new(init_cap: int, max_out: int) -> OutBuf`

Allocates a bounded output buffer capped at `max_out`.

- Given `0 <= max_out <= 67108864`

### `out_append_slice(o: OutBuf, src: bytes, off: int, slen: int) -> int`

Appends `src[off..off+slen]` into `o`, failing closed with `ERR_LIMIT` if `max_out` would be exceeded.

- Given `0 <= off <= len(src) and 0 <= slen <= len(src) - off and slen <= 67108864`

### `out_append_rle(o: OutBuf, byte_val: int, cnt: int) -> int`

Appends `cnt` copies of `byte_val & 0xFF` into `o`, failing closed with `ERR_LIMIT` on overflow.

- Given `0 <= cnt <= 67108864`

### `out_copy_match(o: OutBuf, dist: int, mlen: int) -> int`

Copies an LZ77 back-reference of length `mlen` at distance `dist` (supporting overlapping RLE matches).

- Given `0 <= mlen <= 131072`

### `out_finish(o: OutBuf, max_out: int) -> bytes`

Returns a tightly sized copy of the accumulated bytes in `o`, proved `<= max_out`.

- Given `0 <= max_out <= 67108864`
- Returns `len(result) <= max_out`

### `fse_empty() -> FseTable`

Returns an invalid empty FSE table sentinel.

### `fse_build_rle(sym_val: int) -> FseTable`

Builds a 0-bit RLE FSE table always emitting `sym_val`.

### `fse_build(norm: buf, n_syms: int, alog: int) -> FseTable`

Builds an RFC 8878 §4.1.1 FSE decoding table from normalized symbol probabilities `norm[0..n_syms]`.

- Given `1 <= n_syms <= 256 and n_syms <= len(norm) and 0 <= alog <= 9`

### `fse_build_predef(tbl: bytes, alog: int) -> FseTable`

Builds one of the RFC 8878 predefined FSE tables (`PREDEF_LL`, `PREDEF_OF`, `PREDEF_ML`).

- Given `1 <= len(tbl) <= 256 and 0 <= alog <= 9`

### `fse_predef_ll() -> FseTable`

Builds the RFC 8878 predefined Literals Length FSE table (`accuracy_log = 6`).

### `fse_predef_of() -> FseTable`

Builds the RFC 8878 predefined Offset FSE table (`accuracy_log = 5`).

### `fse_predef_ml() -> FseTable`

Builds the RFC 8878 predefined Match Length FSE table (`accuracy_log = 6`).

### `ll_base_at(code: int) -> int`

Returns the RFC 8878 baseline for Literals Length symbol `code` (`0..=35`).

- Given `0 <= code <= 35`
- Returns `0 <= result <= 65536`

### `ll_bits_at(code: int) -> int`

Returns the extra-bit width for Literals Length symbol `code` (`0..=35`).

- Given `0 <= code <= 35`
- Returns `0 <= result <= 16`

### `ml_base_at(code: int) -> int`

Returns the RFC 8878 baseline for Match Length symbol `code` (`0..=52`).

- Given `0 <= code <= 52`
- Returns `3 <= result <= 65539`

### `ml_bits_at(code: int) -> int`

Returns the extra-bit width for Match Length symbol `code` (`0..=52`).

- Given `0 <= code <= 52`
- Returns `0 <= result <= 16`
