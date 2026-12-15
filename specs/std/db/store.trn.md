# std/db/store

Capability-confined virtual database primitives (`has`, `get`, `put`, `delete`, `get_or_default`, `put_if_absent`, `put_and_verify`, `compare_and_swap`) backed by deterministic `SimDb` (`env.db.*`) with key sanitization, prefix confinement, and DST fault injection.

## Permissions
- Only: `alloc, db`

## Dependencies
- `std/core` (allow: none)

## Topology
```mermaid
flowchart LR
    store["std/db/store"] -->|none| std_core["std/core"]
```

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked

## Functions

### `has(key: bytes) -> bool`

Returns `true` iff `key` exists in the scoped virtual database and is permitted by prefix confinement.

- Param `key`: Namespaced key (e.g. `"orders:1001"`).

#### Examples
| key | returns |
| --- | --- |
| "users:missing" | false |
| "../escape" | false |
| "" | false |

### `get(key: bytes) -> bytes`

Reads the byte value stored at `key`, returning an empty slice if missing, invalid, or blocked.

- Param `key`: Namespaced database key.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| key | returns |
| --- | --- |
| "users:missing" | "" |
| "../escape" | "" |

### `put(key: bytes, val: bytes) -> bool`

Stores `val` at `key`, returning `true` on success or `false` if invalid, out-of-scope, read-only, oversized, or offline.

- Param `key`: Namespaced database key.
- Param `val`: Value payload bytes.

#### Examples
| key | val | returns |
| --- | --- | --- |
| "orders:1001" | "pending" | true |
| "../bad" | "nope" | false |
| ":leading" | "nope" | false |
| "" | "nope" | false |

### `delete(key: bytes) -> bool`

Deletes `key` from the virtual database, returning `true` iff a record existed and was removed.

- Param `key`: Namespaced database key.

#### Examples
| key | returns |
| --- | --- |
| "orders:missing" | false |
| "../bad" | false |

### `get_or_default(key: bytes, fallback: bytes) -> bytes`

Returns the value stored at `key` when present, otherwise copies and returns `fallback`.

- Param `key`: Namespaced database key.
- Param `fallback`: Fallback bytes returned when `key` is absent.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| key | fallback | returns |
| --- | --- | --- |
| "config:missing" | "v1" | "v1" |
| "../bad" | "safe" | "safe" |

### `put_if_absent(key: bytes, val: bytes) -> bool`

Inserts `key -> val` only if `key` does not already exist in the virtual database, returning `true` iff inserted.

- Param `key`: Namespaced database key.
- Param `val`: Initial value payload bytes.

#### Examples
| key | val | returns |
| --- | --- | --- |
| "locks:job-1" | "owner-a" | true |
| "../bad" | "nope" | false |

### `put_and_verify(key: bytes, val: bytes) -> bool`

Writes `key -> val`, reads it back from the virtual database, and returns `true` iff the write succeeded and the read-back bytes match `val` exactly.

- Param `key`: Namespaced database key.
- Param `val`: Payload bytes to store and verify.

#### Examples
| key | val | returns |
| --- | --- | --- |
| "state:cursor" | "42" | true |
| "state:empty" | "" | true |
| "../bad" | "nope" | false |

### `compare_and_swap(key: bytes, expected: bytes, next_val: bytes) -> bool`

Atomically updates `key` to `next_val` iff `key` currently exists and equals `expected` byte-for-byte.

- Param `key`: Namespaced database key.
- Param `expected`: Expected current value bytes.
- Param `next_val`: Replacement value bytes.

#### Examples
| key | expected | next_val | returns |
| --- | --- | --- | --- |
| "missing:1" | "old" | "new" | false |
| "../bad" | "old" | "new" | false |
