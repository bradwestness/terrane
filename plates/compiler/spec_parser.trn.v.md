# compiler/spec_parser

Parses VerifiedMark / Terrane (`.trn.v.md`) specifications, spec-only interfaces (`## Interface`), compile-time DI bindings (`## Bindings`), HTTP route tables (`## Routes`), compile-time static asset bundles (`## Assets`), compile-time WebAssembly library imports (`## Wasm`), declarative application wiring (`## Config`, `## Services`, `## Models`), compile-time gRPC/Protobuf wiring (`## Grpc`), agent & implementation steering (`## Guidance`), desktop application packaging manifests (`## App`), test suites (`## Tests`, `## Expect Failure`), and `_plate.trn.v.md` Plate manifests/ceilings directly from UTF-8 bytes in a single pass into a flat linear-memory AST buffer with zero-copy source spans (covering headers, docstrings, constants, invariants, contracts, inline example tables, `Case` bullets & fences, `Scenario` stateful host fixtures, `State Machine` metadata & transitions, `Sequence`, `Topology`, `Simulate`, and `Fuzz`).

## Constants
- `HEADER_LEN = 16`
- `RECORD_STRIDE = 6`
- `STATUS_OK = 0`
- `ERR_MISSING_TITLE = 1`
- `ERR_DUP_TITLE = 2`
- `ERR_BAD_NAMESPACE = 3`
- `ERR_UNCLOSED_FENCE = 4`
- `ERR_DUP_SECTION = 5`
- `ERR_BAD_PERMISSION = 6`
- `ERR_BAD_LIMIT = 7`
- `ERR_BAD_EXPORT = 8`
- `ERR_BAD_SUBSECTION = 9`
- `ERR_BAD_CONTRACT = 10`
- `ERR_BAD_MERMAID = 12`
- `ERR_BAD_DEP = 14`
- `ERR_BAD_SIMULATE = 15`
- `ERR_BAD_FUZZ = 16`

## Limits
- Wasm size: <= 44 KB
- Memory: <= 256 KB

## Behavior

### `parse_spec_md(src: bytes) -> buf`

Parses a VerifiedMark `.trn.v.md` document into a flat linear-memory header + 6-word record table with zero-copy source spans.

- Returns `len(result) >= HEADER_LEN`

### `spec_status(src: bytes) -> int`

Parses `src` and returns `STATUS_OK` (`0`) on success or a structured parse error code (`1..=12`).

- Returns `result >= 0`

