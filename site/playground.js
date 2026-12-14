// Interactive Browser Compiler & Playground for Terrane (terrane.westness.cc).
// Chains all 4 self-hosted .wasm compiler passes (lexer -> parser -> checker -> emitter)
// directly in the browser, then instantiates and executes the freshly compiled .wasm!

import {
  compileWasm,
  formatAstTree,
  runBytesWasm,
  runScalarWasm,
} from "./wasm-host.js";
import { compileSourceWithWasm, formatCheckReport } from "./wasm-check.js";
import {
  formatProofReport,
  formatVcSummary,
  generateVcsFromAst,
  proveQueriesWithZ3,
} from "./wasm-prove.js";

const FALLBACK_PRESETS = {
  ring_math: {
    label: "ring_math.trn",
    source: `(module ring_math
  (fn clamp_add
    (params (val a i64) (val b i64) (val max i64))
    (eff)
    (ret i64)
    (body
      (let sum (add a b))
      (if (gt sum max) (then (ret max)) (else (ret sum))))))
`,
    defaultFn: "clamp_add",
    mode: "scalar",
    defaultText: "",
    defaultArgs: "7, 8, 10",
  },
};

/** @type {Record<string, { mod: WebAssembly.Module, bytes: number }>} */
const wasmCache = {};
let presets = FALLBACK_PRESETS;
let activeOutputView = "check";
let lastPipelineResult = null;
let parseSeq = 0;

function byId(id) {
  return document.getElementById(id);
}

async function fetchWasm(name) {
  if (wasmCache[name]) {
    return wasmCache[name];
  }
  const resp = await fetch(`wasm/${name}.wasm`);
  if (!resp.ok) {
    throw new Error(`Failed to fetch wasm/${name}.wasm (HTTP ${resp.status})`);
  }
  const buf = await resp.arrayBuffer();
  const mod = await compileWasm(buf);
  wasmCache[name] = { mod, bytes: buf.byteLength };
  return wasmCache[name];
}

async function loadPresets() {
  try {
    const resp = await fetch("presets.json");
    if (resp.ok) {
      presets = await resp.json();
    }
  } catch {
    presets = FALLBACK_PRESETS;
  }
}

function initThemeToggle() {
  const btn = byId("theme-toggle");
  if (!btn) return;
  btn.addEventListener("click", () => {
    const root = document.documentElement;
    const current = root.getAttribute("data-theme");
    const prefersLight = globalThis.matchMedia?.(
      "(prefers-color-scheme: light)",
    ).matches;
    const isLight = current === "light" || (!current && prefersLight);
    const next = isLight ? "dark" : "light";
    root.setAttribute("data-theme", next);
    try {
      localStorage.setItem("theme", next);
    } catch {
      // Ignore private-browsing storage errors.
    }
  });
}

function initTabs() {
  const tabBtns = document.querySelectorAll("[data-pg-tab]");
  const panels = document.querySelectorAll("[data-pg-panel]");
  for (const btn of tabBtns) {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("data-pg-tab");
      for (const b of tabBtns) {
        const active = b.getAttribute("data-pg-tab") === target;
        b.classList.toggle("active", active);
        b.setAttribute("aria-selected", String(active));
      }
      for (const p of panels) {
        p.hidden = p.getAttribute("data-pg-panel") !== target;
      }
    });
  }
}

function inferFnMode(fnName) {
  if (fnName === "shift_ascii") {
    return { kind: "bytes", out: "bytes", extra: 1 };
  }
  if (fnName === "ascii_upper") {
    return { kind: "bytes", out: "bytes", extra: 0 };
  }
  if (fnName === "count_words" || fnName === "count_parens") {
    return { kind: "bytes", out: "scalar", extra: 0 };
  }
  if (fnName === "banner") {
    return { kind: "none", out: "bytes", extra: 0 };
  }
  return { kind: "scalar", out: "scalar", extra: 0 };
}

