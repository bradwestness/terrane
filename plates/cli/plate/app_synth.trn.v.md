# cli/plate/app_synth

Compile-time declarative application wiring compiler for Plates declaring `## Config`,
`## Services`, and `## Routes` in `_plate.trn.v.md`.
Validates typed configuration schemas (enforcing compile-time secret guardrails that forbid
hardcoded defaults on `secret` keys, validating `min..=max` integer bounds and default ranges,
and rejecting duplicate keys/services/routes) and synthesizes a verified virtual `<plate>/app`
module + `.trn.v.md` spec exporting:
- Typed `AppConfig` + layered `load_config` / `load_config_files` (with Z3-proved integer bounds)
- Automatic `zeroize_secrets` and redacted `config_summary_json`
- Host lifecycle & probes (`create_host_state`, `probe_response` for `/healthz` and `/readyz`)
- Static route matching (`match_route_id`, `route_count`)
- Ordered `AppServices` startup with rollback (`start_services`) and reverse-order teardown
  (`stop_services`) when `## Services` is declared

## Dependencies
- `std` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `manifest_has_app(mbuf: buf) -> bool`

Returns `true` iff parsed `_plate.trn.v.md` buffer `mbuf` declares at least one `## Config`
(`REC_CONFIG = 49`) or `## Services` (`REC_SERVICE = 50`) entry.

### `synthesize_app_spec(ns: bytes, mraw: bytes, mbuf: buf) -> bytes`

Validates `## Config`, `## Services`, and `## Routes` in `(mraw, mbuf)` and returns
`[0, spec_bytes...]` containing the canonical virtual `.trn.v.md` specification for `<ns>`, or
`[1, utf8_error...]` on compile-time validation error (e.g. hardcoded default on a `secret` key,
out-of-bounds integer default, unknown service config field, or duplicate key/service/route).

- Returns `len(result) >= 1`

### `synthesize_app_module(ns: bytes, plate_name: bytes, mraw: bytes, mbuf: buf) -> bytes`

Compiles `## Config`, `## Services`, and `## Routes` from `(mraw, mbuf)` into a verified Terrane
`.trn` module `<ns>` implementing `AppConfig`, `load_config_files`, `load_config`,
`zeroize_secrets`, `config_summary_json`, `create_host_state`, `probe_response`, `match_route_id`,
`route_count`, and (when `## Services` is present) `AppServices`, `start_services`, and
`stop_services`. Returns `[0, module_bytes...]` on success or `[1, utf8_error...]` on error.

- Returns `len(result) >= 1`

### `app_synth_export_list(mraw: bytes, mbuf: buf) -> bytes`

Returns the NUL-delimited list of exported function names synthesized for `<plate>/app`
(`load_config_files\0load_config\0...`, plus `start_services\0stop_services\0` when `## Services`
is declared).
