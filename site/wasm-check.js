// Stage 1C Self-Hosted IR & Capability Checker Bridge (`ir_checker.wasm`).
// Chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm` directly in V8/browser.

import {
  compileWasm,
  decodeSpan,
  parseSexprsWithWasm,
  runBytesAndI64sWasm,
} from "./wasm-host.js";

const UTF8_ENC = new TextEncoder();

const DIAG_CODES = {
  1: "E_NOT_MODULE",
  2: "E_INVALID_NAMESPACE",
  3: "E_INVALID_FN",
  4: "E_INVALID_PARAM",
  5: "E_UNKNOWN_EFFECT",
  6: "E_INVALID_RET",
  7: "E_MISSING_BODY",
  8: "E_MISSING_EFFECT",
  9: "E_BREAK_OUTSIDE_LOOP",
  10: "E_UNRESOLVED_HOLE",
};

function decodeEffectMask(mask) {
  const out = [];
  if ((mask & 1n) !== 0n) out.push("io");
  if ((mask & 2n) !== 0n) out.push("clock");
  if ((mask & 4n) !== 0n) out.push("rng");
  if ((mask & 8n) !== 0n) out.push("alloc");
  return out;
}

function formatDiagMessage(codeNum, detail) {
  switch (codeNum) {
    case 1:
      return "expected single top-level `(module <ns> ...)`";
    case 2:
      return "invalid slash-separated module namespace";
    case 3:
      return "invalid or duplicate `(fn <name> ...)` item";
    case 4:
      return "invalid ownership mode, duplicate parameter, or unknown parameter type";
    case 5:
      return "unknown capability declared in `(eff ...)`";
    case 6:
      return "missing or unknown return type in `(ret ...)`";
    case 7:
      return "function is missing required `(body ...)`";
    case 8: {
      const eff = detail === 1n
        ? "io"
        : detail === 2n
        ? "clock"
        : detail === 4n
        ? "rng"
        : detail === 8n
        ? "alloc"
        : "unknown";
      return `operation requires undeclared capability '${eff}'`;
    }
    case 9:
      return "`(break)` or `(continue)` used outside a loop";
    case 10:
      return "unresolved typed hole `?name` in body";
    default:
      return `unknown diagnostic code ${codeNum}`;
  }
}

/**
 * Runs the 3-stage self-hosted WebAssembly pipeline:
 * `source` -> `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm`.
 */
export async function checkModuleWithWasm(
  lexerMod,
  parserMod,
  checkerMod,
  source,
) {
  const parsed = await parseSexprsWithWasm(lexerMod, parserMod, source);
  if (!parsed.ok) {
    return { stage: "parse", ok: false, parsed, check: null };
  }

  const srcBytes = UTF8_ENC.encode(source);
  const checkRes = await runBytesAndI64sWasm(
    checkerMod,
    "check_module",
    srcBytes,
    parsed.rawAstWords,
    { outputKind: "i64buf" },
  );
  const words = checkRes.outputI64s;
  if (!words || words.length < 6) {
    throw new Error("ir_checker.wasm returned truncated header");
  }

  const status = Number(words[0]);
  const fnCount = Number(words[1]);
  const diagCount = Number(words[2]);
  const holeCount = Number(words[3]);
  const effects = decodeEffectMask(words[4]);
  const contractCount = Number(words[5]);

  const stored = Math.min(diagCount, 64);
  const diagnostics = [];
  for (let d = 0; d < stored; d += 1) {
    const base = 6 + d * 3;
    if (base + 2 >= words.length) break;
    const codeNum = Number(words[base]);
    const span = decodeSpan(words[base + 1]);
    const detail = words[base + 2];
    diagnostics.push({
      code: DIAG_CODES[codeNum] ?? `E_UNKNOWN_${codeNum}`,
      line: span.line,
      col: span.col,
      message: formatDiagMessage(codeNum, detail),
      detail,
    });
  }

  const check = {
    ok: status === 0 && diagCount === 0,
    fnCount,
    diagCount,
    holeCount,
    effects,
    contractCount,
    diagnostics,
    arenaBytesUsed: checkRes.arenaBytesUsed,
    elapsedMs: checkRes.elapsedMs,
  };

  return {
    stage: "check",
    ok: check.ok,
    parsed,
    check,
    totalArenaBytes: parsed.totalArenaBytes + check.arenaBytesUsed,
    totalElapsedMs: parsed.totalElapsedMs + check.elapsedMs,
  };
}

/**
 * Formats a Stage-1C check result as readable diagnostic text for the browser panel.
 */
export function formatCheckReport(check) {
  const effList = check.effects.length > 0 ? check.effects.join(", ") : "pure";
  const header = [
    `status     : ${
      check.ok
        ? "OK (0 diagnostics)"
        : `FAILED (${check.diagCount} diagnostic(s))`
    }`,
    `functions  : ${check.fnCount}`,
    `effects    : [${effList}]`,
    `contracts  : ${check.contractCount}`,
    `typed holes: ${check.holeCount}`,
  ];
  if (check.diagnostics.length === 0) {
    return header.join("\n");
  }
  header.push("", "diagnostics:");
  for (const d of check.diagnostics) {
    header.push(`  [${d.code}] line ${d.line}:${d.col} — ${d.message}`);
  }
  return header.join("\n");
}

/**
 * Runs the full 4-stage self-hosted WebAssembly compiler pipeline:
 * `source` -> `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm` -> `wasm_emit.wasm`
 * and compiles the emitted `.wasm` bytes natively in the browser/V8!
 */
export async function compileSourceWithWasm(
  lexerMod,
  parserMod,
  checkerMod,
  emitterMod,
  source,
) {
  const checked = await checkModuleWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    source,
  );
  if (!checked.ok) {
    return { ...checked, emitted: null };
  }

  const srcBytes = UTF8_ENC.encode(source);
  const emitRes = await runBytesAndI64sWasm(
    emitterMod,
    "emit_module",
    srcBytes,
    checked.parsed.rawAstWords,
    { outputKind: "bytes" },
  );
  const wasmBytes = emitRes.outputBytes;
  if (!wasmBytes || wasmBytes.byteLength < 8) {
    throw new Error("wasm_emit.wasm returned empty output");
  }

  const compiledMod = await compileWasm(wasmBytes);
  const exports = WebAssembly.Module.exports(compiledMod)
    .filter((e) => e.kind === "function")
    .map((e) => e.name);

  return {
    ...checked,
    stage: "emit",
    emitted: {
      wasmBytes,
      mod: compiledMod,
      exports,
      arenaBytesUsed: emitRes.arenaBytesUsed,
      elapsedMs: emitRes.elapsedMs,
    },
    totalArenaBytes: checked.totalArenaBytes + emitRes.arenaBytesUsed,
    totalElapsedMs: checked.totalElapsedMs + emitRes.elapsedMs,
  };
}