function syncRunnerControls(run) {
  const runner = byId("pg-runner");
  const fnSel = byId("pg-exec-fn");
  const dlBtn = byId("pg-download-btn");
  if (!runner || !fnSel || !dlBtn) return;

  if (!run.emitted) {
    runner.hidden = true;
    dlBtn.disabled = true;
    return;
  }

  runner.hidden = false;
  dlBtn.disabled = false;
  const prev = fnSel.value;
  fnSel.replaceChildren();
  for (const name of run.emitted.exports) {
    const opt = document.createElement("option");
    opt.value = name;
    opt.textContent = name;
    fnSel.appendChild(opt);
  }
  if (run.emitted.exports.includes(prev)) {
    fnSel.value = prev;
  } else {
    const presetKey = byId("pg-preset")?.value;
    const defFn = presets[presetKey]?.defaultFn;
    if (defFn && run.emitted.exports.includes(defFn)) {
      fnSel.value = defFn;
    }
  }
  syncRunnerInputVisibility();
}

function syncRunnerInputVisibility() {
  const fnName = byId("pg-exec-fn")?.value ?? "";
  const mode = inferFnMode(fnName);
  const textWrap = byId("pg-exec-text-wrap");
  const argsWrap = byId("pg-exec-args-wrap");
  if (textWrap) textWrap.hidden = mode.kind !== "bytes";
  if (argsWrap) {
    argsWrap.hidden = mode.kind === "none" ||
      (mode.kind === "bytes" && mode.extra === 0);
  }
}

function parseIntList(raw) {
  const trimmed = raw.trim();
  if (!trimmed) return [];
  return trimmed.split(",").map((part) => {
    const n = Number.parseInt(part.trim(), 10);
    if (!Number.isFinite(n)) {
      throw new Error(`Invalid integer argument '${part.trim()}'`);
    }
    return n;
  });
}

async function runCompiledWasm() {
  const out = byId("pg-exec-out");
  const fnName = byId("pg-exec-fn")?.value ?? "";
  if (!out || !lastPipelineResult?.run?.emitted || !fnName) return;

  const { mod, wasmBytes } = lastPipelineResult.run.emitted;
  const mode = inferFnMode(fnName);
  const seed = parseIntInput("pg-exec-seed", 42);
  try {
    if (mode.kind === "bytes") {
      const text = byId("pg-exec-text")?.value ?? "";
      const extraArgs = mode.extra > 0
        ? parseIntList(byId("pg-exec-args")?.value ?? "13")
        : [];
      const srcBytes = new TextEncoder().encode(text);
      const res = await runBytesWasm(mod, fnName, srcBytes, {
        extraArgs,
        outputKind: mode.out,
        hostOpts: { seed },
      });
      if (mode.out === "bytes") {
        const decoded = new TextDecoder().decode(res.outputBytes);
        out.textContent =
          `${fnName}(...) => "${decoded}"  (self-compiled ${wasmBytes.byteLength}B .wasm · ${res.arenaBytesUsed}B arena · ${
            res.elapsedMs.toFixed(2)
          } ms)`;
      } else {
        out.textContent =
          `${fnName}(...) => ${res.returnI64}  (self-compiled ${wasmBytes.byteLength}B .wasm · ${
            res.elapsedMs.toFixed(2)
          } ms)`;
      }
    } else {
      const args = mode.kind === "none"
        ? []
        : parseIntList(byId("pg-exec-args")?.value ?? "");
      const res = await runScalarWasm(mod, fnName, args, {
        seed,
        outputKind: mode.out,
      });
      const stdoutPrefix = res.stdout ? `${res.stdout}\n` : "";
      const ioPart = res.ioLog.length > 0
        ? ` · io_log=[${res.ioLog.map((v) => v.toString()).join(", ")}]`
        : "";
      const retText = mode.out === "bytes" && res.outputBytes
        ? JSON.stringify(new TextDecoder().decode(res.outputBytes))
        : `${res.returnValue ?? "unit"}`;
      out.textContent = `${stdoutPrefix}${fnName}(${
        args.join(", ")
      }) => ${retText}${ioPart}  (self-compiled ${wasmBytes.byteLength}B .wasm · ${res.arenaBytesUsed}B arena · ${
        res.elapsedMs.toFixed(2)
      } ms)`;
    }
  } catch (err) {
    out.textContent = `Execution error: ${
      err instanceof Error ? err.message : String(err)
    }`;
  }
}

