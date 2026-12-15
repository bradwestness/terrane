# std/http/client

Capability-confined virtual HTTP client primitives (`get`, `post`, `last_status`, `is_ok`, `is_retryable`, `get_or_default`, `get_with_retry`, `race_get`) backed by deterministic `SimHttp` (`env.http.*`) with host-allowlist confinement, URL sanitization, virtual clock latency, and DST fault injection.

## Permissions
- Only: `alloc, async, http`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked

## Functions

### `get(url: bytes) -> bytes`

Performs a virtualized HTTP GET request against `url`, returning the response body (empty on 404, blocked host, invalid URL, or offline fault).

- Param `url`: Target `http://` or `https://` URL.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| url | returns |
| --- | --- |
| "https://example.invalid/missing" | "" |
| "file:///etc/passwd" | "" |

### `post(url: bytes, body: bytes) -> bytes`

Performs a virtualized HTTP POST request to `url` with `body`, returning the response body.

- Param `url`: Target `http://` or `https://` URL.
- Param `body`: Request payload bytes.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| url | body | returns |
| --- | --- | --- |
| "https://example.invalid/submit" | "payload" | "" |
| "ftp://bad.host/x" | "x" | "" |

### `last_status() -> int`

Returns the HTTP status code of the most recent `get` or `post` call in this sandbox (`0` if no request has been made yet).

#### Examples
| returns |
| --- |
| 0 |

### `is_ok(status: int) -> bool`

Returns `true` iff `status` is a 2xx HTTP success code (`200 <= status <= 299`).

- Param `status`: HTTP status code.

#### Contracts
- Returns `result == (200 <= status && status < 300)`

#### Examples
| status | returns |
| --- | --- |
| 200 | true |
| 204 | true |
| 299 | true |
| 199 | false |
| 300 | false |
| 404 | false |
| 503 | false |

### `is_retryable(status: int) -> bool`

Returns `true` iff `status` represents a transient retryable HTTP condition (`429`, `502`, `503`, or `504`).

- Param `status`: HTTP status code.

#### Contracts
- Returns `result == (status == 429 || status == 502 || status == 503 || status == 504)`

#### Examples
| status | returns |
| --- | --- |
| 200 | false |
| 400 | false |
| 404 | false |
| 429 | true |
| 500 | false |
| 502 | true |
| 503 | true |
| 504 | true |

### `get_or_default(url: bytes, fallback: bytes) -> bytes`

Performs an HTTP GET against `url`; returns the response body when `last_status` is 2xx, otherwise copies and returns `fallback`.

- Param `url`: Target `http://` or `https://` URL.
- Param `fallback`: Fallback payload returned on non-2xx status.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| url | fallback | returns |
| --- | --- | --- |
| "https://example.invalid/missing" | "offline-default" | "offline-default" |
| "javascript:alert(1)" | "blocked" | "blocked" |

### `get_with_retry(url: bytes, max_attempts: int, backoff_ms: int) -> bytes`

Fetches `url`, retrying up to `max_attempts` times with `backoff_ms` virtual milliseconds between retries whenever `last_status` is retryable (`429`/`502`/`503`/`504`).

- Param `url`: Target `http://` or `https://` URL.
- Param `max_attempts`: Maximum total attempts (`1 <= max_attempts <= 8`).
- Param `backoff_ms`: Virtual sleep delay between retries (`0 <= backoff_ms <= 10000`).

#### Contracts
- Given `1 <= max_attempts <= 8`
- Given `0 <= backoff_ms <= 10000`
- Returns `len(result) >= 0`

#### Examples
| url | max_attempts | backoff_ms | returns |
| --- | --- | --- | --- |
| "https://example.invalid/missing" | 3 | 50 | "" |

### `race_get(primary_url: bytes, backup_url: bytes) -> bytes`

Concurrently races `primary_url` against `backup_url` via structured `(race ...)` concurrency, returning the faster response body and deterministically cancelling the slower branch.

- Param `primary_url`: Primary endpoint URL.
- Param `backup_url`: Backup endpoint URL.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| primary_url | backup_url | returns |
| --- | --- | --- |
| "https://a.invalid/1" | "https://b.invalid/2" | "" |
