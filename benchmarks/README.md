# External Web Benchmark Suites (`benchmarks/`)

Reproducible, Z3-verified Terrane server entries and pinned Dockerfiles ready for submission to
external web-framework benchmarks, backed by the multi-arch GHCR toolchain image
(`ghcr.io/bradwestness/terrane`, built from the root [Containerfile](../Containerfile)).

## Suites

| Suite | Target Upstream Repository | Port | Profiles / Contract |
| --- | --- | --- | --- |
| [`web_frameworks/`](web_frameworks/) | [`the-benchmarker/web-frameworks`](https://github.com/the-benchmarker/web-frameworks) | `3000` | Full **v2** 6-route contract (`GET /`, `GET /user/{id}`, `POST /user`, `GET /serialization`, `POST /deserialization`, `POST /upload` with streaming 256 KiB+ RFC 7578 multipart + SHA-256) |
| [`httparena/`](httparena/) | [`http-arena/HttpArena`](https://github.com/http-arena/HttpArena) | `8080` | `baseline`, `limited-conn`, `latency-1m`, `latency-10k`, `json-comp` (gzip + Brotli), `8gbit` (`/echo`), `/static/*` (traversal-safe + `.br`/`.gz`), `/spec` & `/spec/headers`, `async-db` & `fortunes` (live PostgreSQL via `ext/postgres`) |
| [`tfb_bench/`](tfb_bench/) | TechEmpower-inspired loopback suite | `8080` | Multi-core `SO_REUSEPORT` (`epoll`/`kqueue` + opt-in `--uring`), `/plaintext`, `/json`, `/db`, `/queries`, `/updates`, `/fortunes` (Pave streaming views + embedded SQLite 3.55.0), and built-in `ext/bench/http` load generator (`scripts/bench-techempower.py`) |

## Running Locally (Podman or Docker)

```bash
# Build the local toolchain Containerfile, build both benchmark Dockerfiles,
# run full contract compliance (including live PostgreSQL for HttpArena),
# and measure live throughput:
./benchmarks/run-benchmarks.sh all

# Or run one suite:
./benchmarks/run-benchmarks.sh web_frameworks
./benchmarks/run-benchmarks.sh httparena
```

Every `Dockerfile` defaults to `ARG TERRANE_IMAGE=ghcr.io/bradwestness/terrane:0.11.0` (update
to the latest tagged release when opening upstream PRs) and runs `terrane verify core.trn.v.md`
inside the Docker build stage before emitting the native static Linux binary.