function renderPipelineOutput(run, sizes) {
  const statusEl = byId("pg-status");
  const statsEl = byId("pg-stats");
  const outEl = byId("pg-output");
  if (!statusEl || !statsEl || !outEl) return;

  outEl.replaceChildren();
  const sizeSummary =
    `lex ${sizes.lexer}B + parse ${sizes.parser}B + check ${sizes.checker}B + vcgen ${sizes.vcgen}B + emit ${sizes.emitter}B`;

  const proveBtn = byId("pg-prove-btn");
  if (proveBtn) {
    proveBtn.disabled = !run.vcs?.ok || (run.vcs?.queries?.length ?? 0) === 0;
  }

  if (!run.parsed.ok) {
    statusEl.textContent = `Syntax error: ${run.parsed.error}`;
    statusEl.className = "pg-status pg-status-err";
    statsEl.textContent =
      `${sizeSummary} · ${run.parsed.lex.tokens.length} tokens`;
    const pre = document.createElement("pre");
    pre.className = "pg-pre pg-pre-err";
    pre.textContent =
      `sexpr_parser.wasm rejected input:\n  ${run.parsed.error}\n\nTokens lexed before parse error: ${run.parsed.lex.tokens.length}`;
    outEl.appendChild(pre);
    syncRunnerControls(run);
    return;
  }

  const check = run.check;
  const vcCount = run.vcs?.queries?.length ?? 0;
  if (run.emitted) {
    const effs = check.effects.length > 0 ? check.effects.join(", ") : "pure";
    statusEl.textContent =
      `Compiled ${run.emitted.wasmBytes.byteLength}B .wasm (${check.fnCount} fn, effects=[${effs}], ${vcCount} SMT VCs) — ready to run or prove!`;
    statusEl.className = "pg-status pg-status-ok";
  } else {
    statusEl.textContent =
      `Check FAILED: ${check.diagCount} diagnostic(s) — .wasm emission blocked`;
    statusEl.className = "pg-status pg-status-err";
  }
  statsEl.textContent =
    `${sizeSummary} · ${run.parsed.lex.tokens.length} tokens · ${
      run.totalElapsedMs.toFixed(
        1,
      )
    } ms`;

  if (activeOutputView === "tokens") {
    const list = document.createElement("div");
    list.className = "token-list";
    const cap = Math.min(run.parsed.lex.tokens.length, 400);
    for (let i = 0; i < cap; i += 1) {
      const tok = run.parsed.lex.tokens[i];
      const chip = document.createElement("span");
      chip.className = `tok-chip tok-${tok.kind}`;
      chip.title = `${tok.kind} @ ${tok.line}:${tok.col}`;
      const textSpan = document.createElement("span");
      textSpan.className = "tok-text";
      textSpan.textContent = tok.text;
      const posSpan = document.createElement("span");
      posSpan.className = "tok-pos";
      posSpan.textContent = `${tok.line}:${tok.col}`;
      chip.append(textSpan, posSpan);
      list.appendChild(chip);
    }
    if (run.parsed.lex.tokens.length > cap) {
      const more = document.createElement("span");
      more.className = "tok-chip tok-more";
      more.textContent = `+${run.parsed.lex.tokens.length - cap} more tokens`;
      list.appendChild(more);
    }
    outEl.appendChild(list);
  } else if (activeOutputView === "smt") {
    const pre = document.createElement("pre");
    pre.className = run.proofReport && run.proofReport.failed > 0
      ? "pg-pre pg-pre-err"
      : "pg-pre";
    pre.textContent = run.proofReport
      ? `${formatProofReport(run.proofReport)}\n\n${formatVcSummary(run.vcs)}`
      : formatVcSummary(run.vcs);
    outEl.appendChild(pre);
  } else if (activeOutputView === "ast") {
    const pre = document.createElement("pre");
    pre.className = "pg-pre";
    pre.textContent = formatAstTree(run.parsed.exprs);
    outEl.appendChild(pre);
  } else {
    const pre = document.createElement("pre");
    pre.className = check.ok ? "pg-pre" : "pg-pre pg-pre-err";
    const extra = run.emitted
      ? `\nemitted    : ${run.emitted.wasmBytes.byteLength} bytes validated WebAssembly 1.0\nexports    : [${
        run.emitted.exports.join(", ")
      }]`
      : "";
    pre.textContent = formatCheckReport(check) + extra;
    outEl.appendChild(pre);
  }

  syncRunnerControls(run);
}

