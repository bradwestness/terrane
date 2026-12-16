# std/alloc/btree_map

Arena-backed ordered B-Tree map (`BTreeMapI64`, minimum degree `T = 4`, up to `7` keys and `8`
children per node) with iterative proactive split-on-the-way-down insertion, balanced
borrow/merge deletion, $O(\log N)$ lookup, `min`/`max`, sorted range scanning, and Z3-proved
memory safety.

## Limits
- Wasm size: <= 20 KB
- Fuel: <= 750,000
- Overflow: checked

## Invariants
- `BTreeMapI64`: `1 <= node_cap <= 65536 and 1 <= node_count <= node_cap and 0 <= root < node_count and len_keys >= 0 and len(n_keys) >= node_cap and len(is_leaf) >= node_cap and len(keys) >= node_cap * 7 and len(vals) >= node_cap * 7 and len(children) >= node_cap * 8`

## Behavior

### `btree_new(initial_node_cap: int) -> BTreeMapI64`

Allocates an empty `BTreeMapI64` with initial arena capacity at least `initial_node_cap` (clamped to `4..=1024`).

- Given `0 <= initial_node_cap <= 1024`
- Returns `result.len_keys == 0`

### `btree_len(t: BTreeMapI64) -> int`

Returns the total number of live key-value pairs stored in `t`.

- Returns `result >= 0`

### `btree_get_or(t: BTreeMapI64, key: int, default_val: int) -> int`

Looks up `key` in `t`, returning its associated value or `default_val` if absent.

### `btree_contains(t: BTreeMapI64, key: int) -> bool`

Returns `true` iff `key` is stored in `t`.

### `btree_min_key_or(t: BTreeMapI64, default_key: int) -> int`

Returns the smallest key stored in `t`, or `default_key` if `t` is empty.

### `btree_max_key_or(t: BTreeMapI64, default_key: int) -> int`

Returns the largest key stored in `t`, or `default_key` if `t` is empty.

### `btree_insert(t: BTreeMapI64, key: int, val_in: int) -> bool`

Inserts `(key, val_in)` in sorted order (overwriting in place if `key` already exists, growing the node arena automatically, and splitting full nodes proactively on descent). Returns `true` iff a new key was inserted.

### `btree_remove(t: BTreeMapI64, key: int) -> bool`

Removes `key` from `t` using balanced B-Tree borrow/merge/root-collapse rebalancing, returning `true` iff `key` was present.

### `btree_range_keys(t: BTreeMapI64, lo: int, hi: int, out_keys: buf) -> int`

Collects keys in `[lo, hi]` in strict ascending order into `out_keys` using iterative in-order traversal, returning the number of keys written (`0..=len(out_keys)`).

- Returns `0 <= result <= len(out_keys)`

### `btree_roundtrip_demo(n: int) -> int`

Exercises multi-level split insertion, overwrite, `min`/`max`, sorted `btree_range_keys`, and balanced borrow/merge deletion across `n` pseudo-shuffled keys, returning the number of surviving keys (`n / 2`) or `-1` on any invariant mismatch.

- Given `0 <= n <= 128`
- Returns `result >= -1`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 0 |
| 8 | 4 |
| 32 | 16 |
| 80 | 40 |

#### Fuzz (20 runs, `n`: int(0..=80))
- `btree_roundtrip_demo(n) == n / 2`