| src | returns |
| --- | --- |
| "" | ERR_MISSING_TITLE |
| "# a/b\n" | STATUS_OK |
| "# a\n# b\n" | ERR_DUP_TITLE |
| "# 123bad\n" | ERR_BAD_NAMESPACE |
| "# a\n```text\nhi" | ERR_UNCLOSED_FENCE |
| "# a\n## Limits\n## Limits\n" | ERR_DUP_SECTION |
| "# a\n## Permissions\n- Only: lasers\n" | ERR_BAD_PERMISSION |
| "# a\n## Permissions\n- Only: alloc, async\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc, fs\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc, http, db\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc, async, net\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc, proc\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc, smt, wasm\n" | STATUS_OK |
| "# a\n## Limits\n- Frobs: <= 5\n" | ERR_BAD_LIMIT |
| "# a\n## Limits\n- Overflow: checked\n" | STATUS_OK |
| "# a\n## Limits\n- Overflow: bv\n" | STATUS_OK |
| "# a\n## Limits\n- Overflow: unbounded\n" | STATUS_OK |
| "# a\n## Limits\n- Overflow: bogus\n" | ERR_BAD_LIMIT |
| "# a\n## Limits\n- Overflow: checked\n- Overflow: bv\n" | ERR_BAD_LIMIT |
| "# a\n### Examples\n" | ERR_BAD_SUBSECTION |
| "# a\n## Topology\n```mermaid\nflowchart LR\n  a -->|pure| b\n```\n" | STATUS_OK |
| "# a\n## Sequence: demo\n```mermaid\nsequenceDiagram\n  C->>S: f()\n  S-->>C: 0\n```\n" | STATUS_OK |
| "# a\n## Behavior\n### `f(x: int) -> int`\n- Param `x`: n\n| x | returns |\n| - | - |\n| 1 | 1 |\n" | STATUS_OK |
| "# a\n## Behavior\n### `f(s: bytes) -> bytes`\n#### Fuzz (20 runs, `s`: bytes(0..=32))\n- `f(f(s)) == s`\n" | STATUS_OK |
| "# a\n## Behavior\n### `f(s: bytes) -> int`\n#### Case: fenced\n- s:\n```text\nhi\n```\n- returns: 2\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc\n- Allow: io\n" | ERR_BAD_PERMISSION |
| "# a\n## Limits\n- Memory: <= 5000000000 B\n" | ERR_BAD_LIMIT |
| "# a\n## Behavior\n### `f(result: int) -> int`\n" | ERR_BAD_EXPORT |
| "# a\n## Behavior\n### `f(s:S,e:E)->R`\n#### State Machine\n```mermaid\nstateDiagram-v2\ndirection UP\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Behavior\n### `f(s:S,e:E)->R`\n#### State Machine\n```mermaid\nstateDiagram-v2\nA-->B:1bad\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Topology\n```mermaid\nflowchart LR\nw[\"a/b\"]-->|alloc|l[\"c\"]\n```\n" | STATUS_OK |
| "# a\n## Topology\n```mermaid\nsequenceDiagram\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Topology\n```mermaid\nflowchart LR\n  a -->|lasers| b\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Topology\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence: ok\n- Seed: 7\n```mermaid\nsequenceDiagram\n  participant C\n  participant S\n  C->>S: f(1)\n  S-->>C: 2\n  Note right of S: stdout \"hi\"\n```\n" | STATUS_OK |
| "# a\n## Sequence\n```mermaid\nsequenceDiagram\n  A->>B: f()\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n```mermaid\nsequenceDiagram\n  B-->>A: 1\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n```mermaid\nsequenceDiagram\n  A->>B: f()\n  A-->>B: 1\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n```mermaid\nsequenceDiagram\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n```mermaid\nflowchart LR\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n```text\nsequenceDiagram\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n```mermaid\nsequenceDiagram\n  Note right of S: stdout \"x\"\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence\n- Unknown: 1\n```mermaid\nsequenceDiagram\n  A->>B: f()\n  B-->>A: 1\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Sequence: login (happy path)\n```mermaid\nsequenceDiagram\n  A->>B: f()\n  B-->>A: 1\n```\n" | STATUS_OK |
| "# a\n## Sequence\n```mermaid\nsequenceDiagram\n  A->>B: f()\n  B-->>A:\n```\n" | ERR_BAD_MERMAID |
| "# a\n## Entrypoint\n- `main`\n" | STATUS_OK |
| "# a\n## Entrypoint\n- `app/main::run`\n" | STATUS_OK |
| "# a\n## Entrypoint\n" | ERR_BAD_DEP |
| "# a\n## Entrypoint\n- `main`\n- `other`\n" | ERR_BAD_DEP |
| "# a\n## Entrypoint\n- `app/main::1bad`\n" | ERR_BAD_DEP |
| "# a\n## Entrypoint\n- `main`\n## Entrypoint\n- `main`\n" | ERR_DUP_SECTION |
| "# a\n## Permissions\n- Only: pure\n" | STATUS_OK |
| "# a\n## Permissions\n- Only: alloc, io, clock\n" | STATUS_OK |
| "# a\n## Limits\n- Profile: embedded\n" | STATUS_OK |
| "# a\n## Limits\n- Profile: standard\n- Overflow: bv\n" | STATUS_OK |
| "# a\n## Limits\n- Profile: heavy\n" | STATUS_OK |
| "# a\n## Limits\n- Profile: bogus\n" | ERR_BAD_LIMIT |
| "# a\n## Limits\n- Max fn params: <= 8\n- Max fn branches: <= 30\n- Max loop depth: <= 3\n- Max fn lines: <= 150\n- Max file lines: <= 600\n" | STATUS_OK |
| "# a\n## Limits\n- Max fn params: <= 8\n- Max fn params: <= 10\n" | ERR_BAD_LIMIT |
| "# a\n## Limits\n- Max file lines: <= 0\n" | ERR_BAD_LIMIT |
| "# a\n## Invariants\n- `StrBuf`: `0 <= count <= len(data)`\n## Behavior\n### `f(x: int) -> int`\n- Given `x >= 0`\n- When `x > 0`, returns `result > 0`\n- Returns `result >= 0`\n" | STATUS_OK |
| "# a\n## Invariants\n- `bad`: `x >= 0`\n" | ERR_BAD_CONTRACT |
| "# a\n## Invariants\n## Invariants\n" | ERR_DUP_SECTION |
| "# a\n## Behavior\n### `step(s: S, e: E) -> R`\n#### State Machine\n```mermaid\nstateDiagram-v2\n  [*] --> A\n  A --> B : Go\n```\n| s | e | returns |\n| - | - | - |\n| A | Go | B |\n" | STATUS_OK |
| "# a\n## Functions\n### `f(x: int) -> int`\n" | ERR_BAD_SUBSECTION |
| "# a\n## Capabilities\n- Only: pure\n" | ERR_BAD_SUBSECTION |
| "# a\n## Budget\n- Fuel: <= 100\n" | ERR_BAD_SUBSECTION |
| "# a\n## Plates\n- `std`\n" | ERR_BAD_SUBSECTION |
| "# a\n## Consts\n- `X = 1`\n" | ERR_BAD_SUBSECTION |
| "# a\n## `f(x: int) -> int`\n" | ERR_BAD_SUBSECTION |
| "# a\n## Behavior\n### `f(x: int) -> int`\n#### Contracts\n" | ERR_BAD_SUBSECTION |
| "# a\n## Behavior\n### `f(x: int) -> int`\n#### Examples\n" | ERR_BAD_SUBSECTION |
| "# a\n## Behavior\n### `f(x: int) -> int`\n#### Property (5 runs, `x`: int(0..=5))\n" | ERR_BAD_SUBSECTION |
| "# a\n## Behavior\n### `f(s: S, e: E) -> R`\n#### FSM\n" | ERR_BAD_SUBSECTION |
| "# a\n## Behavior\n### `f(x: int) -> int`\n- Assumes `x >= 0`\n" | ERR_BAD_CONTRACT |
| "# a\n## Behavior\n### `f(x: int) -> int`\n- Guarantees `result >= 0`\n" | ERR_BAD_CONTRACT |
| "# a\n## App\n- Id: demo-app\n- Name: Demo App\n- Mode: tray\n- Window: 680x340\n" | STATUS_OK |
| "# a\n## App\n- Id: a\n## App\n- Id: b\n" | ERR_DUP_SECTION |
| "# a\n## Guidance\n- Prefer `ext/http/app::serve_app` over manual accept loops.\n```lisp\n(call app::serve_app host port 0 false h)\n```\n" | STATUS_OK |
| "# a\n## Guidance\n- One\n## Guidance\n- Two\n" | ERR_DUP_SECTION |
| "# a\n## Dependencies\n- `acme/math` (from: `oci://ghcr.io/acme/math:1.0.0`, allow: `pure`)\n" | STATUS_OK |
| "# a\n## Dependencies\n- `acme/math` (from: `https://example.com/math.tar.gz`, blake3: `0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef`, allow: `alloc`)\n" | STATUS_OK |
| "# a\n## Dependencies\n- `acme/math` (from: `ftp://bad.example/math.tar`)\n" | ERR_BAD_DEP |
| "# a\n## Wasm\n- `calc` <- `https://example.com/calc.wasm` (blake3: `0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef`, allow: `alloc`)\n" | STATUS_OK |
| "# a\n## Wasm\n- `calc` <- `oci://ghcr.io/acme/calc:1.0.0` (allow: `alloc`)\n" | STATUS_OK |
| "# a\n## Wasm\n- `calc` <- `wasm/calc.wasm` (allow: `lasers`)\n" | ERR_BAD_DEP |
| "# a\n## Behavior\n### `f(x: int) -> int`\n- Then `result >= 0`\n" | ERR_BAD_CONTRACT |
| "# a/tests/t\n## Tests\n### `ok() -> bool`\n" | STATUS_OK |
| "# a/tests/neg\n## Expect Failure\n- Stage: `proof`\n- Contains: `precondition`\n## Tests\n### `bad() -> int`\n" | STATUS_OK |
| "# a/tests/neg\n## Expect Failure\n- Stage: `bogus`\n## Tests\n### `bad() -> int`\n" | ERR_BAD_CONTRACT |
| "# a/tests/neg\n## Expect Failure\n- Bogus: `x`\n" | ERR_BAD_CONTRACT |
| "# a/tests/neg\n## Expect Failure\n## Expect Failure\n" | ERR_DUP_SECTION |
| "# api/orders\n## Routes\n- `GET /health` -> `health`\n- `POST /orders/:id/pay` -> `pay_order`\n## Behavior\n### `health() -> bytes`\n" | STATUS_OK |
| "# ext/htmx\n## Behavior\n### `hx_get(h: std/html/builder::HtmlBuilder, url: bytes) -> std/html/builder::HtmlBuilder`\n" | STATUS_OK |
| "# ext/htmx\n## Behavior\n### `hx_get(h: std/html/builder::bad, url: bytes) -> unit`\n" | ERR_BAD_EXPORT |
| "# api/bad\n## Routes\n- `BREW /coffee` -> `brew`\n" | ERR_BAD_CONTRACT |
| "# api/bad\n## Routes\n- `GET orders` -> `list`\n" | ERR_BAD_CONTRACT |
| "# api/bad\n## Routes\n## Routes\n" | ERR_DUP_SECTION |
| "# payments/gateway\n## Permissions\n- Only: alloc\n## Interface\n### `charge_order(id: bytes, cents: int) -> bool`\n- Given `cents > 0`\n" | STATUS_OK |
| "# payments/bad\n## Behavior\n### `a() -> int`\n## Interface\n### `b() -> int`\n" | ERR_DUP_SECTION |
| "# orders_api\n## Bindings\n- `payments/gateway` = `payments/stub_gateway`\n" | STATUS_OK |
| "# orders_api\n## Bindings\n- `payments/gateway`\n" | ERR_BAD_DEP |
| "# orders_api\n## Bindings\n## Bindings\n" | ERR_DUP_SECTION |
| "# orders_api/api\n## Behavior\n### `pay(id: bytes) -> bytes`\n#### Scenario: happy path\n- Given `db[\"k\"] = \"v\"`\n- When `pay(\"1\")`\n- Then `status == 200`\n" | STATUS_OK |
| "# bad/file\n## Behavior\n### `echo(s: bytes) -> bytes`\n#### Case: traversal\n- `s`: `@file(\"../secret.txt\")`\n" | ERR_BAD_CONTRACT |
| "# bad/abs\n## Behavior\n### `echo(s: bytes) -> bytes`\n| s | returns |\n| - | - |\n| @file(\"/etc/passwd\") | \"\" |\n" | ERR_BAD_CONTRACT |
| "# ok/file\n## Behavior\n### `echo(s: bytes) -> bytes`\n#### Case: relative\n- `s`: `@file(\"fixtures/input.txt\")`\n" | STATUS_OK |
| "# a\n## Constants\n- `LIM = 7`\n## Behavior\n### `f(x: int) -> bool`\n#### Fuzz (1 runs, `x`: int(7..=LIM))\n- `f(x)`\n" | STATUS_OK |
| "# a\n## Behavior\n### `f(x: int) -> bool`\n#### Fuzz (1 runs, `x`: int(6..=8))\n- `f(x)`\n" | ERR_BAD_FUZZ |
| "# a\n## Behavior\n### `f() -> int`\n#### Simulate (4 seeds)\n- `let v = f()`\n- `v >= 0`\n" | STATUS_OK |
| "# a\n## Behavior\n### `f() -> int`\n#### Simulate (4 seeds)\n- `let result = f()`\n- `result >= 0`\n" | ERR_BAD_SIMULATE |
| "# a\n## Behavior\n### `f() -> int`\n#### Simulate (4 seeds)\n- `let v = f()`\n- `let v = f()`\n- `v >= 0`\n" | ERR_BAD_SIMULATE |
| "# a\n## Behavior\n### `f() -> int`\n#### Simulate (4 seeds)\n- `let v = f()`\n- Given `clock = 0`\n- `v >= 0`\n" | ERR_BAD_SIMULATE |
| "# a\n## Behavior\n### `f() -> bool`\n#### Scenario: bad count\n- When `f()`\n- Then `http GET \"https://ex.test\" was called -1 times`\n" | ERR_BAD_CONTRACT |
| "# a\n## Behavior\n### `f() -> bool`\n#### Scenario: ok count\n- When `f()`\n- Then `http GET \"https://ex.test\" was called 1 times in last call`\n- Then `fails with \"unreachable\"`\n" | STATUS_OK |
| "# a\n## Behavior\n### `f() -> bool`\n#### Scenario: bad fault\n- When `f()`\n- Then `fails with`\n" | ERR_BAD_CONTRACT |
| "# a\n## Sequence: dup\n```mermaid\nsequenceDiagram\n  participant A as x/a\n  participant A as x/b\n  A->>A: f()\n  A-->>A: 0\n```\n" | ERR_BAD_MERMAID |
| "# app\n## Assets\n- `/static/` <- `assets/`\n" | STATUS_OK |
| "# app\n## Assets\n- `/static/` <- `../secrets`\n" | ERR_BAD_DEP |
| "# app\n## Assets\n- `static/` <- `assets/`\n" | ERR_BAD_DEP |
| "# app\n## Assets\n## Assets\n" | ERR_DUP_SECTION |
| "# app\n## Wasm\n- `sqlite` <- `wasm/sqlite3.wasm`\n" | STATUS_OK |
| "# app\n## Wasm\n- `sqlite` <- `wasm/sqlite3.wasm` (blake3: `0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef`)\n" | STATUS_OK |
| "# app\n## Wasm\n- `sqlite` <- `../evil.wasm`\n" | ERR_BAD_DEP |
| "# app\n## Wasm\n- `sqlite` <- `wasm/not_wasm.bin`\n" | ERR_BAD_DEP |
| "# app\n## Wasm\n- `1bad` <- `wasm/a.wasm`\n" | ERR_BAD_DEP |
| "# app\n## Wasm\n- `sqlite` <- `wasm/a.wasm` (blake3: `short`)\n" | ERR_BAD_DEP |
| "# app\n## Wasm\n## Wasm\n" | ERR_DUP_SECTION |
| "# app\n## Models\n### `CreateNote`\n- `title: string` (required, len: `3..=80`)\n" | STATUS_OK |
| "# app\n## Models\n### `1bad`\n" | ERR_BAD_SUBSECTION |
| "# app\n## Models\n## Models\n" | ERR_DUP_SECTION |