async function runZ3BrowserProofs() {
  const statusEl = byId("pg-status");
  const proveBtn = byId("pg-prove-btn");
  if (!statusEl || !lastPipelineResult?.run?.vcs?.ok) return;
  const queries = lastPipelineResult.run.vcs.queries;
  if (queries.length === 0) return;
  if (proveBtn) proveBtn.disabled = true;
  activeOutputView = "smt";
  for (const b of document.querySelectorAll("[data-out-view]")) {
    b.classList.toggle("active", b.getAttribute("data-out-view") === "smt");
  }
  try {
    const report = await proveQueriesWithZ3(queries, (msg) => {
      statusEl.textContent = msg;
      statusEl.className = "pg-status";
    });
    lastPipelineResult.run.proofReport = report;
    renderPipelineOutput(lastPipelineResult.run, lastPipelineResult.sizes);
    statusEl.textContent = report.failed === 0
      ? `Z3-in-Wasm PROVED all ${report.proved}/${report.results.length} obligations in ${
        report.elapsedMs.toFixed(1)
      } ms!`
      : `Z3-in-Wasm found ${report.failed} counterexample(s) (${report.proved}/${report.results.length} proved)`;
    statusEl.className = report.failed === 0
      ? "pg-status pg-status-ok"
      : "pg-status pg-status-err";
  } catch (err) {
    statusEl.textContent = `Z3 Wasm error: ${
      err instanceof Error ? err.message : String(err)
    }`;
    statusEl.className = "pg-status pg-status-err";
  } finally {
    if (proveBtn) proveBtn.disabled = false;
  }
}

async function runCompilerPipeline() {
  const editor = byId("pg-source");
  const statusEl = byId("pg-status");
  if (!editor || !statusEl) return;
  const seq = ++parseSeq;
  try {
    const [lexer, parser, checker, vcgen, emitter] = await Promise.all([
      fetchWasm("sexpr_lexer"),
      fetchWasm("sexpr_parser"),
      fetchWasm("ir_checker"),
      fetchWasm("smt_vcgen"),
      fetchWasm("wasm_emit"),
    ]);
    const run = await compileSourceWithWasm(
      lexer.mod,
      parser.mod,
      checker.mod,
      emitter.mod,
      editor.value,
    );
    if (run.parsed?.ok) {
      run.vcs = await generateVcsFromAst(vcgen.mod, editor.value, run.parsed);
      run.totalElapsedMs += run.vcs.vcgenElapsedMs;
    } else {
      run.vcs = null;
    }
    run.proofReport = null;
    if (seq !== parseSeq) return;
    const sizes = {
      lexer: lexer.bytes,
      parser: parser.bytes,
      checker: checker.bytes,
      vcgen: vcgen.bytes,
      emitter: emitter.bytes,
    };
    lastPipelineResult = { run, sizes };
    renderPipelineOutput(run, sizes);
    if (run.emitted) {
      await runCompiledWasm();
    }
  } catch (err) {
    if (seq !== parseSeq) return;
    statusEl.textContent = `Compiler error: ${
      err instanceof Error ? err.message : String(err)
    }`;
    statusEl.className = "pg-status pg-status-err";
  }
}

function applyPresetInputs(item) {
  const textEl = byId("pg-exec-text");
  const argsEl = byId("pg-exec-args");
  if (textEl && item.defaultText !== undefined) textEl.value = item.defaultText;
  if (argsEl && item.defaultArgs !== undefined) argsEl.value = item.defaultArgs;
}

