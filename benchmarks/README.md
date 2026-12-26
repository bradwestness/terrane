# External Web Benchmark Suites (`benchmarks/`)

Reproducible, Z3-verified Terrane server entries and pinned Dockerfiles ready for submission to
external web-framework benchmarks, backed by the multi-arch GHCR toolchain image
(`ghcr.io/bradwestness/terrane`, built from the root [Containerfile](../Containerfile)).

## Suites

| Suite | Target Upstream Repository | Port | Profiles / Contract |
| --- | --- | --- | --- |
| [`web_frameworks/`](web_frameworks/) | [`the-benchmarker/web-frameworks`](https://github.com/the-benchmarker/web-frameworks) | `3000` | Full **v2** 6-route contract (`GET /`, `GET /user/{id}`, `POST /user`, `GET /serialization`, `POST /deserialization`, `POST /upload` with streaming 256 KiB+ RFC 7578 multipart + SHA-256) + RFC 9110 `Date` header on every 2xx response + upstream Mustache templates (`upstream/{config.yaml,Dockerfile}`) |
| [`httparena/`](httparena/) | [`http-arena/HttpArena`](https://github.com/http-arena/HttpArena) | `8080` | `baseline`, `limited-conn`, `uneven-con`, `latency-1m`, `latency-10k`, `json-comp` (gzip + Brotli), `/static/*` (traversal-safe + `.br`/`.gz`), `/spec` & `/spec/headers` (`spec: ["h1"]`), `async-db` & 201-row `fortunes` (live PostgreSQL via `ext/postgres` honoring `DATABASE_MAX_CONN`) |
| [`tfb_bench/`](tfb_bench/) | TechEmpower-inspired loopback suite | `8080` | Multi-core `SO_REUSEPORT` (`epoll`/`kqueue` + opt-in `--uring`), `/plaintext`, `/json`, `/db`, `/queries`, `/updates`, `/fortunes` (Pave streaming views + embedded SQLite 3.55.0), and built-in `ext/bench/http` load generator (`scripts/bench-techempower.py`) |

## Running Locally (Podman or Docker)

```bash
# Build the local toolchain Containerfile, build both benchmark Dockerfiles,
# run full contract compliance (including RFC 9110 Date headers, --cpuset-cpus,
# 64 KiB chunked /spec, and live 201-row PostgreSQL for HttpArena),
# and measure live throughput:
./benchmarks/run-benchmarks.sh all

# Or run one suite:
./benchmarks/run-benchmarks.sh web_frameworks
./benchmarks/run-benchmarks.sh httparena
```

Every `Dockerfile` defaults to `ARG TERRANE_IMAGE=ghcr.io/bradwestness/terrane:0.14.0` and runs
`terrane verify core.trn.v.md` inside the Docker build stage before emitting the native static Linux
binary.

## Upstream Submission Layout

- **`the-benchmarker/web-frameworks`**:
  - Copy `benchmarks/web_frameworks/upstream/config.yaml` and `upstream/Dockerfile` -> `terrane/{config.yaml,Dockerfile}`
  - Copy `benchmarks/web_frameworks/{config.yaml,_plate.trn.v.md,core.trn.v.md,main.trn.v.md,.trn/}` -> `terrane/terrane/`
- **`http-arena/HttpArena`**:
  - Copy `benchmarks/httparena/{Dockerfile,meta.json,_plate.trn.v.md,core.trn.v.md,main.trn.v.md,.trn/}` -> `frameworks/terrane/`
