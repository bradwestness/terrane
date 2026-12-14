// Interactive Browser Playground for Terrane (terrane.westness.cc).
// Executes Terrane's real self-hosted .wasm compiler passes and Z3-verified
// example .wasm binaries directly inside the browser's WebAssembly engine.

import {
  compileWasm,
  formatAstTree,
  runBytesWasm,
  runScalarWasm,
} from "./wasm-host.js";
import { checkModuleWithWasm, formatCheckReport } from "./wasm-check.js";

const FALLBACK_PRESETS = {
  ring_math: {
    label: "ring_math.trn",
    source: `; Bounded addition proved by Z3
(module ring_math
  (fn clamp_add
    (params (val a i64) (val b i64) (val max i64))
    (eff)
    (req (and (ge a 0) (ge b 0) (gt max 0) (le a max) (le b max)))
    (ens (and (ge result 0) (le result max)))
    (ret i64)
    (body
      (let sum (add a b))
      (if (gt sum max)
        (then (ret max))
        (else (ret sum))))))
`,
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

function renderPipelineOutput(run, sizes) {
  const statusEl = byId("pg-status");
  const statsEl = byId("pg-stats");
  const outEl = byId("pg-output");
  if (!statusEl || !statsEl || !outEl) return;

  outEl.replaceChildren();
  const sizeSummary =
    `lex ${sizes.lexer}B + parse ${sizes.parser}B + check ${sizes.checker}B`;

  if (!run.parsed.ok) {
    statusEl.textContent = `Syntax error: ${run.parsed.error}`;
    statusEl.className = "pg-status pg-status-err";
    statsEl.textContent =
      `${sizeSummary} · ${run.parsed.lex.tokens.length} tokens · ${
        (run.parsed.lex.elapsedMs + run.parsed.parseElapsedMs).toFixed(2)
      } ms`;
    const pre = document.createElement("pre");
    pre.className = "pg-pre pg-pre-err";
    pre.textContent =
      `sexpr_parser.wasm rejected input:\n  ${run.parsed.error}\n\nTokens lexed before parse error: ${run.parsed.lex.tokens.length}`;
    outEl.appendChild(pre);
    return;
  }

  const check = run.check;
  if (check.ok) {
    const effs = check.effects.length > 0 ? check.effects.join(", ") : "pure";
    statusEl.textContent =
      `Check OK: ${check.fnCount} fn(s), effects=[${effs}], ${run.parsed.nodeCount} AST nodes`;
    statusEl.className = "pg-status pg-status-ok";
  } else {
    statusEl.textContent =
      `Check FAILED: ${check.diagCount} diagnostic(s) (${check.fnCount} fn(s), ${run.parsed.nodeCount} AST nodes)`;
    statusEl.className = "pg-status pg-status-err";
  }
  statsEl.textContent =
    `${sizeSummary} · ${run.parsed.lex.tokens.length} tokens · ${run.totalArenaBytes}B arena · ${
      run.totalElapsedMs.toFixed(2)
    } ms`;

  if (activeOutputView === "tokens") {
    const list = document.createElement("div");
    list.className = "token-list";
    const cap = Math.min(run.parsed.lex.tokens.length, 400);
    for (let i = 0; i < cap; i += 1) {
      const tok = run.parsed.lex.tokens[i];
      const chip = document.createElement("span");
      chip.className = `tok-chip tok-${tok.kind}`;
      chip.title =
        `${tok.kind} @ line ${tok.line}, col ${tok.col} (${tok.start}..${
          tok.start + tok.len
        })`;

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
  } else if (activeOutputView === "ast") {
    const pre = document.createElement("pre");
    pre.className = "pg-pre";
    pre.textContent = formatAstTree(run.parsed.exprs);
    outEl.appendChild(pre);
  } else {
    const pre = document.createElement("pre");
    pre.className = check.ok ? "pg-pre" : "pg-pre pg-pre-err";
    pre.textContent = formatCheckReport(check);
    outEl.appendChild(pre);
  }
}

async function runCompilerPipeline() {
  const editor = byId("pg-source");
  const statusEl = byId("pg-status");
  if (!editor || !statusEl) return;
  const seq = ++parseSeq;
  try {
    const [lexer, parser, checker] = await Promise.all([
      fetchWasm("sexpr_lexer"),
      fetchWasm("sexpr_parser"),
      fetchWasm("ir_checker"),
    ]);
    const run = await checkModuleWithWasm(
      lexer.mod,
      parser.mod,
      checker.mod,
      editor.value,
    );
    if (seq !== parseSeq) return;
    const sizes = {
      lexer: lexer.bytes,
      parser: parser.bytes,
      checker: checker.bytes,
    };
    lastPipelineResult = { run, sizes };
    renderPipelineOutput(run, sizes);
  } catch (err) {
    if (seq !== parseSeq) return;
    statusEl.textContent = `Runtime error: ${
      err instanceof Error ? err.message : String(err)
    }`;
    statusEl.className = "pg-status pg-status-err";
  }
}

function initCompilerPlayground() {
  const select = byId("pg-preset");
  const editor = byId("pg-source");
  const runBtn = byId("pg-run-btn");
  const viewBtns = document.querySelectorAll("[data-out-view]");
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
  }

  select.addEventListener("change", () => {
    const chosen = presets[select.value];
    if (chosen) {
      editor.value = chosen.source;
      runCompilerPipeline();
    }
  });

  let timer = 0;
  editor.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      runCompilerPipeline();
    }, 140);
  });

  runBtn?.addEventListener("click", () => {
    runCompilerPipeline();
  });

  for (const btn of viewBtns) {
    btn.addEventListener("click", () => {
      activeOutputView = btn.getAttribute("data-out-view") || "ast";
      for (const b of viewBtns) {
        b.classList.toggle(
          "active",
          b.getAttribute("data-out-view") === activeOutputView,
        );
      }
      if (lastPipelineResult) {
        renderPipelineOutput(
          lastPipelineResult.run,
          lastPipelineResult.sizes,
        );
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

async function runRingMathDemo() {
  const out = byId("demo-ring-out");
  if (!out) return;
  try {
    const a = Math.max(0, parseIntInput("demo-ring-a", 7));
    const b = Math.max(0, parseIntInput("demo-ring-b", 8));
    const max = Math.max(1, parseIntInput("demo-ring-max", 10));
    const { mod, bytes } = await fetchWasm("ring_math");
    const res = await runScalarWasm(mod, "clamp_add", [a, b, max]);
    out.textContent =
      `clamp_add(${a}, ${b}, ${max}) = ${res.returnValue}  (${bytes}B .wasm · pure · ${
        res.elapsedMs.toFixed(
          2,
        )
      } ms)`;
  } catch (err) {
    out.textContent = `Error: ${
      err instanceof Error ? err.message : String(err)
    }`;
  }
}

async function runArenaSumDemo() {
  const out = byId("demo-arena-out");
  if (!out) return;
  try {
    const n = Math.min(1024, Math.max(0, parseIntInput("demo-arena-n", 100)));
    const { mod, bytes } = await fetchWasm("arena_sum");
    const res = await runScalarWasm(mod, "fill_and_sum", [n]);
    out.textContent =
      `fill_and_sum(${n}) = ${res.returnValue}  (${bytes}B .wasm · ${res.arenaBytesUsed}B arena · ${
        res.elapsedMs.toFixed(
          2,
        )
      } ms)`;
  } catch (err) {
    out.textContent = `Error: ${
      err instanceof Error ? err.message : String(err)
    }`;
  }
}

async function runByteScanDemo() {
  const out = byId("demo-bytes-out");
  const textEl = byId("demo-bytes-text");
  if (!out || !textEl) return;
  try {
    const text = textEl.value;
    const { mod, bytes } = await fetchWasm("byte_scan");
    const srcBytes = new TextEncoder().encode(text);
    const upperRes = await runBytesWasm(mod, "ascii_upper", srcBytes, {
      outputKind: "bytes",
    });
    const parenRes = await runBytesWasm(mod, "count_parens", srcBytes, {
      outputKind: "scalar",
    });
    const upperText = new TextDecoder().decode(upperRes.outputBytes);
    out.textContent =
      `ascii_upper -> "${upperText}" · count_parens=${parenRes.returnI64}  (${bytes}B .wasm · ${upperRes.arenaBytesUsed}B arena)`;
  } catch (err) {
    out.textContent = `Error: ${
      err instanceof Error ? err.message : String(err)
    }`;
  }
}

async function runEffectLoggerDemo() {
  const out = byId("demo-eff-out");
  if (!out) return;
  try {
    const count = Math.min(16, Math.max(1, parseIntInput("demo-eff-count", 3)));
    const seed = parseIntInput("demo-eff-seed", 42);
    const { mod, bytes } = await fetchWasm("effect_logger");
    const res = await runScalarWasm(mod, "emit_sample", [count], { seed });
    const trace = res.ioLog.map((v) => v.toString()).join(", ");
    out.textContent =
      `seed=${seed} -> io_log=[${trace}]  (${bytes}B .wasm · clock=${res.clockReads} · rng=${res.rngDraws})`;
  } catch (err) {
    out.textContent = `Error: ${
      err instanceof Error ? err.message : String(err)
    }`;
  }
}

function initModuleDemos() {
  byId("demo-ring-btn")?.addEventListener("click", runRingMathDemo);
  byId("demo-arena-btn")?.addEventListener("click", runArenaSumDemo);
  byId("demo-bytes-btn")?.addEventListener("click", runByteScanDemo);
  byId("demo-eff-btn")?.addEventListener("click", runEffectLoggerDemo);

  // Populate initial outputs once wasm modules are available.
  runRingMathDemo();
  runArenaSumDemo();
  runByteScanDemo();
  runEffectLoggerDemo();
}

async function boot() {
  initThemeToggle();
  initTabs();
  await loadPresets();
  initCompilerPlayground();
  await runCompilerPipeline();
  initModuleDemos();
}

boot();
