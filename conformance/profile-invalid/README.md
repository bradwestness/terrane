# Terrane Wasm-Profile Must-Reject Conformance Corpus

Every subdirectory under `conformance/profile-invalid/` is a self-contained Terrane Plate (`_plate.trn.v.md`, `main.trn.v.md`, `.trn/main.trn`) representing a soundness hole, fail-closed bypass, or resource-budget violation that **`terrane verify` MUST reject** (non-zero exit code).

This corpus locks closed every verification soundness finding from the 2026-12-22 adversarial audit (Phases 1B–2C) and runs unconditionally in CI and `scripts/test-native-cli.py`.

## Fixtures

| Fixture | Failure Class | Expected Rejection |
|---|---|---|
| `01_do_pure_sandbox_bypass` | Multi-form `(do ...)` capability bypass (`Only: pure` writing a file) | Static/capability check failure |
| `02_do_contract_bypass` | Multi-form `(do ...)` postcondition bypass (mutating in 2nd child) | SMT proof failure |
| `03_rem_neg_oob` | Hardware truncating `rem` vs Euclidean `mod` OOB write | SMT proof failure |
| `04_shift_oob_64` | `(shl 1 64)` Wasm/hardware mod-64 shift semantics | SMT proof failure |
| `05_let_buf_alias` | Linear buffer aliasing via `(let b2 b)` | Static check failure (`E0201`) |
| `06_struct_field_alias` | Mutable struct-field aliasing via `(let j (get c inner))` | Static check failure (`E0201`/`E0204`) |
| `07_arena_struct_escape` | Storing arena-allocated buffer into outer struct inside `arena_scope` | Static check failure (`E0205`) |
| `08_uaf_via_helper` | Use-after-free via helper calling `mem.free_buf` | Static check failure (`E0201`/`E0202`) |
| `09_closure_mut_capture` | Closure mutating captured state without caller havoc | Static/SMT failure |
| `10_loop_nested_mut_call` | Mutating call nested inside loop expression | SMT proof failure |
| `11_thread_data_race` | `thread.spawn` sharing a `mut` buffer across threads | Static check failure (`E0204`) |
| `12_thread_wrong_arg_type` | `thread.spawn` passing mismatched argument type to worker | Static check failure (`E0102`) |
| `13_non_term_recursion` | Direct non-terminating recursion proving contradiction (VerifiedMark §6.4) | Static/SMT failure (`E0401`) |
| `14_mutual_recursion_unbounded` | Mutually recursive cycle without termination measure | Static/SMT failure (`E0401`) |
| `15_closure_recursion_unbounded` | Closure-mediated recursion without termination measure | Static/SMT failure |
| `16_skipped_example_mismatch` | Wrong example row in a module that also defines `(fn main ...)` | Scenario failure (never skipped) |
| `17_budget_memory_exceeded` | Allocation exceeding declared `Memory: <= 1 KB` ceiling | Memory budget failure |
| `18_budget_fuel_exceeded` | Loop exceeding declared `Fuel: <= 10` ceiling | Fuel budget failure |
| `19_unhandled_form_reject` | Unknown/unhandled S-expression form in function body | Static check failure |

## Running Locally

```bash
for spec in conformance/profile-invalid/*/main.trn.v.md; do
  if .terrane/bootstrap/bin/terrane verify "$spec" --no-cache >/dev/null 2>&1; then
    echo "UNEXPECTED PASS: $spec" >&2
    exit 1
  else
    echo "REJECTED (ok): $spec"
  fi
done
```
