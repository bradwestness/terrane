# tools/terrane_verify/opt_tv

Alive2-style Z3 bitvector (`QF_BV`, 64-bit two's-complement) translation validation for
`compiler/ir_opt` and Terrane's shared `x64_isa`/`a64_isa` native lowering identities.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `build_lowering_identities_smt() -> bytes`

Builds a self-contained `;@@QUERY ...` SMT-LIB2 (`QF_BV`) bundle verifying Terrane's shared
`x64_isa`/`a64_isa` lowering identities (De Morgan branch fusion, comparison negation fusion,
power-of-two multiply-to-shift strength reduction across `k in 1..62`, shift-amount `& 63`
masking, algebraic identities, and `select` branch equivalence).

- Returns `len(result) > 0`

### `build_pair_tv_smt(pre_src: bytes, post_src: bytes, fn_filter: bytes) -> bytes`

Parses pre-optimization module `pre_src` and post-optimization module `post_src` and emits a
`;@@TV_STATS <eligible> <skipped>\n` header followed by `;@@QUERY <fn>|opt_tv|0:0|\n` `QF_BV`
64-bit equivalence obligations for every eligible pure non-recursive scalar function present
in both modules (optionally filtered by `fn_filter`). Supports constants, algebraic/bitwise/shift
ops, comparisons, `if`/`elif`/`else`, `switch`/`case`/`default`, `let`/`let_mut`/`set`, `select`,
multi-level pure leaf `call` inlining, local scalar value structs (`new`/`get`/`set_field` for
SRA validation), `(req ...)` assumptions, and `(lemma ...)` ghost erasure.

- Given `len(pre_src) <= 4194303 and len(post_src) <= 4194303 and len(fn_filter) <= 256`
- Returns `len(result) > 0`

| pre_src | post_src | fn_filter | returns |
| --- | --- | --- | --- |
| "(module m (fn id (params (val x i64)) (eff) (ret i64) (body (ret (add x 0)))))" | "(module m (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))" | "" | ";@@TV_STATS 1 0\n;@@QUERY id|opt_tv|0:0|\n(set-logic QF_BV)\n(declare-const _p0 (_ BitVec 64))\n(declare-const _v0 (_ BitVec 64))\n(assert (= _v0 (_ bv0 64)))\n(declare-const _v1 (_ BitVec 64))\n(assert (= _v1 (bvadd _p0 _v0)))\n(declare-const _v2 (_ BitVec 64))\n(assert (= _v2 _v1))\n(declare-const _b3 Bool)\n(assert (= _b3 true))\n(declare-const _v4 (_ BitVec 64))\n(assert (= _v4 _p0))\n(declare-const _b5 Bool)\n(assert (= _b5 true))\n(assert (not (= _v2 _v4)))\n(check-sat)\n" |
