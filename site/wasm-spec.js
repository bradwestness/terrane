// Self-Hosted Stage 3 Browser Bridge:
// Chains `spec_parser.wasm` -> `plate_linker.wasm` -> `orchestrator.wasm` directly in V8/browser
// to complete all 8 / 8 self-hosted compiler passes client-side (zero backend).

import {
  encodeI64Slice,
  runBytesAndI64sWasm,
  runBytesWasm,
  runI64sWasm,
  runRawBufsWasm,
} from "./wasm-host.js";

const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder("utf-8");

const SPEC_ERROR_MESSAGES = {
  1: "missing top-level '# <spec_name>' heading",
  2: "duplicate '# <spec_name>' heading",
  3: "invalid spec namespace",
  4: "unclosed fenced code block '```'",
  5: "duplicate Permissions, Limits, Dependencies, or Constants section",
  6: "invalid or conflicting Permissions directive",
  7: "invalid, duplicate, or out-of-range/overflow Limits directive",
  8: "invalid export signature or reserved parameter name 'result'",
  9: "invalid or misplaced subsection heading",
  10: "invalid contract bullet",
  11: "invalid Examples Markdown table",
  12: "invalid Mermaid diagram block",
  13: "invalid Constants bullet",
  14: "invalid Dependencies or Includes bullet",
  15: "invalid Simulate section",
  16: "invalid Fuzz section",
};

/**
 * Decodes a 16-bit `spec_parser` / `plate_linker` capability bitmask into effect names.
 * Bit layout: 1=alloc, 2=io, 4=clock, 8=rng, 16=async, 32=fs, 64=http, 128=db, 256=net.
 * @param {number} mask
 */
export function decodeSpecCapMask(mask) {
  const out = [];
  if ((mask & 1) !== 0) out.push("alloc");
  if ((mask & 2) !== 0) out.push("io");
  if ((mask & 4) !== 0) out.push("clock");
  if ((mask & 8) !== 0) out.push("rng");
  if ((mask & 16) !== 0) out.push("async");
  if ((mask & 32) !== 0) out.push("fs");
  if ((mask & 64) !== 0) out.push("http");
  if ((mask & 128) !== 0) out.push("db");
  if ((mask & 256) !== 0) out.push("net");
  return out;
}

/**
 * Formats a byte limit cleanly (`512 B`, `2 KB`, `1.5 MB`).
 * @param {number} bytes
 */
export function formatByteLimit(bytes) {
  if (bytes >= 1048576 && bytes % 1048576 === 0) {
    return `${bytes / 1048576} MB`;
  }
  if (bytes >= 1024 && bytes % 1024 === 0) {
    return `${bytes / 1024} KB`;
  }
  return `${bytes.toLocaleString("en-US")} B`;
}

/**
 * Parses an Executable Markdown (`.trn.md`) spec or `_policy.trn.md` via `spec_parser.wasm`.
 * @param {WebAssembly.Module} specParserMod
 * @param {string} specMd
 */
