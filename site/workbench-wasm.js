// Thin browser/V8 adapter for the pure-Terrane Z3-verified `workbench_core.wasm`
// module (`site/workbench/`): VerifiedMark Markdown + Mermaid SVG renderer,
// live `.trn`/`.trn.v.md`/SMT-LIB2/`.wit` syntax highlighters, boundary line
// lookup, and RFC 1951 DEFLATE + base64url `#code=...` permalink codec.

/** @type {any} */
let wbInst = null;

/**
 * Loads `workbench_core.wasm` via `terrane.boot.mjs` (pass raw bytes in Deno tests
 * or a URL string in browsers). Safe to call multiple times.
 * @param {string | Uint8Array | ArrayBuffer} [source]
 */
export async function initWorkbenchWasm(source = "wasm/workbench_core.wasm") {
  if (wbInst) return wbInst;
  const load = globalThis.TerraneWasm?.load ??
    (await import(
      typeof source === "string"
        ? "./terrane.boot.mjs"
        : new URL("../site-dist/terrane.boot.mjs", import.meta.url).href
    )).load;
  wbInst = await load(source);
  return wbInst;
}

function requireWb() {
  if (!wbInst) {
    throw new Error(
      "workbench_core.wasm not initialized (call initWorkbenchWasm() first)",
    );
  }
  return wbInst;
}

function errLinesCsv(errorLines) {
  if (!errorLines || errorLines.size === 0) return "";
  return [...errorLines].join(",");
}

export function extractSpecMeta(markdown) {
  return JSON.parse(
    requireWb().callText("extract_spec_meta_json", String(markdown ?? "")),
  );
}

export function renderSpecMarkdown(markdown) {
  return requireWb().callText("render_spec_markdown", String(markdown ?? ""));
}

export function highlightTrn(source, errorLines = null) {
  return requireWb().callText(
    "highlight_trn_lines",
    String(source ?? ""),
    errLinesCsv(errorLines),
  );
}

export function highlightSpecMarkdown(source, errorLines = null) {
  return requireWb().callText(
    "highlight_spec_lines",
    String(source ?? ""),
    errLinesCsv(errorLines),
  );
}

export function highlightSmt2(source) {
  return requireWb().callText("highlight_smt2", String(source ?? ""));
}

export function highlightWit(source) {
  return requireWb().callText("highlight_wit", String(source ?? ""));
}

export function encodePlaygroundHash(state, basePreset = null) {
  const mode = state.mode === "buggy" ? "buggy" : "verified";
  /** @type {Record<string, unknown>} */
  const payload = { v: 1, p: String(state.preset || "") };
  if (mode !== "verified") payload.m = mode;
  if (state.split) payload.sp = 1;

  const expectedSpec = basePreset?.spec ?? null;
  if (typeof state.spec === "string" && state.spec !== expectedSpec) {
    payload.s = state.spec;
  }
  const expectedSource = mode === "buggy" && basePreset?.buggySource
    ? basePreset.buggySource
    : (basePreset?.source ?? null);
  if (typeof state.source === "string" && state.source !== expectedSource) {
    payload.c = state.source;
  }
  if (
    typeof state.args === "string" &&
    state.args !== (basePreset?.defaultArgs ?? "")
  ) {
    payload.a = state.args;
  }
  if (
    typeof state.text === "string" &&
    state.text !== (basePreset?.defaultText ?? "")
  ) {
    payload.t = state.text;
  }
  if (
    typeof state.fn === "string" &&
    state.fn !== (basePreset?.defaultFn ?? "")
  ) {
    payload.f = state.fn;
  }

  const hash = requireWb().callText(
    "encode_permalink_json",
    JSON.stringify(payload),
  );
  if (!hash) throw new Error("Playground state too large to encode in URL");
  return hash;
}

export function decodePlaygroundHash(hash) {
  if (typeof hash !== "string" || !hash.startsWith("#code=")) return null;
  const raw = requireWb().callText("decode_permalink_hash", hash);
  if (!raw) return null;
  try {
    const obj = JSON.parse(raw);
    if (!obj || typeof obj !== "object" || obj.v !== 1) return null;
    if (typeof obj.p !== "string" || !obj.p) return null;
    return {
      preset: obj.p,
      mode: obj.m === "buggy" ? "buggy" : "verified",
      split: obj.sp === 1,
      spec: typeof obj.s === "string" ? obj.s : null,
      source: typeof obj.c === "string" ? obj.c : null,
      args: typeof obj.a === "string" ? obj.a : null,
      text: typeof obj.t === "string" ? obj.t : null,
      fn: typeof obj.f === "string" ? obj.f : null,
    };
  } catch {
    return null;
  }
}

export function extractDiagnostics(run, proofReport = null, specText = "") {
  const out = [];
  if (!run) return out;
  const wb = requireWb();

  if (run.specVerify?.spec && !run.specVerify.spec.ok) {
    out.push({
      target: "spec",
      line: Math.max(1, run.specVerify.spec.line ?? 1),
      col: 1,
      severity: "error",
      stage: "spec_parser.wasm",
      code: "E_SPEC",
      message: run.specVerify.spec.error ||
        "invalid VerifiedMark specification",
    });
  } else if (run.specVerify && !run.specVerify.ok) {
    for (const msg of run.specVerify.failures ?? []) {
      const line = Number(
        wb.callI64(
          "find_spec_boundary_line",
          String(specText ?? ""),
          String(msg),
        ),
      );
      out.push({
        target: "spec",
        line: Math.max(1, line),
        col: 1,
        severity: "error",
        stage: "orchestrator.wasm",
        code: "E_BOUNDARY",
        message: msg,
      });
    }
  }

  if (run.parsed && !run.parsed.ok) {
    out.push({
      target: "ir",
      line: Math.max(1, run.parsed.line ?? 1),
      col: Math.max(1, run.parsed.col ?? 1),
      severity: "error",
      stage: "sexpr_parser.wasm",
      code: "E_PARSE",
      message: run.parsed.error || "S-expression syntax error",
    });
  }

  if (run.check && !run.check.ok) {
    for (const d of run.check.diagnostics ?? []) {
      out.push({
        target: "ir",
        line: Math.max(1, d.line ?? 1),
        col: Math.max(1, d.col ?? 1),
        severity: "error",
        stage: "ir_checker.wasm",
        code: d.code || "E_CHECK",
        message: d.message || "static check failed",
      });
    }
  }

  if (proofReport && !proofReport.allProved) {
    const items = proofReport.results ?? proofReport.obligations ?? [];
    for (const item of items) {
      if (item.status === "proved") continue;
      const witnessObj = item.witness ?? item.counterexample ?? {};
      const pairs = Object.entries(witnessObj)
        .map(([k, v]) => `${k}=${v}`)
        .join(", ");
      const fnPrefix = item.function ? `${item.function}: ` : "";
      const suffix = pairs ? ` (${pairs})` : "";
      out.push({
        target: "ir",
        line: Math.max(1, item.line ?? 1),
        col: Math.max(1, item.col ?? 1),
        severity: "error",
        stage: "z3.wasm",
        code: "Z3_REFUTED",
        message: `${fnPrefix}${item.kind || "contract"} refuted${suffix}`,
      });
    }
  }

  return out;
}
