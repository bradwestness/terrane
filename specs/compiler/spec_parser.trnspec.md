# compiler/spec_parser

Stage 3A self-hosted component: parses Executable Markdown (`.trnspec.md`) specifications
(including `_policy.trnspec.md` and `_plate.trnspec.md` manifests) directly from UTF-8 bytes
into a flat linear-memory AST buffer with zero-copy source spans, proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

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
- `ERR_BAD_MERMAID = 12`

## Limits
- Wasm size: <= 24 KB
- Memory: <= 256 KB
- Fuel: <= 10,000

## `parse_spec_md(src: bytes) -> buf`
- Returns `len(result) >= HEADER_LEN`

## `spec_status(src: bytes) -> int`
- Returns `result >= 0`

### Examples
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
| "# a\n## Limits\n- Frobs: <= 5\n" | ERR_BAD_LIMIT |
| "# a\n### Examples\n" | ERR_BAD_SUBSECTION |
| "# a\n## Topology\n```mermaid\nflowchart LR\n  a -->|none| b\n```\n" | STATUS_OK |
| "# a\n## Sequence: demo\n```mermaid\nsequenceDiagram\n  C->>S: f()\n  S-->>C: 0\n```\n" | STATUS_OK |

### Case: valid minimal executable spec
- `src`:
```text
# math/inc
## Permissions
- Only: none
## `inc(x: int) -> int`
- Returns `result == x + 1`
```
- `returns`: `STATUS_OK`

## `spec_record_offset(idx: int) -> int`
- Given `idx >= 0`
- Returns `result == HEADER_LEN + idx * RECORD_STRIDE`

### Examples
| idx | returns |
| --- | --- |
| 0 | 16 |
| 1 | 22 |
| 10 | 76 |

### Fuzz (20 runs, `idx` in `0..=500`)
- `spec_record_offset(idx)` == `HEADER_LEN + idx * RECORD_STRIDE`

## `parse_byte_limit(src: bytes, start: int, end: int) -> int`
- Given `0 <= start <= end <= len(src)`
- Returns `result >= -1`

### Examples
| src | start | end | returns |
| --- | --- | --- | --- |
| "0 B" | 0 | 3 | 0 |
| "2 KB" | 0 | 4 | 2048 |
| "1 MB" | 0 | 4 | 1048576 |
| "10,000" | 0 | 6 | 10000 |
| "512 B" | 0 | 5 | 512 |
| "abc" | 0 | 3 | -1 |