function initCompilerPlayground() {
  const select = byId("pg-preset");
  const editor = byId("pg-source");
  if (!select || !editor) return;

  select.replaceChildren();
  for (const [key, item] of Object.entries(presets)) {
    const opt = document.createElement("option");
    opt.value = key;
    opt.textContent = item.label;
    select.appendChild(opt);
  }

  const firstKey = Object.keys(presets)[0];
  if (firstKey) {
    editor.value = presets[firstKey].source;
    applyPresetInputs(presets[firstKey]);
  }

  select.addEventListener("change", () => {
    const chosen = presets[select.value];
    if (chosen) {
      editor.value = chosen.source;
      applyPresetInputs(chosen);
      runCompilerPipeline();
    }
  });

  let timer = 0;
  editor.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      runCompilerPipeline();
    }, 180);
  });

  byId("pg-run-btn")?.addEventListener("click", runCompilerPipeline);
  byId("pg-prove-btn")?.addEventListener("click", runZ3BrowserProofs);
  byId("pg-exec-btn")?.addEventListener("click", runCompiledWasm);
  byId("pg-exec-fn")?.addEventListener("change", () => {
    syncRunnerInputVisibility();
    runCompiledWasm();
  });
  byId("pg-download-btn")?.addEventListener("click", () => {
    const bytes = lastPipelineResult?.run?.emitted?.wasmBytes;
    if (!bytes) return;
    const blob = new Blob([bytes], { type: "application/wasm" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${byId("pg-preset")?.value || "terrane_module"}.wasm`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  });

  for (const btn of document.querySelectorAll("[data-out-view]")) {
    btn.addEventListener("click", () => {
      activeOutputView = btn.getAttribute("data-out-view") || "check";
      for (const b of document.querySelectorAll("[data-out-view]")) {
        b.classList.toggle(
          "active",
          b.getAttribute("data-out-view") === activeOutputView,
        );
      }
      if (lastPipelineResult) {
        renderPipelineOutput(lastPipelineResult.run, lastPipelineResult.sizes);
      }
    });
  }
}

function parseIntInput(id, fallback) {
  const el = byId(id);
  if (!el) return fallback;
  const n = Number.parseInt(el.value, 10);
  return Number.isFinite(n) ? n : fallback;
}

async function runModuleSandboxDemos() {
  const runRing = async () => {
    const out = byId("demo-ring-out");
    if (!out) return;
    const a = Math.max(0, parseIntInput("demo-ring-a", 7));
    const b = Math.max(0, parseIntInput("demo-ring-b", 8));
    const max = Math.max(1, parseIntInput("demo-ring-max", 10));
    const { mod, bytes } = await fetchWasm("ring_math");
    const res = await runScalarWasm(mod, "clamp_add", [a, b, max]);
    out.textContent =
      `clamp_add(${a}, ${b}, ${max}) = ${res.returnValue}  (${bytes}B .wasm · pure · ${
        res.elapsedMs.toFixed(2)
      } ms)`;
  };
  const runArena = async () => {
    const out = byId("demo-arena-out");
    if (!out) return;
    const n = Math.min(1024, Math.max(0, parseIntInput("demo-arena-n", 100)));
    const { mod, bytes } = await fetchWasm("arena_sum");
    const res = await runScalarWasm(mod, "fill_and_sum", [n]);
    out.textContent =
      `fill_and_sum(${n}) = ${res.returnValue}  (${bytes}B .wasm · ${res.arenaBytesUsed}B arena · ${
        res.elapsedMs.toFixed(2)
      } ms)`;
  };
  const runBytes = async () => {
    const out = byId("demo-bytes-out");
    const textEl = byId("demo-bytes-text");
    if (!out || !textEl) return;
    const { mod, bytes } = await fetchWasm("byte_scan");
    const srcBytes = new TextEncoder().encode(textEl.value);
    const upperRes = await runBytesWasm(mod, "ascii_upper", srcBytes, {
      outputKind: "bytes",
    });
    const parenRes = await runBytesWasm(mod, "count_parens", srcBytes, {
      outputKind: "scalar",
    });
    out.textContent = `ascii_upper -> "${
      new TextDecoder().decode(upperRes.outputBytes)
    }" · count_parens=${parenRes.returnI64}  (${bytes}B .wasm · ${upperRes.arenaBytesUsed}B arena)`;
  };
  const runEff = async () => {
    const out = byId("demo-eff-out");
    if (!out) return;
    const count = Math.min(16, Math.max(1, parseIntInput("demo-eff-count", 3)));
    const seed = parseIntInput("demo-eff-seed", 42);
    const { mod, bytes } = await fetchWasm("effect_logger");
    const res = await runScalarWasm(mod, "emit_sample", [count], { seed });
    out.textContent = `seed=${seed} -> io_log=[${
      res.ioLog.map((v) => v.toString()).join(", ")
    }]  (${bytes}B .wasm · clock=${res.clockReads} · rng=${res.rngDraws})`;
  };

  byId("demo-ring-btn")?.addEventListener("click", runRing);
  byId("demo-arena-btn")?.addEventListener("click", runArena);
  byId("demo-bytes-btn")?.addEventListener("click", runBytes);
  byId("demo-eff-btn")?.addEventListener("click", runEff);
  await Promise.all([runRing(), runArena(), runBytes(), runEff()]);
}

async function boot() {
  initThemeToggle();
  initTabs();
  await loadPresets();
  initCompilerPlayground();
  await runCompilerPipeline();
  await runModuleSandboxDemos();
}

boot();
