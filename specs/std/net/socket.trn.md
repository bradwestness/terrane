# std/net/socket

Capability-confined virtualized TCP/UDP socket primitives (`connect`, `send`, `recv`, `close`, `request_reply`, `send_with_retry`, `race_connect`) backed by deterministic `SimNet` (`env.net.*`) with `host:port` sanitization, address allowlist confinement, virtual latency, and DST packet-drop fault injection.

## Permissions
- Only: `alloc, async, net`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked

## Functions

### `connect(addr: bytes) -> int`

Opens a virtual socket connection to `addr` (`host:port` or `[ipv6]:port`), returning a non-negative socket handle on success or `-1` if invalid, blocked by allowlist, or offline.

- Param `addr`: Target `host:port` address.

#### Examples
| addr | returns |
| --- | --- |
| "10.0.0.1:8080" | 0 |
| "invalid-no-port" | -1 |
| "10.0.0.1:0" | -1 |

### `send(sock: int, data: bytes) -> bool`

Sends a byte frame on open socket `sock`, returning `true` if delivered or `false` if invalid, closed, dropped by DST fault injection, or offline.

- Param `sock`: Socket handle returned by `connect`.
- Param `data`: Frame payload bytes.

#### Examples
| sock | data | returns |
| --- | --- | --- |
| 99 | "ping" | false |

### `recv(sock: int) -> bytes`

Receives the next queued inbound byte frame from socket `sock`, returning an empty slice if empty, closed, or invalid.

- Param `sock`: Socket handle returned by `connect`.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| sock | returns |
| --- | --- |
| 99 | "" |

### `close(sock: int) -> unit`

Closes virtual socket `sock`.

- Param `sock`: Socket handle returned by `connect`.

### `request_reply(addr: bytes, payload: bytes) -> bytes`

Connects to `addr`, sends `payload`, reads one reply frame, closes the socket, and returns the reply (empty slice on connection or send failure).

- Param `addr`: Target `host:port` address.
- Param `payload`: Request frame bytes.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| addr | payload | returns |
| --- | --- | --- |
| "bad-addr" | "ping" | "" |

### `send_with_retry(sock: int, data: bytes, max_attempts: int, backoff_ms: int) -> bool`

Sends `data` on socket `sock`, retrying up to `max_attempts` times with `backoff_ms` virtual milliseconds between retries when packets are dropped.

- Param `sock`: Socket handle returned by `connect`.
- Param `data`: Frame payload bytes.
- Param `max_attempts`: Maximum total attempts (`1 <= max_attempts <= 8`).
- Param `backoff_ms`: Virtual sleep backoff between retries (`0 <= backoff_ms <= 10000`).

#### Contracts
- Given `1 <= max_attempts <= 8`
- Given `0 <= backoff_ms <= 10000`

#### Examples
| sock | data | max_attempts | backoff_ms | returns |
| --- | --- | --- | --- | --- |
| 99 | "ping" | 3 | 15 | false |

### `race_connect(primary_addr: bytes, backup_addr: bytes) -> int`

Concurrently races connections to `primary_addr` and `backup_addr` via structured `(race ...)` concurrency, returning the handle of the faster endpoint.

- Param `primary_addr`: Primary `host:port` endpoint.
- Param `backup_addr`: Backup `host:port` endpoint.

#### Examples
| primary_addr | backup_addr | returns |
| --- | --- | --- |
| "bad-a" | "bad-b" | -1 |
