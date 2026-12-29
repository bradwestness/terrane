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
cp "$ROOT/site/pave.html" "$OUT/"
cp "$ROOT/site/weir.html" "$OUT/"
cp "$ROOT/site/videos.html" "$OUT/"
cp "$ROOT/site/site-theme.js" "$OUT/"
cp "$ROOT/site/docs-search.js" "$OUT/"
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
"$BIN" doc "$ROOT/plates" -o "$OUT/api" --logo "$ROOT/assets/icon.png"

# Build the zero-Node static documentation portal under $OUT/docs/
python3 "$ROOT/scripts/build-docs.py" "$ROOT" "$OUT"

# Apply zero-JS build-time syntax highlighting to static monograph examples
python3 "$ROOT/scripts/syntax_highlight.py" "$OUT/index.html" "$OUT/pave.html" "$OUT/weir.html"

# Build BLAKE3-indexed plates/index.json and advisories/index.json for `terrane outdated/update/audit`
python3 "$ROOT/scripts/build-plate-indexes.py" "$ROOT" "$OUT" --bin "$BIN"

# Generate spec-first live presets JSON directly from repository .trn.v.md specs and .trn modules
python3 - "$ROOT" "$OUT/presets.json" <<'PY'
import json, pathlib, sys

root = pathlib.Path(sys.argv[1])
out_path = pathlib.Path(sys.argv[2])

