#!/usr/bin/env bash
# Assemble the static site + live Terrane-compiled .wasm modules into ./site-dist
# Powered by Terrane's own Slipform SSG (`ext/slipform`) + Tarmac (`views/*.html`) in `site/builder/`.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_RAW="${1:-$ROOT/site-dist}"
mkdir -p "$(dirname "$OUT_RAW")"
OUT="$(cd "$(dirname "$OUT_RAW")" && pwd)/$(basename "$OUT_RAW")"

rm -rf "$OUT"
mkdir -p "$OUT/wasm" "$OUT/assets" "$OUT/docs"

# Copy static site assets (excluding tests, builder source, and deno config)
cp "$ROOT/site/index.html" "$OUT/"
cp "$ROOT/site/pave.html" "$OUT/"
cp "$ROOT/site/weir.html" "$OUT/"
cp "$ROOT/site/videos.html" "$OUT/"
cp "$ROOT/site/styles.css" "$OUT/"
cp "$ROOT/site/docs.css" "$OUT/"
cp "$ROOT/site/wasm-host.js" "$OUT/"
cp "$ROOT/site/wasm-check.js" "$OUT/"
cp "$ROOT/site/wasm-prove.js" "$OUT/"
cp "$ROOT/site/wasm-spec.js" "$OUT/"
cp "$ROOT/site/wasm-syntax.js" "$OUT/"
cp "$ROOT/site/markdown-render.js" "$OUT/"
cp "$ROOT/site/wasm-runner.js" "$OUT/"
cp "$ROOT/site/coi-serviceworker.js" "$OUT/"
cp "$ROOT/site/playground-permalink.js" "$OUT/"
cp "$ROOT/site/playground.js" "$OUT/"
cp "$ROOT/site/robots.txt" "$OUT/"
cp "$ROOT/site/sitemap.xml" "$OUT/"
if [[ -d "$ROOT/assets" ]]; then
  cp -r "$ROOT/assets/"* "$OUT/assets/"
fi
echo "terrane.westness.cc" > "$OUT/CNAME"

# Bootstrap self-hosted terrane CLI if TERRANE_BIN is not provided, then emit every .wasm fresh from source
if [[ -n "${TERRANE_BIN:-}" && -x "${TERRANE_BIN}" ]]; then
  BIN="$TERRANE_BIN"
else
  BIN="$ROOT/.terrane/bootstrap/bin/terrane"
  if [[ ! -x "$BIN" ]]; then
    "$ROOT/scripts/bootstrap-stage0.sh" --out-dir "$ROOT/.terrane/bootstrap"
  fi
fi

"$BIN" emit "$ROOT/plates/compiler/.trn/sexpr_lexer.trn" -o "$OUT/wasm/sexpr_lexer.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/sexpr_parser.trn" -o "$OUT/wasm/sexpr_parser.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/ir_checker.trn" -o "$OUT/wasm/ir_checker.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/smt_vcgen" -o "$OUT/wasm/smt_vcgen.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/wasm_emit" -o "$OUT/wasm/wasm_emit.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/spec_parser.trn" -o "$OUT/wasm/spec_parser.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/plate_linker.trn" -o "$OUT/wasm/plate_linker.wasm"
"$BIN" emit "$ROOT/plates/compiler/.trn/orchestrator.trn" -o "$OUT/wasm/orchestrator.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/order_fsm.trn" -o "$OUT/wasm/order_fsm.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/async_hedged_fetch.trn" -o "$OUT/wasm/async_hedged_fetch.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/hello_world.trn" -o "$OUT/wasm/hello_world.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/geometry.trn" -o "$OUT/wasm/geometry.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/caesar_cipher.trn" -o "$OUT/wasm/caesar_cipher.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/ring_math.trn" -o "$OUT/wasm/ring_math.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/arena_sum.trn" -o "$OUT/wasm/arena_sum.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/byte_scan.trn" -o "$OUT/wasm/byte_scan.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/effect_logger.trn" -o "$OUT/wasm/effect_logger.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/transfer_guard.trn" -o "$OUT/wasm/transfer_guard.wasm"
"$BIN" emit "$ROOT/examples/snippets/.trn/billing_calc.trn" -o "$OUT/wasm/billing_calc.wasm"
(cd "$ROOT" && "$BIN" build site/client -o "$OUT/wasm/site_ui.wasm")
"$BIN" doc "$ROOT/plates" -o "$OUT/api" --logo "$ROOT/assets/icon.png"

# Build and run the pure-Terrane Slipform + Tarmac site generator (`site/builder` + `ext/slipform` + `views/*.html`)
# Renders all 45 docs/*.md guides, search-index.json, sitemap.xml docs URLs, static syntax highlighting, and presets.json.
mkdir -p "$ROOT/.terrane/cache"
SITE_BUILDER="$ROOT/.terrane/cache/site-builder"
(cd "$ROOT" && "$BIN" build site/builder --native -o "$SITE_BUILDER")

if [[ "$OUT" == "$ROOT/"* ]]; then
  OUT_REL="${OUT#"$ROOT/"}"
  (cd "$ROOT" && "$SITE_BUILDER" "$OUT_REL")
else
  STAGE_REL=".terrane/site-stage"
  rm -rf "$ROOT/$STAGE_REL"
  mkdir -p "$ROOT/$STAGE_REL/docs"
  cp "$OUT/index.html" "$OUT/pave.html" "$OUT/weir.html" "$OUT/sitemap.xml" "$ROOT/$STAGE_REL/"
  (cd "$ROOT" && "$SITE_BUILDER" "$STAGE_REL")
  cp -r "$ROOT/$STAGE_REL/docs" "$OUT/"
  cp "$ROOT/$STAGE_REL/index.html" "$ROOT/$STAGE_REL/pave.html" "$ROOT/$STAGE_REL/weir.html" \
     "$ROOT/$STAGE_REL/sitemap.xml" "$ROOT/$STAGE_REL/presets.json" "$ROOT/$STAGE_REL/terrane.boot.mjs" "$OUT/"
  rm -rf "$ROOT/$STAGE_REL"
fi

# Build BLAKE3-indexed plates/index.json and advisories/index.json for `terrane outdated/update/audit`
python3 "$ROOT/scripts/build-plate-indexes.py" "$ROOT" "$OUT" --bin "$BIN"

echo "Assembled site-dist at $OUT:"
ls -lh "$OUT/wasm/"
