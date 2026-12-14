# compiler/plate_linker

Stage 3B self-hosted component: monotonic `_policy.trnspec.md` ceiling composition,
module capability-boundary verification, Plate include cycle detection, and
capability-attenuated call-graph tree-shaking, proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Constants
- `CAP_NONE_ONLY = 1921`
- `CAP_ALLOC_ONLY = 1795`
- `CAP_ALLOC_RNG_ONLY = 787`
- `STATUS_OK = 0`
- `ERR_CAP_ATTENUATION = 1`
- `ERR_INVALID_EDGE = 2`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 128 KB
- Fuel: <= 10,000

## `check_module_caps(cap_flags: int, module_eff_mask: int) -> int`
- Given `cap_flags >= 0`
- Given `0 <= module_eff_mask <= 63`
- Returns `0 <= result <= 63`

### Examples
| cap_flags | module_eff_mask | returns |
| --- | --- | --- |
| 0 | 15 | 0 |
| CAP_NONE_ONLY | 0 | 0 |
| CAP_NONE_ONLY | 1 | 1 |
| CAP_ALLOC_ONLY | 1 | 0 |
| CAP_ALLOC_ONLY | 3 | 2 |
| CAP_ALLOC_RNG_ONLY | 9 | 0 |
| CAP_ALLOC_RNG_ONLY | 11 | 2 |

## `apply_policy_ceiling(policy_hdr: buf, child_hdr: buf) -> buf`
- Given `len(policy_hdr) >= 16`
- Given `len(child_hdr) >= 16`
- Returns `len(result) == 8`

### Examples
| policy_hdr | child_hdr | returns |
| --- | --- | --- |
| [0, 0, 0, 0, CAP_ALLOC_ONLY, 4096, 65536, 10000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, CAP_NONE_ONLY, 2048, 0, 5000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, CAP_NONE_ONLY, 2048, 0, 5000, 0, 0] |
| [0, 0, 0, 0, CAP_ALLOC_ONLY, 2048, 65536, 5000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, CAP_ALLOC_RNG_ONLY, 8192, 131072, 20000, 0, 0, 0, 0, 0, 0, 0, 0] | [29, 4, CAP_ALLOC_ONLY, 2048, 65536, 5000, 8, 7] |

## `detect_plate_cycle(node_count: int, edges: buf) -> int`
- Given `0 <= node_count <= 256`
- Returns `0 <= result <= 1`

### Examples
| node_count | edges | returns |
| --- | --- | --- |
| 0 | [] | 0 |
| 3 | [0, 1, 1, 2] | 0 |
| 4 | [0, 1, 0, 2, 1, 3, 2, 3] | 0 |
| 2 | [0, 1, 1, 0] | 1 |
| 3 | [0, 1, 1, 2, 2, 0] | 1 |
| 2 | [1, 1] | 1 |

## `tree_shake_graph(fn_count: int, local_count: int, fn_effs: buf, edges: buf) -> buf`
- Given `0 <= local_count <= fn_count`
- Given `fn_count <= 256`
- Given `len(fn_effs) >= fn_count`
- Returns `len(result) == 4 + fn_count * 2`

### Examples
| fn_count | local_count | fn_effs | edges | returns |
| --- | --- | --- | --- | --- |
| 4 | 1 | [0, 0, 1, 0] | [0, 1, 0, 2, 3, -1] | [STATUS_OK, 1, -1, 0, 1, 1, 0, 0, 63, 0, 63, 63] |
| 3 | 1 | [0, 0, 1] | [0, 1, 0, 1, 2, -1] | [ERR_CAP_ATTENUATION, 2, 2, 1, 1, 1, 1, 63, 0, 0] |
| 3 | 1 | [1, 0, 1] | [0, 1, 1, 1, 2, -1] | [STATUS_OK, 2, -1, 0, 1, 1, 1, 63, 1, 1] |
