# std

Terrane standard library meta-plate bundling:
- Pure zero-allocation primitives (`std/core`: `Only: pure`)
- IEEE-754 `f64` math, transcendentals & Z3-verified exact `Decimal` (`std/math`: `Only: pure` / `alloc`)
- Growable arena containers & codecs (`std/alloc`: `Only: alloc`)
- Ergonomic CLI argument parsing (`std/cli`: `Only: alloc`)
- UTF-8/ASCII text, URL decoding, integer & ISO-8601 UTC formatting (`std/text`: `Only: alloc`)
- Pure-Terrane compression codecs & checksums (`std/compress`: `Only: alloc`)
- RFC 8259 JSON parser & structured builder (`std/json`: `Only: alloc`)
- TOML v1.0 configuration parser (`std/toml`: `Only: alloc`)
- Protocol Buffers v3 wire codec (`std/proto`: `Only: alloc`)
- Pure HTML5 XSS-safe structured builder & URL validator (`std/html`: `Only: alloc`)
- Pure XML 1.0 + Namespaces DOM parser, serializer & XPath selector engine (`std/xml`: `Only: alloc`)
- Production cryptography primitives (`std/crypto`: `Only: alloc, clock, rng`)
- Virtualized host, stream, process & simulation plates (`std/io`, `std/time`, `std/rand`, `std/async`, `std/fs`, `std/http`, `std/db`, `std/net`, `std/proc`, `std/sim`)

Consumers attenuate capabilities via `allow: ...` (e.g. `- std (allow: pure)` exposes only `std/core`).

## Permissions
- Only: `alloc, io, clock, rng, async, fs, http, db, net, proc`

## Includes
- `std/core`
- `std/math`
- `std/alloc`
- `std/cli`
- `std/text`
- `std/compress`
- `std/json`
- `std/toml`
- `std/proto`
- `std/html`
- `std/cel`
- `std/xml`
- `std/crypto`
- `std/io`
- `std/time`
- `std/rand`
- `std/async`
- `std/fs`
- `std/http`
- `std/db`
- `std/net`
- `std/proc`
- `std/sim`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 16 MB
- Fuel: <= 250,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
