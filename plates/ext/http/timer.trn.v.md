# ext/http/timer

Lazy-allocated, zero-overhead binary min-heap timer wheel (`TimerHeap`) for non-blocking
`epoll`/`kqueue`/`poll` HTTP servers. Stores ABA-safe `(deadline_ms, slot, token, payload_a,
payload_b)` entries in flat `buf` arrays with `O(log N)` push/pop and `O(1)` next-wait timeout
calculation (`timer_heap_next_wait_ms`).

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `timer_heap_empty() -> TimerHeap`

Returns an empty lazy `TimerHeap` (`count == 0`, `cap == 0`, zero heap storage allocated until
the first `timer_heap_push`).

- Returns `result.count == 0 and result.cap == 0`

### `timer_heap_new(cap: int) -> TimerHeap`

Allocates a `TimerHeap` with fixed capacity clamped to `1..=16384`.

- Returns `result.count == 0 and result.cap >= 1 and result.cap <= 16384`

### `timer_heap_push(h: TimerHeap, deadline_ms: int, slot: int, tok: int, payload_a: int, payload_b: int) -> bool`

Inserts a timer entry `(deadline_ms, slot, tok, payload_a, payload_b)` into `h` in `O(log N)`
time, lazily allocating `4096` slots if `h.cap == 0`. Returns `false` if `slot < 0`, `tok < 0`,
or `h` is full.

- When `slot < 0 or tok < 0`, returns `result == false`
- Returns `(slot >= 0 and tok >= 0 and old(h.cap) > 0 and old(h.cap) <= 16384 and old(h.count) >= 0 and old(h.count) < old(h.cap) and len(old(h.deadline)) >= old(h.cap) and len(old(h.slot)) >= old(h.cap) and len(old(h.tok)) >= old(h.cap) and len(old(h.payload_a)) >= old(h.cap) and len(old(h.payload_b)) >= old(h.cap)) implies result == true`

### `timer_heap_pop_into(h: TimerHeap, out5: buf) -> bool`

Removes the earliest-deadline timer entry from `h` in `O(log N)` time and writes
`[deadline_ms, slot, tok, payload_a, payload_b]` into `out5[0..5]`. Returns `false` if `h` is
empty or `len(out5) < 5`.

- When `len(out5) < 5`, returns `result == false`
- Returns `(len(out5) >= 5 and old(h.cap) > 0 and old(h.cap) <= 16384 and old(h.count) > 0 and old(h.count) <= old(h.cap) and len(old(h.deadline)) >= old(h.cap) and len(old(h.slot)) >= old(h.cap) and len(old(h.tok)) >= old(h.cap) and len(old(h.payload_a)) >= old(h.cap) and len(old(h.payload_b)) >= old(h.cap)) implies result == true`

### `timer_heap_peek_deadline(h: TimerHeap) -> int`

Returns the earliest deadline (`deadline[0]`) in `h`, or `-1` if `h` is empty.

- When `h.count <= 0`, returns `result == -1`

### `timer_heap_next_wait_ms(h: TimerHeap, now_ms: int, max_wait_ms: int) -> int`

Computes the optimal `epoll_wait`/`poll` timeout in milliseconds (`0..=clamped_max_wait`) given
current monotonic time `now_ms` and cap `max_wait_ms` (`1..=60000`). Returns `0` when a timer is
already due and `clamped_max_wait` when `h` is empty.

- Given `max_wait_ms >= 1 and max_wait_ms <= 60000`
- Returns `result >= 0 and result <= max_wait_ms`
- When `h.count <= 0`, returns `result == max_wait_ms`