#### Case: valid minimal executable spec
- `src`:
```text
# math/inc
## Permissions
- Only: pure
## Behavior
### `inc(x: int) -> int`
- Returns `result == x + 1`
```
- `returns`: `STATUS_OK`

### `lint_spec_md(src: bytes, core_only: bool) -> buf`

Portable VerifiedMark linter entry point returning the 16-word diagnostic header (`out[0]` = status `0..=16`, `out[1]` = 1-based error line, `out[2..4]` = name span, `out[9]` = export count, `out[12]` = scenario count, `out[14]` = contract count). When `core_only` is `true`, rejects WebAssembly-profile-only sections (`## Dependencies`, `## Includes`, `## Entrypoint`, `## Routes`, `## Assets`, `## Wasm`), Wasm-only limits (`Profile`, `Wasm size`, `Memory`, `Fuel`), and self-hosting capabilities (`smt`, `wasm`).

- Returns `len(result) >= HEADER_LEN`

### `lint_spec_status(src: bytes, core_only: bool) -> int`

Portable VerifiedMark linter status helper returning `STATUS_OK` (`0`) on valid specs or an error code (`1..=16`), enforcing strict VerifiedMark Core v0.5 when `core_only == true` and the full WebAssembly Profile (`verifiedmark-wasm/0.5`) when `core_only == false`.

