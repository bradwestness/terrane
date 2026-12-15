# std/async/stream

Bounded backpressured async channel/stream primitives (`open`, `send`, `recv`, `close`, `buffered`, `is_closed`, `is_drained`, `send_with_backpressure`, `pipe_n`) backed by deterministic `SimChan` (`env.chan.*`) and WASI Preview 3 `stream<list<u8>>` semantics.

## Permissions
- Only: `alloc, async`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked

## Functions

### `open(cap: int) -> int`

Allocates a bounded FIFO byte-chunk stream channel with capacity `cap` (`1 <= cap <= 1024`), returning its non-negative channel handle.

- Param `cap`: Maximum buffered chunk capacity (`1 <= cap <= 1024`).

#### Contracts
- Given `1 <= cap <= 1024`
- Returns `result >= 0`

#### Examples
| cap | returns |
| --- | --- |
| 1 | 0 |
| 16 | 0 |

### `send(ch: int, chunk: bytes) -> bool`

Attempts to push `chunk` into bounded stream `ch`, returning `true` if buffered or `false` on backpressure (channel full), closed channel, or invalid handle.

- Param `ch`: Channel handle returned by `open`.
- Param `chunk`: Byte payload to enqueue.

#### Examples
| ch | chunk | returns |
| --- | --- | --- |
| 99 | "hello" | false |

### `recv(ch: int) -> bytes`

Pops the next FIFO byte chunk from stream `ch`, returning an empty slice if empty or invalid.

- Param `ch`: Channel handle returned by `open`.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| ch | returns |
| --- | --- |
| 99 | "" |

### `close(ch: int) -> unit`

Half-closes stream `ch` so subsequent `send` calls return `false` while already-buffered chunks remain readable until drained.

- Param `ch`: Channel handle returned by `open`.

### `buffered(ch: int) -> int`

Returns the current number of unread chunks buffered in stream `ch` (`0` if empty or invalid).

- Param `ch`: Channel handle returned by `open`.

#### Contracts
- Returns `result >= 0`

#### Examples
| ch | returns |
| --- | --- |
| 99 | 0 |

### `is_closed(ch: int) -> bool`

Returns `true` iff stream `ch` has been closed or is an invalid handle.

- Param `ch`: Channel handle returned by `open`.

#### Examples
| ch | returns |
| --- | --- |
| 99 | true |

### `is_drained(ch: int) -> bool`

Returns `true` iff stream `ch` is closed and has zero remaining buffered chunks.

- Param `ch`: Channel handle returned by `open`.

#### Examples
| ch | returns |
| --- | --- |
| 99 | true |

### `send_with_backpressure(ch: int, chunk: bytes, max_retries: int, wait_ms: int) -> bool`

Attempts to enqueue `chunk` into stream `ch`, retrying up to `max_retries` times with `wait_ms` virtual milliseconds of backoff when backpressured while the channel remains open.

- Param `ch`: Channel handle returned by `open`.
- Param `chunk`: Byte payload to enqueue.
- Param `max_retries`: Maximum total send attempts (`1 <= max_retries <= 8`).
- Param `wait_ms`: Virtual sleep backoff between retries (`0 <= wait_ms <= 10000`).

#### Contracts
- Given `1 <= max_retries <= 8`
- Given `0 <= wait_ms <= 10000`

#### Examples
| ch | chunk | max_retries | wait_ms | returns |
| --- | --- | --- | --- | --- |
| 99 | "x" | 3 | 10 | false |

### `pipe_n(src: int, dst: int, max_items: int) -> int`

Pumps up to `max_items` buffered chunks from `src` into `dst`, stopping cleanly when `src` is empty or `dst` exerts backpressure, and returns the exact count transferred.

- Param `src`: Source channel handle.
- Param `dst`: Destination channel handle.
- Param `max_items`: Upper bound on chunks to transfer (`0 <= max_items <= 1024`).

#### Contracts
- Given `0 <= max_items <= 1024`
- Returns `0 <= result <= max_items`

#### Examples
| src | dst | max_items | returns |
| --- | --- | --- | --- |
| 98 | 99 | 4 | 0 |
| 98 | 99 | 0 | 0 |
