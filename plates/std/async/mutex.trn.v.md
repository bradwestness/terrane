# std/async/mutex

Cooperative async `AsyncMutexI64` and `AsyncRwLockI64` guards for protecting multi-step
transactions across `async.yield` / `http` / `db` / `fs` points, with Z3-proved owner-checked
payload access and strict readers-writer mutual exclusion (`writer_owner == 0 or readers == 0`).

## Invariants
- `AsyncMutexI64`: `owner_id >= 0 and (locked or owner_id == 0)`
- `AsyncRwLockI64`: `0 <= readers <= 65536 and writer_owner >= 0 and (writer_owner == 0 or readers == 0)`

## Behavior

### `mutex_new(initial: int) -> AsyncMutexI64`

Allocates an unlocked `AsyncMutexI64` guarding `initial`.

- Returns `result.locked == false and result.owner_id == 0 and result.value == initial`

### `mutex_is_locked(m: AsyncMutexI64) -> bool`

Returns `true` iff `m` is currently held by an owner.

### `mutex_try_lock(m: AsyncMutexI64, owner: int) -> bool`

Acquires `m` for `owner > 0` iff currently unlocked, returning `true` on acquisition.

- Given `owner > 0`
- Returns `m.value == old(m.value)`
- Returns `result == true implies (m.locked == true and m.owner_id == owner)`

### `mutex_lock_with_backoff(m: AsyncMutexI64, owner: int, max_retries: int, wait_ms: int) -> bool`

Attempts to acquire `m` for `owner > 0`, retrying up to `max_retries` times with `wait_ms` virtual backoff.

- Given `owner > 0 and 1 <= max_retries <= 16 and 0 <= wait_ms <= 10000`
- Returns `result == true implies (m.locked == true and m.owner_id == owner)`

### `mutex_get_locked(m: AsyncMutexI64, owner: int) -> int`

Reads the guarded payload of `m`. Z3 statically requires `m.locked and m.owner_id == owner` at every call site.

- Given `owner > 0 and m.locked == true and m.owner_id == owner`
- Returns `result == m.value`

### `mutex_set_locked(m: AsyncMutexI64, owner: int, next_val: int) -> unit`

Updates the guarded payload of `m`. Z3 statically requires `m.locked and m.owner_id == owner` at every call site.

- Given `owner > 0 and m.locked == true and m.owner_id == owner`
- Returns `m.locked == true and m.owner_id == owner and m.value == next_val`

### `mutex_unlock(m: AsyncMutexI64, owner: int) -> bool`

Releases `m` iff currently held by `owner`, returning `true` on release.

- Given `owner > 0`
- Returns `m.value == old(m.value)`

### `rwlock_new(initial: int) -> AsyncRwLockI64`

Allocates an unlocked `AsyncRwLockI64` guarding `initial`.

- Returns `result.readers == 0 and result.writer_owner == 0 and result.value == initial`

### `rwlock_try_read(rw: AsyncRwLockI64) -> bool`

Acquires a shared reader guard iff no writer holds `rw` (`rw.writer_owner == 0`) and reader count is below `65536`.

- Returns `rw.value == old(rw.value)`
- Returns `result == true implies (rw.readers > 0 and rw.writer_owner == 0)`

### `rwlock_read_val(rw: AsyncRwLockI64) -> int`

Reads the guarded payload of `rw`. Z3 statically requires an active reader (`rw.readers > 0`).

- Given `rw.readers > 0`
- Returns `result == rw.value`

### `rwlock_read_unlock(rw: AsyncRwLockI64) -> bool`

Releases one shared reader guard, returning `true` iff a reader was active.

- Returns `rw.value == old(rw.value)`

### `rwlock_try_write(rw: AsyncRwLockI64, owner: int) -> bool`

Acquires the exclusive writer guard for `owner > 0` iff `rw.readers == 0 and rw.writer_owner == 0`.

- Given `owner > 0`
- Returns `rw.value == old(rw.value)`
- When `old(rw.readers) == 0 and old(rw.writer_owner) == 0`, returns `result == true`
- Returns `result == true implies (rw.writer_owner == owner and rw.readers == 0)`

### `rwlock_write_val(rw: AsyncRwLockI64, owner: int, next_val: int) -> unit`

Updates the guarded payload of `rw`. Z3 statically requires exclusive write ownership (`rw.writer_owner == owner and rw.readers == 0`).

- Given `owner > 0 and rw.writer_owner == owner and rw.readers == 0`
- Returns `rw.writer_owner == owner and rw.readers == 0 and rw.value == next_val`

### `rwlock_write_unlock(rw: AsyncRwLockI64, owner: int) -> bool`

Releases the exclusive writer guard iff held by `owner`.

- Given `owner > 0`
- Returns `rw.value == old(rw.value)`

### `mutex_rwlock_demo(initial: int, delta: int) -> int`

Exercises mutex contention, owner-guarded read/write, multi-reader sharing, writer exclusion while readers are active, and exclusive write update, returning `initial + delta`.

- Given `-1000000 <= initial <= 1000000 and -1000000 <= delta <= 1000000`
- Returns `result == initial + delta`

| initial | delta | returns |
| --- | --- | --- |
| 10 | 5 | 15 |
| 0 | -7 | -7 |
| 100 | 25 | 125 |

#### Fuzz (20 runs, `a`: int(-1000..=1000), `b`: int(-1000..=1000))
- `mutex_rwlock_demo(a, b) == a + b`
