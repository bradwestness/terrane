# Human Spec Format (`.trnspec`)

In Terrane, humans do not review parenthesized `.trn` implementation bodies. Instead, humans author and audit concise, Rust/WIT-inspired `.trnspec` boundary files verified mechanically by `terrane verify`.

## Example

```rust
spec arena_sum v1 {
  capabilities {
    allow: [alloc]
    deny:  [io, clock, rng]
  }

  export fn fill_and_sum(n: i64) -> i64
    requires 0 <= n && n <= 1024
    ensures  result >= 0

  budget {
    max_wasm_bytes:  1024
    max_arena_bytes: 8192
    max_fuel:        60_000
  }

  scenarios {
    assert fill_and_sum(0)  == 0
    assert fill_and_sum(10) == 55

    property(seeds: 25) forall n in 0..=1024 {
      fill_and_sum(n) == n * (n + 1) / 2
    }
  }
}
```

## Verification Gates (`terrane verify`)

1. **Static Check (`check`):** Verifies types, ownership modes, effects, and ensures zero unresolved typed holes remain.
2. **Capability Boundary (`capabilities`):** Every function in the module must obey both `allow` (allowlist) and `deny` (denylist). Conflicting specs (`allow ∩ deny ≠ ∅`) are rejected.
3. **Export Signatures & Anti-Cheat Contract Overlay (`exports` + `proof`):**
   - Checks that every `export fn` exists with matching arity, parameter types, and return type (mapping spec parameter names to implementation parameter names cleanly).
   - **Anti-cheat enforcement:** Overlays the spec's authoritative `requires` and `ensures` onto the exported functions before invoking **Z3**—preventing an agent from cheating by weakening its own postconditions or sneaking stronger preconditions into the `.trn` file.
4. **Wasm Size Budget (`budget`):** Emits and validates `.wasm`, enforcing `max_wasm_bytes`.
5. **Deterministic Scenarios, Seeded Properties & Resource Budgets (`scenario` + `budget`):**
   - Executes every `assert fn(args...) == expected` in Wasmtime.
   - Samples every `property(seeds: K) forall x in lo..=hi { ... }` deterministically (always testing both endpoints `lo` and `hi` plus `K` xorshift64* samples).
   - Enforces `max_fuel` and `max_arena_bytes` on every invocation and reports peak metrics.

## Exporting `.wit`

Run `terrane wit <spec.trnspec>` to emit a standard WebAssembly Component Model `.wit` world matching the spec's allowed capabilities and exported functions.