- Returns `result >= 0`

| src | core_only | returns |
| --- | --- | --- |
| "# Orders/RefundRules\n## Permissions\n- Only: `pure`\n## Limits\n- Overflow: checked\n## Behavior\n### `f(x: int) -> int`\n" | true | STATUS_OK |
| "# Shop/Api\n## Dependencies\n- `std` (allow: `alloc`)\n## Routes\n- `GET /health` -> `h`\n## Behavior\n### `h() -> bytes`\n" | false | STATUS_OK |
| "# Shop/Api\n## Dependencies\n- `std` (allow: `alloc`)\n" | true | ERR_BAD_SUBSECTION |
| "# Shop/Api\n## Routes\n- `GET /health` -> `h`\n" | true | ERR_BAD_SUBSECTION |
| "# Shop/Api\n## Assets\n- `/static/` <- `assets/`\n" | true | ERR_BAD_SUBSECTION |
| "# Shop/Api\n## Wasm\n- `mod` <- `wasm/mod.wasm`\n" | true | ERR_BAD_SUBSECTION |
| "# Shop/Api\n## Limits\n- Wasm size: <= 16 KB\n" | true | ERR_BAD_LIMIT |
| "# Shop/Api\n## Limits\n- Max file lines: <= 600\n" | true | ERR_BAD_LIMIT |
| "# Shop/Api\n## Limits\n- Overflow: bv\n" | true | STATUS_OK |
| "# Shop/Api\n## Permissions\n- Only: `alloc, smt`\n" | true | ERR_BAD_PERMISSION |
| "# Shop/Api\n## Permissions\n- Only: `proc`\n" | true | STATUS_OK |
| "# Invalid/Traversal\n## Behavior\n### `f(s: bytes) -> bytes`\n#### Case: bad\n- `s`: `@file(\"../secret.txt\")`\n" | true | ERR_BAD_CONTRACT |

### `spec_record_offset(idx: int) -> int`

Computes the word offset of record `idx` in the flat parsed spec buffer (`HEADER_LEN + idx * RECORD_STRIDE`).

- Given `idx >= 0`
- Returns `result == HEADER_LEN + idx * RECORD_STRIDE`

| idx | returns |
| --- | --- |
| 0 | 16 |
| 1 | 22 |
| 10 | 76 |

#### Fuzz (20 runs, `idx`: int(0..=500))
- `spec_record_offset(idx) == HEADER_LEN + idx * RECORD_STRIDE`

### `parse_byte_limit(src: bytes, start: int, end: int) -> int`

Parses a human-readable size or count limit (`"0 B"`, `"2 KB"`, `"1 MB"`, `"10,000"`) into an integer, or returns `-1` on invalid syntax.

- Given `0 <= start <= end <= len(src)`
- Returns `result >= -1`

| src | start | end | returns |
| --- | --- | --- | --- |
| "0 B" | 0 | 3 | 0 |
| "2 KB" | 0 | 4 | 2048 |
| "1 MB" | 0 | 4 | 1048576 |
| "10,000" | 0 | 6 | 10000 |
| "512 B" | 0 | 5 | 512 |
| "abc" | 0 | 3 | -1 |
