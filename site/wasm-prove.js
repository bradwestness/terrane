// Stage 2B Self-Hosted SMT-LIB2 VC Generator (`smt_vcgen.wasm`) + Browser Z3-in-Wasm Prover.
// Chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm` -> `smt_vcgen.wasm` in V8/browser,
// then optionally discharges every SMT-LIB2 obligation live via official `z3-solver` Wasm.

import { parseSexprsWithWasm, runBytesAndI64sWasm } from "./wasm-host.js";

const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder("utf-8");
const Z3_CDN_BASE = "https://cdn.jsdelivr.net/npm/z3-solver@5.5.0/build/";

/** @type {Promise<any> | null} */
let z3ModPromise = null;

/**
 * Parses a `;@@QUERY <fn>|<kind>|<line>:<col>|<witness_csv>` bundle emitted by `smt_vcgen.wasm`.
 * @param {string} bundle
 */
export function parseSmtBundle(bundle) {
  const queries = [];
  let current = null;
  for (const line of bundle.split(/\r?\n/)) {
    if (line.startsWith(";@@QUERY ")) {
      if (current) queries.push(current);
      const header = line.slice(";@@QUERY ".length);
      const [fnName = "", kind = "", loc = "1:1", witCsv = ""] = header.split(
        "|",
      );
      const [lineStr = "1", colStr = "1"] = loc.split(":");
      const witnesses = witCsv
        ? witCsv.split(",").map((pair) => {
          const idx = pair.indexOf("=");
          return idx > 0 ? [pair.slice(0, idx), pair.slice(idx + 1)] : null;
        }).filter(Boolean)
        : [];
      current = {
        function: fnName,
        kind,
        line: Number.parseInt(lineStr, 10) || 1,
        col: Number.parseInt(colStr, 10) || 1,
        witnesses,
        script: "",
      };
    } else if (current) {
      current.script += `${line}\n`;
    }
  }
  if (current) queries.push(current);
  return queries;
}

/**
 * Runs Terrane's self-hosted SMT-LIB2 VC generator (`smt_vcgen.wasm`) in the browser/V8.
 */
export async function generateVcsWithWasm(
  lexerMod,
  parserMod,
  vcgenMod,
  source,
) {
  const parsed = await parseSexprsWithWasm(lexerMod, parserMod, source);
  if (!parsed.ok) {
    return {
      ok: false,
      parsed,
      queries: [],
      smtBundle: "",
      vcgenArenaBytes: 0,
      vcgenElapsedMs: 0,
    };
  }
  return await generateVcsFromAst(vcgenMod, source, parsed);
}

/**
 * Runs `smt_vcgen.wasm` using an already-parsed flat AST from `parseSexprsWithWasm`.
 */
export async function generateVcsFromAst(vcgenMod, source, parsed) {
  const srcBytes = UTF8_ENC.encode(source);
  const res = await runBytesAndI64sWasm(
    vcgenMod,
    "generate_vcs",
    srcBytes,
    parsed.rawAstWords,
    { outputKind: "bytes" },
  );
  const smtBundle = UTF8_DEC.decode(res.outputBytes ?? new Uint8Array());
  const queries = parseSmtBundle(smtBundle);
  return {
    ok: true,
    parsed,
    queries,
    smtBundle,
    vcgenArenaBytes: res.arenaBytesUsed,
    vcgenElapsedMs: res.elapsedMs,
  };
}

/**
 * Formats generated SMT-LIB2 obligations for the playground's `SMT VCs` inspector tab.
 */
export function formatVcSummary(vcOut) {
  if (!vcOut || !vcOut.ok) {
    return "Fix syntax errors to generate SMT-LIB2 verification conditions.";
  }
  const count = vcOut.queries.length;
  const header = [
    `smt_vcgen.wasm: ${count} proof obligation(s) generated in ${
      vcOut.vcgenElapsedMs.toFixed(2)
    } ms (${vcOut.vcgenArenaBytes}B arena)`,
    count > 0
      ? `Click "Prove Live with Z3" above to formally prove all ${count} obligation(s) in your browser.`
      : "No proof obligations (add `(req ...)`, `(ens ...)`, `(assert ...)`, `div`, or buffer ops).",
  ];
  if (count === 0) return header.join("\n");
  header.push("");
  const previewCap = Math.min(count, 25);
  for (let i = 0; i < previewCap; i += 1) {
    const q = vcOut.queries[i];
    header.push(
      `--- #${i + 1} ${q.function} (${q.kind} @ ${q.line}:${q.col}) ---`,
    );
    header.push(q.script.trim());
    header.push("");
  }
  if (count > previewCap) {
    header.push(`... (+${count - previewCap} more SMT-LIB2 obligations)`);
  }
  return header.join("\n");
}

function extractBalancedSmtVal(raw) {
  const s = raw.trimStart();
  if (!s.startsWith("(")) {
    return s.split(/[\s)]/)[0] ?? "";
  }
  let depth = 0;
  let out = "";
  for (const ch of s) {
    out += ch;
    if (ch === "(") depth += 1;
    else if (ch === ")") {
      depth -= 1;
      if (depth === 0) break;
    }
  }
  return out;
}

function normalizeSmtVal(raw) {
  const s = raw.trim();
  if (s.startsWith("(- ") && s.endsWith(")")) {
    return `-${s.slice(3, -1).trim()}`;
  }
  return s;
}

