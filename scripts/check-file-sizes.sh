#!/usr/bin/env bash
# Zero-Rust hygiene & LOC budget gate.
# Terrane is 100% self-hosted in `.trn` Plates (0 LOC Rust); `plates/` size,
# complexity, and Wasm/Memory/Fuel budgets are enforced natively by `terrane verify`.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUST_BUDGET_FILE="$ROOT_DIR/scripts/rust-loc-budget.txt"

rust_budget=0
if [[ -f "$RUST_BUDGET_FILE" ]]; then
  rust_budget="$(awk '/^[[:space:]]*(#|$)/ { next } { print $1; exit }' "$RUST_BUDGET_FILE")"
  if [[ ! "$rust_budget" =~ ^[0-9]+$ ]]; then
    echo "ERROR: invalid budget in $RUST_BUDGET_FILE (got: '$rust_budget')." >&2
    exit 2
  fi
fi

rust_files=0
total_rust_lines=0
while IFS= read -r -d '' file; do
  lines="$(awk 'END { print NR }' < "$file")"
  rust_files=$((rust_files + 1))
  total_rust_lines=$((total_rust_lines + lines))
done < <(find "$ROOT_DIR" \
  \( -path "$ROOT_DIR/.git" -o -path "$ROOT_DIR/.terrane" -o -path "$ROOT_DIR/target" -o -path "$ROOT_DIR/site-dist" -o -path "$ROOT_DIR/_verifiedmark" \) -prune \
  -o -type f -name '*.rs' -print0)

if (( total_rust_lines > rust_budget )); then
  echo "FAIL  Rust LOC budget exceeded: ${total_rust_lines} > ${rust_budget} lines (${rust_files} .rs file(s))." >&2
  echo "Terrane is 100% zero-Rust — write all compiler, CLI, and tooling logic in verified .trn Plates." >&2
  exit 1
fi

echo "Zero-Rust hygiene gate passed (0 Rust files required; Rust LOC ${total_rust_lines}/${rust_budget})."