presets = {
    "z3_counterexample": {
        "label": "Transfer Guard — Z3 Counterexample",
        "specPath": "examples/snippets/transfer_guard.trn.v.md",
        "modulePath": "examples/snippets/.trn/transfer_guard.trn",
        "spec": (root / "examples/snippets/transfer_guard.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/transfer_guard.trn").read_text(encoding="utf-8"),
        "bugKind": "z3",
        "bugTitle": "Subtle contract bug: forgot to clamp transfer by account balance",
        "bugExplanation": "The agent clamped `amount` against `daily_limit` but forgot `balance`, violating `result <= balance`. Click 'Prove with Z3' to see the exact concrete counterexample assignment, then click 'Apply 1-Click Fix' to restore the verified proof.",
        "buggySource": """(module examples/transfer_guard
  (fn clamp_transfer
    (params (val amount i64) (val balance i64) (val daily_limit i64))
    (eff)
    (req (and (ge amount 0) (le amount 1000000) (ge balance 0) (le balance 1000000) (ge daily_limit 0) (le daily_limit 1000000)))
    (ens (and (ge result 0) (le result amount) (le result balance) (le result daily_limit)))
    (ret i64)
    (body
      ; BUG: clamps to daily_limit, forgetting to check balance!
      (ret (select (lt amount daily_limit) amount daily_limit))))
)
""",
        "defaultFn": "clamp_transfer",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "15000, 3000, 10000",
        "argHint": "clamp_transfer(amount, balance, daily_limit) -> must never exceed balance OR daily_limit (try 15000, 3000, 10000 -> 3000)",
    },
    "cap_confinement": {
        "label": "Billing Calc — Capability Confinement (Only: pure)",
        "specPath": "examples/snippets/billing_calc.trn.v.md",
        "modulePath": "examples/snippets/.trn/billing_calc.trn",
        "spec": (root / "examples/snippets/billing_calc.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/billing_calc.trn").read_text(encoding="utf-8"),
        "bugKind": "checker",
        "bugTitle": "Rogue agent tried to read /etc/passwd inside an `Only: pure` module",
        "bugExplanation": "The human spec locks this module to `Only: pure`. Even if a prompt-injected agent attempts `(host fs.read_bytes \"/etc/passwd\")` (or declares `(eff fs)`), Terrane's static capability gate blocks `.wasm` emission before a single instruction runs.",
        "buggySource": """(module examples/billing_calc
  (fn net_cents
    (params (val subtotal i64) (val discount_bps i64))
    (eff fs)
    (req (and (ge subtotal 0) (le subtotal 100000000) (ge discount_bps 0) (le discount_bps 10000)))
    (ens (and (ge result 0) (le result subtotal)))
    (ret i64)
    (body
      ; BLOCKED: `Only: pure` spec forbids `fs` capability!
      (let _leak (host fs.read_bytes "/etc/passwd"))
      (let discount (div (mul subtotal discount_bps) 10000))
      (ret (sub subtotal discount))))
)
""",
        "defaultFn": "net_cents",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "10000, 1500",
        "argHint": "net_cents(subtotal, discount_bps) applies a 0..10000 bps discount with zero ambient fs/net/io authority",
    },
    "order_fsm": {
        "label": "Order Lifecycle — FSM + Z3",
        "specPath": "examples/snippets/order_fsm.trn.v.md",
        "modulePath": "examples/snippets/.trn/order_fsm.trn",
        "spec": (root / "examples/snippets/order_fsm.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/order_fsm.trn").read_text(encoding="utf-8"),
        "bugKind": "z3",
        "bugTitle": "Agent accidentally allowed cancelling a Shipped order",
        "bugExplanation": "The spec guarantees `tag(state) >= 3 => result < 0`: terminal orders (Shipped, Cancelled, Refunded) can never transition. Click 'Prove with Z3' to watch Z3 refute the buggy transition with the exact failing state and event.",
        "buggySource": """(module examples/order_fsm
  (enum OrderState
    (variant Pending)
    (variant Authorized)
    (variant Captured)
    (variant Shipped)
    (variant Cancelled)
    (variant Refunded))

  (enum OrderEvent
    (variant Authorize)
    (variant Capture)
    (variant Ship)
    (variant Cancel)
    (variant Refund))

  (fn apply_event_code
    (params (val state OrderState) (val event OrderEvent))
    (eff)
    (ens (or (lt (tag state) 3) (lt result 0)))
    (ret i64)
    (body
      (match state
        (case (Pending)
          (match event
            (case (Authorize) (ret 1))
            (case (Cancel) (ret 4))
            (case _ (ret -2))))
        (case (Authorized)
          (match event
            (case (Capture) (ret 2))
            (case (Cancel) (ret 4))
            (case _ (ret -2))))
        (case (Captured)
          (match event
            (case (Ship) (ret 3))
            (case (Refund) (ret 5))
            (case _ (ret -2))))
        (case (Shipped)
          (match event
            (case (Cancel) (ret 4))
            (case _ (ret -1))))
        (case (Cancelled) (ret -1))
        (case (Refunded) (ret -1))))))
""",
        "defaultFn": "apply_event_code",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "0, 0",
        "argHint": "state: 0=Pending, 1=Authorized, 2=Captured, 3=Shipped, 4=Cancelled, 5=Refunded · event: 0=Authorize, 1=Capture, 2=Ship, 3=Cancel, 4=Refund (try 3, 3 for Shipped+Cancel -> -1)",
    },
    "async_hedged_fetch": {
        "label": "Hedged Multi-Region RPC (deterministic async)",
        "specPath": "examples/snippets/async_hedged_fetch.trn.v.md",
        "modulePath": "examples/snippets/.trn/async_hedged_fetch.trn",
        "spec": (root / "examples/snippets/async_hedged_fetch.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/async_hedged_fetch.trn").read_text(encoding="utf-8"),
        "bugKind": "z3",
        "bugTitle": "Agent violated timeout SLA postcondition & slept negative ms",
        "bugExplanation": "The spec requires `fetch_with_timeout` to return either `payload` or `TIMEOUT_CODE (-1)` and forbids negative sleep durations. Click 'Prove with Z3' to watch Z3 catch both violations with concrete counterexamples.",
        "buggySource": """(module examples/async_hedged_fetch
  (const TIMEOUT_CODE i64 -1)

  (fn fetch_with_timeout
    (params (val latency_ms i64) (val timeout_ms i64) (val payload i64))
    (eff async)
    (req (and (ge latency_ms 0) (le latency_ms 500) (ge timeout_ms 0) (le timeout_ms 500) (ge payload 0)))
    (ens (or (eq result payload) (eq result TIMEOUT_CODE)))
    (ret i64)
    (body
      (do (host async.sleep_ms (sub latency_ms timeout_ms)))
      (ret (add payload 1)))))
""",
        "defaultFn": "hedged_request",
        "mode": "scalar",
        "showSeed": True,
        "defaultText": "",
        "defaultArgs": "20, 40, 15, 250",
        "argHint": "hedged_request(base_ms, jitter_ms, hedge_delay_ms, timeout_ms) -> 101=Primary, 202=Backup, -1=Timeout (change Seed to test deterministic replay!)",
    },
    "caesar_cipher": {
        "label": "UTF-8 Caesar Cipher (bounds proof)",
        "specPath": "examples/snippets/caesar_cipher.trn.v.md",
        "modulePath": "examples/snippets/.trn/caesar_cipher.trn",
        "spec": (root / "examples/snippets/caesar_cipher.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/caesar_cipher.trn").read_text(encoding="utf-8"),
        "bugKind": "z3",
        "bugTitle": "Agent introduced an off-by-one buffer read",
        "bugExplanation": "An off-by-one loop condition (`le i n` instead of `lt i n`) reads past the end of `src`. Watch Z3 prove the out-of-bounds access with a concrete `buf_bounds` counterexample before a single byte of `.wasm` ships.",
        "buggySource": """(module caesar_cipher
  (fn shift_ascii
    (params (ref src bytes) (val shift i64))
    (eff alloc)
    (req (and (ge shift 0) (le shift 25)))
    (ret bytes)
    (body
      (let n (len src))
      (let out (alloc_bytes n))
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i n)))
        (le i n)
        (let b (load_u8 src i))
        (store_u8 out i b)
        (set i (add i 1)))
      (ret out))))
""",
        "defaultFn": "shift_ascii",
        "mode": "bytes_i64",
        "defaultText": "Hello, Terrane! Verified in your browser.",
        "defaultArgs": "13",
        "argHint": "shift_ascii(text, shift) rotates ASCII letters by 0..25 with Z3-proved zero out-of-bounds reads",
    },
    "geometry": {
        "label": "Bounding Box Geometry (Only: alloc)",
        "specPath": "examples/snippets/geometry.trn.v.md",
        "modulePath": "examples/snippets/.trn/geometry.trn",
        "spec": (root / "examples/snippets/geometry.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/geometry.trn").read_text(encoding="utf-8"),
        "bugKind": "checker",
        "bugTitle": "Agent omitted `alloc` capability when constructing structs",
        "bugExplanation": "Zero ambient authority: allocating structs or linear-memory buffers without declaring `alloc` in `(eff ...)` is statically rejected by `ir_checker.wasm` before `.wasm` emission.",
        "buggySource": """(module geometry
  (struct Point (field x i64) (field y i64))
  (fn rect_right_edge
    (params (val x i64) (val y i64) (val w i64) (val h i64))
    (eff)
    (ret i64)
    (body
      (let p (new Point x y))
      (ret (add (get p x) w)))))
""",
        "defaultFn": "rect_right_edge",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "10, 5, 25, 12",
        "argHint": "rect_right_edge(x, y, w, h) allocates typed Point/Rect structs in linear memory and computes right edge x + w",
    },
    "hello_world": {
        "label": "Least-Privilege Logger (Only: io)",
        "specPath": "examples/snippets/hello_world.trn.v.md",
        "modulePath": "examples/snippets/.trn/hello_world.trn",
        "spec": (root / "examples/snippets/hello_world.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "examples/snippets/.trn/hello_world.trn").read_text(encoding="utf-8"),
        "bugKind": "checker",
        "bugTitle": "Agent tried to sneak an undeclared `alloc` + unresolved `?todo` hole",
        "bugExplanation": "The spec restricts permissions to `Only: io`. Watch `ir_checker.wasm` immediately block `.wasm` emission when the agent tries to allocate memory without declaring `alloc` or leaves an unresolved hole.",
        "buggySource": """(module hello_world
  (fn greet
    (params (val times i64))
    (eff io)
    (req (and (ge times 1) (le times 10)))
    (ens (eq result times))
    (ret i64)
    (body
      (let secret (alloc 64))
      (ret (hole ?todo)))))
""",
        "defaultFn": "greet",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "3",
        "argHint": "greet(times) writes static UTF-8 data to stdout 1..10 times with zero heap allocation",
    },
    "sexpr_lexer": {
        "label": "Self-Compile Terrane's Own Lexer (compiler)",
        "specPath": "plates/compiler/sexpr_lexer.trn.v.md",
        "modulePath": "plates/compiler/.trn/sexpr_lexer.trn",
        "policyPath": "plates/compiler/_plate.trn.v.md",
        "policy": (root / "plates/compiler/_plate.trn.v.md").read_text(encoding="utf-8"),
        "spec": (root / "plates/compiler/sexpr_lexer.trn.v.md").read_text(encoding="utf-8"),
        "source": (root / "plates/compiler/.trn/sexpr_lexer.trn").read_text(encoding="utf-8"),
        "bugKind": "z3",
        "bugTitle": "Agent broke `pack_span` bit-packing contract",
        "bugExplanation": "Even Terrane's own self-hosted compiler passes are governed by `.trn.v.md` specs. If an agent breaks `pack_span`'s contract, Z3 catches it immediately.",
        "buggySource": """(module compiler/sexpr_lexer
  (fn pack_span
    (params (val start i64) (val length i64))
    (eff)
    (req (and (ge start 0) (ge length 0)))
    (ens (ge result 0))
    (ret i64)
    (body
      (ret (sub 0 start)))))
""",
        "defaultFn": "pack_span",
        "mode": "scalar",
        "defaultText": "",
        "defaultArgs": "10, 4",
        "argHint": "pack_span(offset, length) packs a token byte span into a single 64-bit word",
    },
}

out_path.write_text(json.dumps(presets, indent=2) + "\n", encoding="utf-8")
PY

echo "Assembled site-dist at $OUT:"
ls -lh "$OUT/wasm/"
