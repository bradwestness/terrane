# ext/servicebus/auth

Pure (`Only: alloc`), Z3-verified Azure Service Bus connection string parser, RFC 3986
percent-encoder, HMAC-SHA256 Shared Access Signature (`SharedAccessSignature`) token generator,
and Service Bus entity/subscription/DLQ path helpers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `sb_url_encode(s: bytes) -> bytes`
RFC 3986 percent-encodes `s` (leaving ASCII alphanumerics and `-`, `_`, `.`, `~` unescaped;
encoding all other bytes as uppercase `%XX` for Azure SAS `sr=` and `sig=` parameters).
- Returns `len(result) >= 0`

| s | returns |
| --- | --- |
| "abc-123_." | "abc-123_." |
| "amqp://localhost/queue.1" | "amqp%3A%2F%2Flocalhost%2Fqueue.1" |
| "a+b/c=" | "a%2Bb%2Fc%3D" |

### `sb_build_sas_token(resource_uri: bytes, key_name: bytes, key_value: bytes, expiry_unix_s: int) -> bytes`
Computes an Azure Service Bus Shared Access Signature token
`SharedAccessSignature sr=<enc(uri)>&sig=<enc(b64(hmac_sha256(key_value, enc(uri) + "\n" + expiry)))>&se=<expiry>&skn=<key_name>`.
- Given `expiry_unix_s >= 0`
- Returns `len(result) >= 0`

| resource_uri | key_name | key_value | expiry_unix_s | returns |
| --- | --- | --- | --- | --- |
| "amqp://localhost/queue.1" | "RootManageSharedAccessKey" | "SAS_KEY_VALUE" | 1800000000 | "SharedAccessSignature sr=amqp%3A%2F%2Flocalhost%2Fqueue.1&sig=vjuLKL2qA91QaU0f4EImQEleXQECNGzVWENaMjqhb0M%3D&se=1800000000&skn=RootManageSharedAccessKey" |

### `sb_parse_connection_string(conn_str: bytes) -> ParsedConnStr`
Parses an Azure Service Bus connection string (`Endpoint=sb://...` or `amqp://...` or `amqps://...`,
`SharedAccessKeyName=...`, `SharedAccessKey=...`, optional `EntityPath=...`, optional
`UseDevelopmentEmulator=true`). Sets `use_tls = false` and default `port = 5672` when
`UseDevelopmentEmulator=true` or `amqp://` is specified; otherwise `use_tls = true` and default
`port = 5671`. Fails closed (`ok = false`) if `Endpoint` host is missing or port is invalid.
- When `len(conn_str) == 0`, returns `not result.ok`

### `sb_subscription_path(topic: bytes, subscription: bytes) -> bytes`
Formats an Azure Service Bus topic subscription AMQP address (`"<topic>/Subscriptions/<subscription>"`).
- Given `len(topic) <= 65536 and len(subscription) <= 65536`
- Returns `len(result) == len(topic) + len(subscription) + 15`

| topic | subscription | returns |
| --- | --- | --- |
| "topic.1" | "subscription.3" | "topic.1/Subscriptions/subscription.3" |

### `sb_dlq_path(entity_path: bytes) -> bytes`
Formats an Azure Service Bus dead-letter sub-queue AMQP address (`"<entity_path>/$deadletterqueue"`).
- Given `len(entity_path) <= 65536`
- Returns `len(result) == len(entity_path) + 17`

| entity_path | returns |
| --- | --- |
| "queue.1" | "queue.1/$deadletterqueue" |

### `sb_resource_uri(host: bytes, entity_path: bytes) -> bytes`
Formats an Azure Service Bus `$cbs` audience URI (`"amqp://<host>/<entity_path>"`).
- Given `len(host) <= 65536 and len(entity_path) <= 65536`
- Returns `len(result) == len(host) + len(entity_path) + 8`

| host | entity_path | returns |
| --- | --- | --- |
| "myns.servicebus.windows.net" | "orders" | "amqp://myns.servicebus.windows.net/orders" |
