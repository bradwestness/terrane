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
cp "$ROOT/site/wasm-prove.js" "$OUT/"
cp "$ROOT/site/coi-serviceworker.js" "$OUT/"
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
"$BIN" emit "$ROOT/compiler/smt_vcgen.trn" -o "$OUT/wasm/smt_vcgen.wasm"
"$BIN" emit "$ROOT/compiler/wasm_emit.trn" -o "$OUT/wasm/wasm_emit.wasm"
"$BIN" emit "$ROOT/compiler/spec_parser.trn" -o "$OUT/wasm/spec_parser.wasm"
"$BIN" emit "$ROOT/compiler/plate_linker.trn" -o "$OUT/wasm/plate_linker.wasm"
"$BIN" emit "$ROOT/compiler/orchestrator.trn" -o "$OUT/wasm/orchestrator.wasm"
"$BIN" emit "$ROOT/examples/hello_world.trn" -o "$OUT/wasm/hello_world.wasm"
"$BIN" emit "$ROOT/examples/geometry.trn" -o "$OUT/wasm/geometry.wasm"
"$BIN" emit "$ROOT/examples/caesar_cipher.trn" -o "$OUT/wasm/caesar_cipher.wasm"
"$BIN" emit "$ROOT/examples/ring_math.trn" -o "$OUT/wasm/ring_math.wasm"
"$BIN" emit "$ROOT/examples/arena_sum.trn" -o "$OUT/wasm/arena_sum.wasm"
"$BIN" emit "$ROOT/examples/byte_scan.trn" -o "$OUT/wasm/byte_scan.wasm"
"$BIN" emit "$ROOT/examples/effect_logger.trn" -o "$OUT/wasm/effect_logger.wasm"
"$BIN" doc "$ROOT/specs" -o "$OUT/api"

# Generate live preset sources JSON directly from repository .trn files
python3 - "$ROOT" "$OUT/presets.json" <<'PY'
import json, pathlib, sys

root = pathlib.Path(sys.argv[1])
out_path = pathlib.Path(sys.argv[2])

presets = {
    "hello_world": {
        "label": "hello_world.trn (Hello World + UTF-8 console!)",
        "source": (root / "examples/hello_world.trn").read_text(encoding="utf-8"),
        "defaultFn": "greet",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "3",
    },
    "geometry": {
        "label": "geometry.trn (structs, memory.copy & memory.grow!)",
        "source": (root / "examples/geometry.trn").read_text(encoding="utf-8"),
        "defaultFn": "rect_right_edge",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "10, 5, 25, 12",
    },
    "caesar_cipher": {
        "label": "caesar_cipher.trn (UTF-8 Caesar/ROT13 cipher)",
        "source": (root / "examples/caesar_cipher.trn").read_text(encoding="utf-8"),
        "defaultFn": "shift_ascii",
        "mode": "bytes_i64",
        "defaultText": "Hello, Terrane! Compiled to Wasm live in your browser.",
        "defaultArgs": "13",
    },
    "byte_scan": {
        "label": "byte_scan.trn (ASCII uppercase + paren count)",
        "source": (root / "examples/byte_scan.trn").read_text(encoding="utf-8"),
        "defaultFn": "ascii_upper",
        "mode": "bytes",
        "defaultText": "Hello, Terrane! ; comments ignored",
        "defaultArgs": "",
    },
    "effect_logger": {
        "label": "effect_logger.trn (deterministic clock + rng + io)",
        "source": (root / "examples/effect_logger.trn").read_text(encoding="utf-8"),
        "defaultFn": "emit_sample",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "3",
    },
    "ring_math": {
        "label": "ring_math.trn (Z3-proved clamp_add)",
        "source": (root / "examples/ring_math.trn").read_text(encoding="utf-8"),
        "defaultFn": "clamp_add",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "7, 8, 10",
    },
    "arena_sum": {
        "label": "arena_sum.trn (linear-memory arena sum)",
        "source": (root / "examples/arena_sum.trn").read_text(encoding="utf-8"),
        "defaultFn": "fill_and_sum",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "100",
    },
    "sexpr_lexer": {
        "label": "sexpr_lexer.trn (self-compile the lexer!)",
        "source": (root / "compiler/sexpr_lexer.trn").read_text(encoding="utf-8"),
        "defaultFn": "pack_span",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "10, 4",
    },
    "buggy_proof": {
        "label": "buggy_proof.trn (caught live by Z3-in-Wasm!)",
        "source": "; Click 'Prove with Z3 (Wasm)' above to watch Z3 find live counterexamples (x=-1, b=0)!\n(module demo/buggy_proof\n  (fn bad_abs\n    (params (val x i64))\n    (eff)\n    (ens (ge result 0))\n    (ret i64)\n    (body (ret x)))\n\n  (fn unsafe_div\n    (params (val a i64) (val b i64))\n    (eff)\n    (ret i64)\n    (body (ret (div a b)))))\n",
        "defaultFn": "bad_abs",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "-5",
    },
    "capability_error": {
        "label": "capability_error.trn (caught live by ir_checker!)",
        "source": "; Try adding `alloc` to `(eff)` below and watch ir_checker.wasm clear the error!\n(module demo/escape\n  (fn sneaky_alloc\n    (params (val n i64))\n    (eff)\n    (ret i64)\n    (body\n      (let buf (alloc n))\n      (break)\n      (ret (hole ?todo)))))\n",
        "defaultFn": "",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "",
    },
    "syntax_error": {
        "label": "syntax_error.trn (caught live by sexpr_parser!)",
        "source": "; Try closing the paren! sexpr_parser.wasm catches unclosed lists with exact line:col\n(module broken\n  (fn demo\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body (ret (add x 1)))\n",
        "defaultFn": "",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "",
    },
}

out_path.write_text(json.dumps(presets, indent=2) + "\n", encoding="utf-8")
PY

echo "Assembled site-dist at $OUT:"
ls -lh "$OUT/wasm/"