export async function parseSpecWithWasm(specParserMod, specMd) {
  const srcBytes = UTF8_ENC.encode(specMd);
  const res = await runBytesWasm(specParserMod, "parse_spec_md", srcBytes, {
    outputKind: "i64buf",
  });
  const words = res.outputI64s;
  if (!words || words.length < 16) {
    throw new Error("spec_parser.wasm returned truncated header");
  }

  const status = Number(words[0]);
  if (status !== 0) {
    const line = Math.max(1, Number(words[1]));
    const message = SPEC_ERROR_MESSAGES[status] ??
      `spec parse error (code ${status})`;
    return {
      ok: false,
      code: status,
      line,
      error: `line ${line}: ${message}`,
      headerWords: words.slice(0, 16),
      rawWords: words,
      elapsedMs: res.elapsedMs,
      arenaBytesUsed: res.arenaBytesUsed,
    };
  }

  const nameStart = Number(words[2]);
  const nameEnd = Number(words[3]);
  const name = UTF8_DEC.decode(srcBytes.subarray(nameStart, nameEnd));
  const capFlags = BigInt.asUintN(64, words[4]);
  const hasAllowlist = (capFlags & 1n) !== 0n;
  const allowMask = Number((capFlags >> 1n) & 0xffffn);
  const denyMask = Number((capFlags >> 17n) & 0xffffn);

  const maxWasmBytes = words[5] >= 0n ? Number(words[5]) : null;
  const maxArenaBytes = words[6] >= 0n ? Number(words[6]) : null;
  const maxFuel = words[7] >= 0n ? Number(words[7]) : null;

  return {
    ok: true,
    name,
    hasAllowlist,
    allowMask,
    denyMask,
    allow: decodeSpecCapMask(allowMask),
    deny: decodeSpecCapMask(denyMask),
    maxWasmBytes,
    maxArenaBytes,
    maxFuel,
    recordCount: Number(words[8]),
    exportCount: Number(words[9]),
    depCount: Number(words[10]),
    constCount: Number(words[11]),
    scenarioCount: Number(words[12]),
    includeCount: Number(words[13]),
    contractCount: Number(words[14]),
    mermaidEdgeCount: Number(words[15]),
    headerWords: words.slice(0, 16),
    rawWords: words,
    elapsedMs: res.elapsedMs,
    arenaBytesUsed: res.arenaBytesUsed,
  };
}

/**
 * Composes an ancestor `_policy.trn.md` header onto a child spec header via `plate_linker.wasm`.
 * @param {WebAssembly.Module} plateLinkerMod
 * @param {BigInt64Array} policyHeader
 * @param {BigInt64Array} childHeader
 */
export async function applyPolicyCeilingWithWasm(
  plateLinkerMod,
  policyHeader,
  childHeader,
) {
  const res = await runRawBufsWasm(
    plateLinkerMod,
    "apply_policy_ceiling",
    [
      [encodeI64Slice(policyHeader), policyHeader.length],
      [encodeI64Slice(childHeader), childHeader.length],
    ],
    { outputKind: "i64buf" },
  );
  const words = res.outputI64s;
  if (!words || words.length < 8) {
    throw new Error("plate_linker.wasm returned truncated policy result");
  }
  return {
    words: words.slice(0, 8),
    violationMask: Number(words[0]),
    violationCount: Number(words[1]),
    offendingCaps: decodeSpecCapMask(Number(words[6])),
    offendingBudgetMask: Number(words[7]),
    elapsedMs: res.elapsedMs,
  };
}

/**
 * Generates a WebAssembly Interface Types (`.wit`) package/world via `orchestrator.wasm::emit_wit`.
 * @param {WebAssembly.Module} orchestratorMod
 * @param {string} specMd
 * @param {BigInt64Array} specWords
 */
export async function emitWitWithWasm(orchestratorMod, specMd, specWords) {
  const srcBytes = UTF8_ENC.encode(specMd);
  const res = await runBytesAndI64sWasm(
    orchestratorMod,
    "emit_wit",
    srcBytes,
    specWords,
    { outputKind: "bytes" },
  );
  if (!res.outputBytes) {
    throw new Error("orchestrator.wasm::emit_wit returned no bytes");
  }
  return {
    wit: UTF8_DEC.decode(res.outputBytes),
    elapsedMs: res.elapsedMs,
  };
}

/**
 * Runs Terrane's Stage 3 passes (`spec_parser.wasm` -> `plate_linker.wasm` -> `orchestrator.wasm`)
 * alongside a compiled Stage 1/2 run to verify permissions, ancestor policies, exports, Wasm
 * size budget, `.wit` export, and JSON verdict directly in the browser/V8.
 *
 * @param {{ specParserMod: WebAssembly.Module, plateLinkerMod: WebAssembly.Module, orchestratorMod: WebAssembly.Module }} mods
 * @param {string} specMd
 * @param {string} modSource
 * @param {{ parsed: any, check: any, emitted: any, vcs?: any }} compiledRun
 * @param {{ policyMd?: string | null, proofReport?: { proved: number, total: number } | null }} [opts]
 */
