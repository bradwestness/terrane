#!/usr/bin/env bash
# Assemble the static site + live Terrane-compiled .wasm modules into ./site-dist
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$ROOT/site-dist}"
PROFILE="${TERRANE_SITE_PROFILE:-release}"

rm -rf "$OUT"
mkdir -p "$OUT/wasm" "$OUT/assets"

# Copy static site assets (excluding tests and deno config)
cp "$ROOT/site/index.html" "$OUT/"
cp "$ROOT/site/styles.css" "$OUT/"
cp "$ROOT/site/wasm-host.js" "$OUT/"
cp "$ROOT/site/wasm-check.js" "$OUT/"
cp "$ROOT/site/playground.js" "$OUT/"
cp "$ROOT/site/robots.txt" "$OUT/"
cp "$ROOT/site/sitemap.xml" "$OUT/"
if [[ -d "$ROOT/assets" ]]; then
  cp -r "$ROOT/assets/"* "$OUT/assets/"
fi
echo "terrane.westness.cc" > "$OUT/CNAME"

# Build terrane CLI once, then emit every .wasm component fresh from source
CARGO_FLAGS=()
BIN="$ROOT/target/debug/terrane"
if [[ "$PROFILE" == "release" ]]; then
  CARGO_FLAGS+=(--release)
  BIN="$ROOT/target/release/terrane"
fi

cargo build --manifest-path "$ROOT/Cargo.toml" -p terrane-cli "${CARGO_FLAGS[@]}"

"$BIN" emit "$ROOT/compiler/sexpr_lexer.trn" -o "$OUT/wasm/sexpr_lexer.wasm"
"$BIN" emit "$ROOT/compiler/sexpr_parser.trn" -o "$OUT/wasm/sexpr_parser.wasm"
"$BIN" emit "$ROOT/compiler/ir_checker.trn" -o "$OUT/wasm/ir_checker.wasm"
"$BIN" emit "$ROOT/examples/ring_math.trn" -o "$OUT/wasm/ring_math.wasm"
"$BIN" emit "$ROOT/examples/arena_sum.trn" -o "$OUT/wasm/arena_sum.wasm"
"$BIN" emit "$ROOT/examples/byte_scan.trn" -o "$OUT/wasm/byte_scan.wasm"
"$BIN" emit "$ROOT/examples/effect_logger.trn" -o "$OUT/wasm/effect_logger.wasm"

# Generate live preset sources JSON directly from repository .trn files
python3 - "$ROOT" "$OUT/presets.json" <<'PY'
import json, pathlib, sys

root = pathlib.Path(sys.argv[1])
out_path = pathlib.Path(sys.argv[2])

presets = {
    "ring_math": {
        "label": "ring_math.trn",
        "source": (root / "examples/ring_math.trn").read_text(encoding="utf-8"),
    },
    "arena_sum": {
        "label": "arena_sum.trn",
        "source": (root / "examples/arena_sum.trn").read_text(encoding="utf-8"),
    },
    "byte_scan": {
        "label": "byte_scan.trn",
        "source": (root / "examples/byte_scan.trn").read_text(encoding="utf-8"),
    },
    "sexpr_lexer": {
        "label": "sexpr_lexer.trn (self-check!)",
        "source": (root / "compiler/sexpr_lexer.trn").read_text(encoding="utf-8"),
    },
    "capability_error": {
        "label": "capability_error.trn (caught live!)",
        "source": "; Try adding `alloc` to `(eff)` below and watch ir_checker.wasm clear the diagnostic!\n(module demo/escape\n  (fn sneaky_alloc\n    (params (val n i64))\n    (eff)\n    (ret i64)\n    (body\n      (let buf (alloc n))\n      (break)\n      (ret (hole ?todo)))))\n",
    },
    "syntax_error": {
        "label": "syntax_error.trn",
        "source": "; Try editing this! sexpr_parser.wasm catches unclosed lists with exact line:col\n(module broken\n  (fn demo\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body (ret (add x 1)))\n",
    },
}

out_path.write_text(json.dumps(presets, indent=2) + "\n", encoding="utf-8")
PY

echo "Assembled site-dist at $OUT:"
ls -lh "$OUT/wasm/"
