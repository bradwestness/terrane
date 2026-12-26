# cli/init/pave_oracle

Pure MCP oracle helpers for **Pave Architect** (`terrane_pave_plan` and `terrane_pave_audit`).
Computes least-privilege `## Permissions` ceilings, `## Dependencies`, middleware ordering,
recommended routes, secret-file env conventions, and `terrane gen` workflows from interview
answers, and audits existing Pave `--web`/`--pave`/`--api` projects on disk for permission
hygiene, CSRF/auth coverage, ops endpoints, secret safety, and `ext/pave/testing` coverage.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Behavior

### `pave_plan_json(args_json: bytes) -> bytes`

Produces a deterministic RFC 8259 JSON architecture blueprint for a Pave web or API application
from JSON interview parameters (`mode`, `db`, `auth`, `cache`, `realtime`, `otel`, `cel_authz`,
`browser_wasm`).

- Given `len(args_json) <= 65536`
- Returns `len(result) >= 2`

### `pave_audit_project_json(root: bytes) -> bytes`

Audits a Pave project directory on disk (`_plate.trn.v.md`, `main.trn.v.md`, `.trn/main.trn`,
`views/`, `assets/`, `tests/app_suite.trn.v.md`) and returns a structured RFC 8259 JSON report
with `ok`, `mode`, `checks_passed`, and actionable `findings` (`severity`, `code`, `message`,
`fix_hint`).

- Given `len(root) <= 512`
- Returns `len(result) >= 2`