export async function verifySpecPipelineWithWasm(
  mods,
  specMd,
  modSource,
  compiledRun,
  opts = {},
) {
  let elapsedMs = 0;
  const parsedSpec = await parseSpecWithWasm(mods.specParserMod, specMd);
  elapsedMs += parsedSpec.elapsedMs;

  if (!parsedSpec.ok) {
    return {
      ok: false,
      spec: parsedSpec,
      policy: null,
      exports: null,
      verdict: null,
      verdictJson: null,
      wit: null,
      failures: [`spec syntax error: ${parsedSpec.error}`],
      elapsedMs,
    };
  }

  // Emit live `.wit` interface directly from `orchestrator.wasm`
  const witOut = await emitWitWithWasm(
    mods.orchestratorMod,
    specMd,
    parsedSpec.rawWords,
  );
  elapsedMs += witOut.elapsedMs;

  // Compose optional ancestor `_policy.trn.md` via `plate_linker.wasm::apply_policy_ceiling`
  let policyWords = new BigInt64Array([
    0n,
    0n,
    parsedSpec.headerWords[4],
    parsedSpec.headerWords[5],
    parsedSpec.headerWords[6],
    parsedSpec.headerWords[7],
    0n,
    0n,
  ]);
  let policyResult = null;
  if (opts.policyMd) {
    const parsedPol = await parseSpecWithWasm(
      mods.specParserMod,
      opts.policyMd,
    );
    elapsedMs += parsedPol.elapsedMs;
    if (parsedPol.ok) {
      policyResult = await applyPolicyCeilingWithWasm(
        mods.plateLinkerMod,
        parsedPol.headerWords,
        parsedSpec.headerWords,
      );
      elapsedMs += policyResult.elapsedMs;
      policyWords = policyResult.words;
    }
  }

  // If the module didn't parse or check, return spec + `.wit` + policy state
  if (!compiledRun?.parsed?.ok || !compiledRun?.check?.rawHeader) {
    const failures = [];
    if (policyResult && policyResult.violationCount > 0) {
      failures.push(formatPolicyViolation(policyResult));
    }
    return {
      ok: failures.length === 0,
      spec: parsedSpec,
      policy: policyResult,
      exports: null,
      verdict: null,
      verdictJson: null,
      wit: witOut.wit,
      failures,
      elapsedMs,
    };
  }

  // Cross-verify spec exports & anti-cheat `result` param via `orchestrator.wasm::verify_exports`
  const specBytes = UTF8_ENC.encode(specMd);
  const modBytes = UTF8_ENC.encode(modSource);
  const expRun = await runRawBufsWasm(
    mods.orchestratorMod,
    "verify_exports",
    [
      [specBytes, specBytes.length],
      [encodeI64Slice(parsedSpec.rawWords), parsedSpec.rawWords.length],
      [modBytes, modBytes.length],
      [
        encodeI64Slice(compiledRun.parsed.rawAstWords),
        compiledRun.parsed.rawAstWords.length,
      ],
    ],
    { outputKind: "i64buf" },
  );
  elapsedMs += expRun.elapsedMs;
  const expWords = expRun.outputI64s;
  if (!expWords || expWords.length < 6) {
    throw new Error("orchestrator.wasm::verify_exports returned truncated output");
  }

  const exportsCheck = {
    ok: expWords[0] === 0n,
    matched: Number(expWords[1]),
    missing: Number(expWords[2]),
    arityMismatches: Number(expWords[3]),
    resultParamCheats: Number(expWords[4]),
    dupExports: Number(expWords[5]),
  };

  // Authoritative verdict + JSON report inside `orchestrator.wasm`
  const wasmLen = compiledRun.emitted?.wasmBytes?.byteLength ?? 0;
  const proved = opts.proofReport?.proved ?? 0;
  const total = opts.proofReport?.total ?? 0;

  const vRun = await runRawBufsWasm(
    mods.orchestratorMod,
    "evaluate_pipeline_verdict",
    [
      [encodeI64Slice(policyWords), 8],
      [encodeI64Slice(compiledRun.check.rawHeader), 6],
      [encodeI64Slice(expWords.slice(0, 6)), 6],
    ],
    {
      extraArgs: [proved, total, wasmLen, 0, 0],
      outputKind: "i64buf",
    },
  );
  elapsedMs += vRun.elapsedMs;
  const vWords = vRun.outputI64s;
  if (!vWords || vWords.length < 8) {
    throw new Error(
      "orchestrator.wasm::evaluate_pipeline_verdict returned truncated output",
    );
  }

  const jRun = await runI64sWasm(
    mods.orchestratorMod,
    "format_verdict_json",
    vWords.slice(0, 8),
    {
      extraArgs: [proved, total, wasmLen],
      outputKind: "bytes",
    },
  );
  elapsedMs += jRun.elapsedMs;
  const verdictJson = jRun.outputBytes ? UTF8_DEC.decode(jRun.outputBytes) : "{}";

  const verdict = {
    passed: vWords[0] !== 0n,
    failMask: Number(vWords[1]),
    disallowedCaps: decodeSpecCapMask(Number(vWords[2])),
    policyViolations: Number(vWords[3]),
    exportErrors: Number(vWords[4]),
    proofErrors: Number(vWords[5]),
    budgetErrors: Number(vWords[6]),
    wasmBytes: wasmLen,
  };

  const failures = buildSpecFailures(
    parsedSpec,
    policyResult,
    exportsCheck,
    verdict,
    wasmLen,
  );

  return {
    ok: failures.length === 0,
    spec: parsedSpec,
    policy: policyResult,
    exports: exportsCheck,
    verdict,
    verdictJson,
    wit: witOut.wit,
    failures,
    elapsedMs,
  };
}

