# std/alloc/bitset

Compact 64-bit word-packed `BitSet` with SWAR popcount, next-set-bit scanning, in-place
union/intersection, and Z3-proved bit-indexing bounds safety.

## Limits
- Wasm size: <= 4 KB
- Fuel: <= 300,000
- Overflow: bv64

## Invariants
- `BitSet`: `0 <= nbits <= 1048576 and len(words) >= (nbits + 63) / 64 and len(words) <= 65536`

## Behavior

### `bitset_new(nbits: int) -> BitSet`

Allocates an all-zero `BitSet` capable of storing `nbits` bits (`0..=1048576`).

- Given `0 <= nbits <= 1048576`
- Returns `result.nbits == nbits`

### `bitset_contains(bs: BitSet, idx: int) -> bool`

Returns `true` iff `0 <= idx < bs.nbits` and bit `idx` is set.

### `bitset_set(bs: BitSet, idx: int) -> bool`

Sets bit `idx` in `bs` (if `0 <= idx < bs.nbits`) and returns `true` iff the bit was newly set.

### `bitset_clear(bs: BitSet, idx: int) -> bool`

Clears bit `idx` in `bs` (if `0 <= idx < bs.nbits`) and returns `true` iff the bit was previously set.

### `bitset_count(bs: BitSet) -> int`

Counts the total number of set bits across all words of `bs` using branchless 64-bit SWAR popcount.

- Returns `result >= 0`

### `bitset_next_set(bs: BitSet, from: int) -> int`

Returns the smallest set bit index `>= from` in `bs`, or `-1` if none exists.

- Returns `-1 <= result < bs.nbits`

### `bitset_union_in_place(dst: BitSet, src: BitSet) -> unit`

Computes `dst |= src` in place across the shared bit range of `dst` and `src`.

### `bitset_intersect_in_place(dst: BitSet, src: BitSet) -> unit`

Computes `dst &= src` in place (clearing bits beyond `src.nbits`).

### `bitset_roundtrip_demo(n: int) -> int`

Exercises set, clear, popcount, next-set iteration, union, and intersection across `n` bits and returns the exact count of odd multiples of 3 in `0..n`.

- Given `0 <= n <= 256`
- Returns `result >= 0`

| n | returns |
| --- | --- |
| 0 | 0 |
| 4 | 1 |
| 10 | 2 |
| 100 | 17 |
| 256 | 43 |

#### Fuzz (25 runs, `n`: int(0..=200))
- `bitset_roundtrip_demo(n) == (n + 2) / 6`
