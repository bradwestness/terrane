# std/async/watch

Latest-value broadcast channel (`WatchChannel`, `WatchReceiver`) for configuration updates,
health state, and cancellation/shutdown signals with monotonic version tracking and cooperative
`async.sleep_ms` polling.

## Invariants
- `WatchChannel`: `version >= 0`
- `WatchReceiver`: `last_seen >= 0`

## Behavior

### `watch_new(initial: int) -> WatchChannel`

Creates an open `WatchChannel` seeded with `initial` at version `1`.

- Returns `result.value == initial and result.version == 1 and result.closed == false`

### `watch_subscribe(ch: WatchChannel) -> WatchReceiver`

Subscribes a new `WatchReceiver` with `last_seen == 0` so its first check observes the current value.

- Returns `result.last_seen == 0`

### `watch_subscribe_current(ch: WatchChannel) -> WatchReceiver`

Subscribes a new `WatchReceiver` already synchronized to `ch.version` (only sees subsequent updates).

- Returns `result.last_seen == ch.version`

### `watch_send(ch: WatchChannel, next_val: int) -> bool`

Publishes `next_val` to `ch` and increments `ch.version` if open (returning `false` if closed or at version ceiling).

### `watch_send_if_modified(ch: WatchChannel, next_val: int) -> bool`

Publishes `next_val` only when `next_val != ch.value` and `ch` is open, returning `true` iff a new version was published.

### `watch_close(ch: WatchChannel) -> unit`

Closes `ch` so future sends return `false` while receivers can still read the final value.

- Returns `ch.closed == true`

### `watch_has_changed(ch: WatchChannel, rx: WatchReceiver) -> bool`

Returns `true` iff `ch.version != rx.last_seen`.

### `watch_borrow(ch: WatchChannel, rx: WatchReceiver) -> int`

Synchronizes `rx.last_seen = ch.version` and returns `ch.value`.

- Returns `result == ch.value and rx.last_seen == ch.version`

### `watch_wait_changed(ch: WatchChannel, rx: WatchReceiver, max_polls: int, wait_ms: int) -> bool`

Cooperatively polls up to `max_polls` times with `wait_ms` virtual backoff until `ch.version != rx.last_seen` or `ch.closed`, returning `true` iff an unseen update is available.

- Given `1 <= max_polls <= 16 and 0 <= wait_ms <= 10000`

### `watch_demo(updates: int) -> int`

Exercises subscribe, `send_if_modified` deduplication, `borrow`, and `close` across `updates` publications, returning the final observed value.

- Given `0 <= updates <= 64`

| updates | returns |
| --- | --- |
| 0 | 100 |
| 1 | 101 |
| 10 | 110 |
| 64 | 164 |

#### Fuzz (20 runs, `u`: int(0..=64))
- `watch_demo(u) == 100 + u`