function formatPolicyViolation(policyResult) {
  const parts = [];
  if (policyResult.offendingCaps.length > 0) {
    parts.push(`widens capabilities [${policyResult.offendingCaps.join(", ")}]`);
  }
  if ((policyResult.offendingBudgetMask & 1) !== 0) {
    parts.push("exceeds policy Wasm size ceiling");
  }
  if ((policyResult.offendingBudgetMask & 2) !== 0) {
    parts.push("exceeds policy Memory ceiling");
  }
  if ((policyResult.offendingBudgetMask & 4) !== 0) {
    parts.push("exceeds policy Fuel ceiling");
  }
  return parts.length > 0
    ? `_policy.trn.md violation: ${parts.join("; ")}`
    : `_policy.trn.md ceiling violated (${policyResult.violationCount} violation(s))`;
}

function buildSpecFailures(
  spec,
  policyResult,
  exportsCheck,
  verdict,
  wasmLen,
) {
  const out = [];
  if (policyResult && policyResult.violationCount > 0) {
    out.push(formatPolicyViolation(policyResult));
  }
  if (verdict.disallowedCaps.length > 0) {
    out.push(
      `module uses disallowed capability [${
        verdict.disallowedCaps.join(", ")
      }] forbidden by spec`,
    );
  }
  if (exportsCheck.missing > 0) {
    out.push(
      `${exportsCheck.missing} exported function(s) declared in spec missing from module`,
    );
  }
  if (exportsCheck.arityMismatches > 0) {
    out.push(
      `${exportsCheck.arityMismatches} export signature arity mismatch(es)`,
    );
  }
  if (exportsCheck.resultParamCheats > 0) {
    out.push("anti-cheat: parameter named 'result' is forbidden");
  }
  if (exportsCheck.dupExports > 0) {
    out.push(`${exportsCheck.dupExports} duplicate export declaration(s)`);
  }
  if (verdict.budgetErrors > 0 && spec.maxWasmBytes !== null && wasmLen > 0) {
    out.push(
      `emitted Wasm (${wasmLen} B) exceeds spec limit (${
        formatByteLimit(spec.maxWasmBytes)
      })`,
    );
  }
  return out;
}
