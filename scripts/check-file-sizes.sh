#!/usr/bin/env bash
# Self-hosted repository hygiene gate.
# All Terrane compiler, native backend, verifier, CLI, and MCP logic lives in
# verified `.trn` Plates whose complexity and Wasm/Memory/Fuel budgets are
# enforced natively by `terrane verify`.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

stray_files=0
while IFS= read -r -d '' file; do
  echo "FAIL  unexpected non-self-hosted source file: ${file#"$ROOT_DIR/"}" >&2
  stray_files=$((stray_files + 1))
done < <(find "$ROOT_DIR" \
  \( -path "$ROOT_DIR/.git" -o -path "$ROOT_DIR/.terrane" -o -path "$ROOT_DIR/target" -o -path "$ROOT_DIR/site-dist" -o -path "$ROOT_DIR/_verifiedmark" \) -prune \
  -o -type f \( -name '*.rs' -o -name 'Cargo.toml' \) -print0)

if (( stray_files > 0 )); then
  echo "Self-hosted hygiene gate failed: found ${stray_files} disallowed host-compiler source file(s)." >&2
  exit 1
fi

echo "Self-hosted hygiene gate passed (100% Terrane Plates)."
