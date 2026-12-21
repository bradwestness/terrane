# Roadmap

Forward-looking priorities for **Terrane** — 100% self-hosted across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`), bootstrapping directly from pinned GitHub Releases (`Stage 0 vN-1 -> Stage 1 == Stage 2` bit-exact) with compact `.wasm` compiler seeds retained as the architecture-neutral new-target fallback. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Nested Struct Invariant Propagation (`spec_verify`):** Automatically expand imported `## Invariants` for struct-typed fields nested inside wrapper structs so wrapper state types do not need separate parameter passing to satisfy callee preconditions.
2. **Full HTTP/2 Support (`std/http/h2` + `ext/http`):** Z3-verified RFC 9113 binary framing (`DATA`, `HEADERS`, `RST_STREAM`, `SETTINGS`, `PING`, `GOAWAY`, `WINDOW_UPDATE`, `CONTINUATION`), RFC 7541 HPACK header compression (static + bounded dynamic table + Huffman codec), per-stream and connection-level flow control, trailers, and concurrent stream multiplexing over both cleartext `h2c` (prior knowledge / upgrade) and TLS ALPN `"h2"` across `ext/http/server` (`ConnPool` / `io_uring` / `epoll` / `kqueue`) and `ext/http/client` with automatic HTTP/1.1 fallback.
3. **Full gRPC & Protocol Buffers Support (`std/proto` + `ext/grpc` + compile-time service wiring):** Zero-dependency, Z3-verified Protobuf v3 wire codec (`plates/std/proto/`: varints, zigzag, packed repeated fields, length-delimited submessages, bounded nesting, unknown-field preservation); full gRPC-over-HTTP/2 transport (`plates/ext/grpc/`: length-prefixed framing with `gzip`/`zstd` compression, `grpc-status`/`grpc-message` trailers, `grpc-timeout` deadlines, metadata + `ext/otel` `traceparent` propagation, unary + server/client/bidirectional streaming, gRPC Health Checking, and Server Reflection); and compile-time `.proto` / `## Grpc` stub and dispatcher synthesis with capability attenuation.

## Next

- **Grammar-Constrained Decoding & RL Oracle Harness (`terrane oracle`):** Export canonical EBNF/GBNF grammar masks for `.trn` / `.trn.v.md` and a fast JSONL batch verification oracle backed by the batched Z3 worker pool for training agent models directly against the Terrane compiler.
- **External Plate & Wasm Component Dependency Lockfile (`terrane fetch`):** Pull BLAKE3-pinned external Plates and polyglot `.wasm` Components (from GitHub Releases or OCI registries) via `_plate.trn.v.md` + lockfile with monotonic capability attenuation.
- **Wasm SIMD128 & Parallel Multi-Core Plate Builds:** Add SIMD128 lowering for vector-heavy `.wasm` modules and parallelize multi-Plate dependency builds (`terrane build --all`) directly inside `terrane-build`.