export function parseZ3Model(modelText, witnesses) {
  /** @type {Record<string, string>} */
  const out = {};
  const flat = modelText.replace(/\s+/g, " ");
  for (const [userName, smtName] of witnesses) {
    const needle = `(${smtName} `;
    const pos = flat.indexOf(needle);
    if (pos >= 0) {
      const val = extractBalancedSmtVal(flat.slice(pos + needle.length));
      out[userName] = normalizeSmtVal(val);
    }
  }
  return out;
}

/**
 * Lazily loads the official `z3-solver` WebAssembly solver in the browser.
 * Requires Cross-Origin Isolation (`SharedArrayBuffer`, enabled by `coi-serviceworker.js`).
 */
export async function loadZ3Wasm(onStatus = () => {}) {
  if (z3ModPromise) return await z3ModPromise;
  if (
    typeof SharedArrayBuffer === "undefined" || !globalThis.crossOriginIsolated
  ) {
    throw new Error(
      "Z3 Wasm requires Cross-Origin Isolation (SharedArrayBuffer). Reload the page once over HTTPS so coi-serviceworker.js activates.",
    );
  }
  z3ModPromise = (async () => {
    onStatus(
      "Downloading z3-built.js + z3-built.wasm (first run, cached by browser)...",
    );
    const resp = await fetch(`${Z3_CDN_BASE}z3-built.js`);
    if (!resp.ok) {
      throw new Error(`Failed to fetch z3-built.js (HTTP ${resp.status})`);
    }
    const jsText = await resp.text();
    const blobUrl = URL.createObjectURL(
      new Blob([jsText], { type: "application/javascript" }),
    );
    await new Promise((resolve, reject) => {
      const script = document.createElement("script");
      script.src = blobUrl;
      script.onload = resolve;
      script.onerror = () =>
        reject(new Error("Failed to evaluate z3-built.js"));
      document.head.appendChild(script);
    });
    if (typeof globalThis.initZ3 !== "function") {
      throw new Error("initZ3 global not exported by z3-built.js");
    }
    onStatus("Initializing Z3 WebAssembly engine...");
    return await globalThis.initZ3({
      mainScriptUrlOrBlob: blobUrl,
      locateFile: (path) => `${Z3_CDN_BASE}${path}`,
    });
  })().catch((err) => {
    z3ModPromise = null;
    throw err;
  });
  return await z3ModPromise;
}

/**
 * Builds a normalized Z3 proof report shared across the playground UI and orchestrator verdict.
 */
export function buildProofReport(results, elapsedMs) {
  const proved = results.filter((r) => r.status === "proved").length;
  const total = results.length;
  const failed = total - proved;
  return {
    results,
    obligations: results,
    total,
    proved,
    failed,
    allProved: failed === 0,
    elapsedMs,
  };
}

/**
 * Proves every SMT-LIB2 obligation in `queries` live inside the browser using `z3-built.wasm`.
 */
export async function proveQueriesWithZ3(queries, onStatus = () => {}) {
  const Mod = await loadZ3Wasm(onStatus);
  const t0 = performance.now();
  const results = [];
  for (let i = 0; i < queries.length; i += 1) {
    const q = queries[i];
    onStatus(
      `Proving ${i + 1}/${queries.length}: ${q.function} (${q.kind})...`,
    );
    const cfg = Mod._Z3_mk_config();
    const ctx = Mod._Z3_mk_context(cfg);
    Mod._set_noop_error_handler(ctx);
    try {
      const evalOut = await Mod.async_call(() =>
        Mod.ccall(
          "async_Z3_eval_smtlib2_string",
          "void",
          ["number", "string"],
          [ctx, `(set-option :timeout 2000)\n${q.script}`],
        )
      );
      const firstLine =
        String(evalOut ?? "").trim().split(/\r?\n/)[0]?.trim() ?? "";
      if (firstLine === "unsat") {
        results.push({ ...q, status: "proved", witness: null });
      } else if (firstLine === "sat") {
        let witness = {};
        if (q.witnesses.length > 0) {
          const syms = q.witnesses.map(([, s]) => s).join(" ");
          const modelOut = await Mod.async_call(() =>
            Mod.ccall(
              "async_Z3_eval_smtlib2_string",
              "void",
              ["number", "string"],
              [ctx, `(get-value (${syms}))\n`],
            )
          );
          witness = parseZ3Model(String(modelOut ?? ""), q.witnesses);
        }
        results.push({ ...q, status: "counterexample", witness });
      } else {
        results.push({
          ...q,
          status: "unknown",
          witness: null,
          raw: firstLine,
        });
      }
    } finally {
      Mod._Z3_del_context(ctx);
      Mod._Z3_del_config(cfg);
    }
  }
  return buildProofReport(results, performance.now() - t0);
}

/**
 * Formats live Z3-in-Wasm proof results for the playground output panel.
 */
export function formatProofReport(report) {
  const total = report.results.length;
  const header = [
    `Z3-in-Wasm: ${report.proved}/${total} obligations proved in ${
      report.elapsedMs.toFixed(1)
    } ms`,
    "",
  ];
  for (const r of report.results) {
    const tag = r.status === "proved"
      ? "PROVED"
      : r.status === "counterexample"
      ? "COUNTEREXAMPLE"
      : "UNKNOWN";
    header.push(`  [${tag}] ${r.function} (${r.kind} @ ${r.line}:${r.col})`);
    if (r.witness && Object.keys(r.witness).length > 0) {
      const pairs = Object.entries(r.witness)
        .map(([k, v]) => `${k}=${v}`)
        .join(", ");
      header.push(`    witness: { ${pairs} }`);
    }
  }
  return header.join("\n");
}
