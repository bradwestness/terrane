# cli/plate/dag

Pure, deterministic multi-Plate dependency wave scheduler and `_plate.trn.v.md` manifest metadata
extractor for parallel multi-core `terrane build --all` builds.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 1 MB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `plan_plate_waves(n: int, edges_u: buf, edges_v: buf, edge_count: int, out_waves: buf) -> int`

Computes Kahn's topological wave assignment for `n` Plates (`0 <= n <= 256`) and `edge_count` directed
dependency edges (`edges_u[k]` depends on `edges_v[k]`, meaning `edges_v[k]` must complete in a
strictly earlier wave than `edges_u[k]`). Writes each Plate's 0-based wave index to `out_waves[i]`
and returns the total number of waves (`0..=n`), or `-1` if the dependency graph contains a cycle.

- Given `0 <= n <= 256 and 0 <= edge_count <= 4096 and len(edges_u) >= edge_count and len(edges_v) >= edge_count and len(out_waves) >= n`
- Returns `result == -1 or (0 <= result <= n)`

#### Case: empty graph
- `n`: `0`
- `edges_u`: `[]`
- `edges_v`: `[]`
- `edge_count`: `0`
- `out_waves`: `[]`
- returns: `0`

#### Case: independent plates collapse to one wave
- `n`: `3`
- `edges_u`: `[]`
- `edges_v`: `[]`
- `edge_count`: `0`
- `out_waves`: `[0, 0, 0]`
- returns: `1`
- `after out_waves`: `[0, 0, 0]`

#### Case: linear dependency chain
- `n`: `3`
- `edges_u`: `[1, 2]`
- `edges_v`: `[0, 1]`
- `edge_count`: `2`
- `out_waves`: `[0, 0, 0]`
- returns: `3`
- `after out_waves`: `[0, 1, 2]`

#### Case: diamond dependency graph runs middle plates in parallel wave
- `n`: `4`
- `edges_u`: `[1, 2, 3, 3]`
- `edges_v`: `[0, 0, 1, 2]`
- `edge_count`: `4`
- `out_waves`: `[0, 0, 0, 0]`
- returns: `3`
- `after out_waves`: `[0, 1, 1, 2]`

#### Case: dependency cycle fails closed
- `n`: `2`
- `edges_u`: `[0, 1]`
- `edges_v`: `[1, 0]`
- `edge_count`: `2`
- `out_waves`: `[0, 0]`
- returns: `-1`
- `after out_waves`: `[-1, -1]`

### `manifest_is_executable(manifest_md: bytes) -> bool`

Returns `true` if a `_plate.trn.v.md` manifest declares an executable `## Entrypoint` or declarative
`## Routes` section.

| manifest_md | returns |
| --- | --- |
| "# app\n\n## Entrypoint\n- `app/main::main`\n" | true |
| "# api\n\n## Routes\n- `GET /health` -> `api/main::health`\n" | true |
| "# lib\n\n## Permissions\n- Only: `pure`\n" | false |

### `parse_manifest_deps(manifest_md: bytes) -> bytes`

Extracts backtick-quoted Plate dependency names from the `## Dependencies` section of a
`_plate.trn.v.md` manifest as a `\n`-delimited byte string.

- Given `len(manifest_md) <= 131072`
- Returns `len(result) <= len(manifest_md) + 1`

| manifest_md | returns |
| --- | --- |
| "# app\n\n## Dependencies\n- `std` (allow: `alloc`)\n- `tools/common` (allow: `alloc, fs`)\n\n## Limits\n" | "std\ntools/common\n" |
| "# pure\n\n## Permissions\n- Only: `pure`\n" | "" |
