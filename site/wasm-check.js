// Self-Hosted Semantic IR & Capability Checker Bridge (`ir_checker.wasm`).
// Chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `ir_checker.wasm` directly in V8/browser.

import {
  compileWasm,
  decodeSpan,
  parseSexprsWithWasm,
  runBytesAndI64sWasm,
} from "./wasm-host.js";

const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder();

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
  11: "E0101",
  12: "E0102",
  13: "E0103",
  14: "E0104",
  15: "E0105",
  16: "E0106",
  17: "E0107",
  18: "E0108",
  19: "E0109",
  20: "E0111",
  21: "E0112",
  22: "E0113",
  23: "E0114",
  24: "E0120",
  25: "E0201",
  26: "E0202",
  27: "E0203",
  28: "E0204",
  29: "E0302",
  30: "E0002",
};

function decodeEffectMask(mask) {
  const out = [];
  if ((mask & 1n) !== 0n) out.push("io");
  if ((mask & 2n) !== 0n) out.push("clock");
  if ((mask & 4n) !== 0n) out.push("rng");
  if ((mask & 8n) !== 0n) out.push("alloc");
  if ((mask & 16n) !== 0n) out.push("async");
  if ((mask & 32n) !== 0n) out.push("fs");
  if ((mask & 64n) !== 0n) out.push("http");
  if ((mask & 128n) !== 0n) out.push("db");
  if ((mask & 256n) !== 0n) out.push("net");
  return out;
}

function slicePackedSpan(srcBytes, packed) {
  if (packed <= 0n) return null;
  const start = Number(packed >> 32n);
  const len = Number(packed & 0xffffffffn);
  if (len <= 0 || start < 0 || start + len > srcBytes.length) return null;
  return UTF8_DEC.decode(srcBytes.subarray(start, start + len));
}

function formatEffectNames(mask) {
  const names = decodeEffectMask(mask);
  return names.length > 0 ? names.join(", ") : "unknown";
}

function formatDiagMessage(codeNum, detail, srcBytes) {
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
    case 8:
      return `operation requires undeclared capability '${
        formatEffectNames(detail)
      }'`;
    case 9:
      return "`(break)` or `(continue)` used outside a loop";
    case 10: {
      const hole = slicePackedSpan(srcBytes, detail);
      return hole
        ? `unresolved typed hole '${hole}' in body`
        : "unresolved typed hole `?name` in body";
    }
    case 11:
      return "undefined variable or constant";
    case 12:
      return "type mismatch";
    case 13:
      return "invalid operand type for operator";
    case 14:
      return "call to undefined function";
    case 15:
      return "wrong number of arguments, fields, or bindings";
    case 16:
      return "unknown named struct or enum type";
    case 17:
      return "unknown struct field";
    case 18:
      return "unknown enum variant";
    case 19:
      return "function body does not return on all control-flow paths";
    case 20: {
      const variant = slicePackedSpan(srcBytes, detail);
      return variant
        ? `non-exhaustive match: missing variant '${variant}'`
        : "non-exhaustive match: missing enum variant";
    }
    case 21:
      return "duplicate variant arm in `(match ...)`";
    case 22:
      return "unreachable match arm after wildcard `_`";
    case 23:
      return "redundant wildcard `_` arm: all enum variants are already covered";
    case 24:
      return "duplicate or colliding module `(const ...)`";
    case 25:
      return "use of linear value after move";
    case 26:
      return "cannot pass `ref` borrow or `const bytes` as `mut`/`mv`";
    case 27:
      return "cannot assign with `(set ...)` to immutable binding or `const`";
    case 28:
      return "exclusive aliasing or concurrent `join`/`race` conflict";
    case 29:
      return `effectful operation ('${
        formatEffectNames(detail)
      }') is forbidden inside pure contract`;
    case 30:
      return "duplicate binding, type, field, or variant declaration";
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
      message: formatDiagMessage(codeNum, detail, srcBytes),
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
    rawHeader: words.slice(0, 6),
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
 * Formats a self-hosted check result as readable diagnostic text for the browser panel.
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
