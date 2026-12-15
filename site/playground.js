// Spec-First Interactive Browser Playground for Terrane (terrane.westness.cc).
// Leads with the human-authored `.trn.md` Executable Markdown spec, chains Terrane's
// self-hosted `.wasm` compiler passes + live browser `z3.wasm` proofs behind the scenes,
// tucks agent-synthesized `.trn` IR inside an optional "Under the Hood" drawer, and
// executes the verified `.wasm` binary directly in the browser—zero backend.

import { compileWasm, formatAstTree } from "./wasm-host.js";
import { compileSourceWithWasm, formatCheckReport } from "./wasm-check.js";
import {
  formatProofReport,
  formatVcSummary,
  generateVcsFromAst,
  proveQueriesWithZ3,
} from "./wasm-prove.js";
import { formatByteLimit, verifySpecPipelineWithWasm } from "./wasm-spec.js";
import { extractSpecMeta, renderSpecMarkdown } from "./markdown-render.js";
import { initFlywheel } from "./flywheel.js";
import {
  downloadCompiledWasm,
  runCompiledWasm,
  syncRunnerControls,
  syncRunnerInputVisibility,
} from "./wasm-runner.js";

const FALLBACK_PRESETS = {
  order_fsm: {
    label: "order_fsm.trn.md — Order Fulfillment Lifecycle",
    specPath: "plates/examples/order_fsm.trn.md",
    modulePath: "plates/examples/.trn/order_fsm.trn",
    spec:
      "# examples/order_fsm\n\nOrder lifecycle state machine.\n\n## Permissions\n- Only: `alloc`\n",
    source:
      "(module examples/order_fsm\n  (fn ok (params) (eff) (ret i64) (body (ret 1))))\n",
    bugKind: "checker",
    bugTitle: "Simulated capability violation",
    bugExplanation:
      "Click 'Simulate Agent Bug' to watch Terrane reject an undeclared capability.",
    buggySource:
      "(module examples/order_fsm\n  (fn ok (params) (eff) (ret i64) (body (let b (alloc 4)) (ret 0))))\n",
    defaultFn: "ok",
    mode: "scalar",
    defaultText: "",
    defaultArgs: "",
    argHint: "",
  },
};

/** @type {Record<string, { mod: WebAssembly.Module, bytes: number }>} */
const wasmCache = {};
let presets = FALLBACK_PRESETS;
let activeSpecView = "rendered"; // "rendered" | "edit" | "wit"
let activeAgentMode = "verified"; // "verified" | "buggy"
let activeHoodView = "ir"; // "ir" | "verdict" | "check" | "smt" | "ast" | "tokens"
let activeSpecText = "";
let lastPipelineResult = null;
let lastProofReport = null;
let parseSeq = 0;

function byId(id) {
  return document.getElementById(id);
}

async function fetchWasm(name) {
  if (wasmCache[name]) return wasmCache[name];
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
    if (resp.ok) presets = await resp.json();
  } catch {
    presets = FALLBACK_PRESETS;
  }
}

function initThemeToggle() {
  const btn = byId("theme-toggle");
  if (!btn) return;
  btn.addEventListener("click", () => {
    const root = document.documentElement;
    const isDark = root.getAttribute("data-theme") === "dark";
    const next = isDark ? "light" : "dark";
    root.setAttribute("data-theme", next);
    try {
      localStorage.setItem("theme", next);
    } catch {
      // Ignore private-browsing storage errors.
    }
  });
}

function getCurrentPreset() {
  const key = byId("pg-preset")?.value;
  return (key && presets[key]) || Object.values(presets)[0];
}

function renderSpecPills(specMd, specVerify, preset) {
  const pillsEl = byId("pg-spec-pills");
  if (!pillsEl) return;
  pillsEl.replaceChildren();

  const badges = [];
  if (specVerify?.spec) {
    const s = specVerify.spec;
    if (!s.ok) {
      badges.push({ text: `spec error: ${s.error}`, cls: "spec-pill-err" });
    } else {
      const capText = s.hasAllowlist
        ? `Only: ${s.allow.length > 0 ? s.allow.join(", ") : "none"}`
        : s.deny.length > 0
        ? `Deny: ${s.deny.join(", ")}`
        : "unconstrained";
      badges.push({ text: capText, cls: "spec-pill-cap" });
      if (s.maxWasmBytes !== null) {
        badges.push({
          text: `Wasm <= ${formatByteLimit(s.maxWasmBytes)}`,
          cls: "spec-pill-limit",
        });
      }
      if (s.maxArenaBytes !== null) {
        badges.push({
          text: `Memory <= ${formatByteLimit(s.maxArenaBytes)}`,
          cls: "spec-pill-limit",
        });
      }
      if (s.maxFuel !== null) {
        badges.push({
          text: `Fuel <= ${s.maxFuel.toLocaleString("en-US")}`,
          cls: "spec-pill-limit",
        });
      }
      badges.push({
        text: `${s.exportCount} fn${
          s.exportCount === 1 ? "" : "s"
        } · ${s.contractCount} contracts`,
        cls: "spec-pill-fn",
      });
      if (preset?.policyPath) {
        badges.push({
          text: `policy: ${preset.policyPath}`,
          cls: specVerify.policy?.violationCount > 0
            ? "spec-pill-err"
            : "spec-pill-policy",
        });
      }
    }
  } else {
    const meta = extractSpecMeta(specMd);
    badges.push(
      ...meta.permissions.map((p) => ({ text: p, cls: "spec-pill-cap" })),
      ...meta.limits.slice(0, 2).map((l) => ({
        text: l,
        cls: "spec-pill-limit",
      })),
      {
        text: `${meta.functions.length} fn${
          meta.functions.length === 1 ? "" : "s"
        }`,
        cls: "spec-pill-fn",
      },
    );
  }

  for (const b of badges) {
    const span = document.createElement("span");
    span.className = `spec-pill ${b.cls}`;
    span.textContent = b.text;
    pillsEl.appendChild(span);
  }
}

function renderSpecPane(preset, specVerify = null) {
  const pathEl = byId("pg-spec-path");
  const renderedEl = byId("pg-spec-rendered");
  const specEditor = byId("pg-spec-editor");
  const witEl = byId("pg-spec-wit");
  const resetBtn = byId("pg-spec-reset");
  const modPathEl = byId("pg-module-path");
  if (!preset) return;

  if (pathEl) pathEl.textContent = preset.specPath || preset.label;
  if (modPathEl) modPathEl.textContent = preset.modulePath || "agent.trn";

  const specMd = activeSpecText;
  const isDirty = specMd !== (preset.spec || "");
  if (resetBtn) resetBtn.hidden = !isDirty;

  if (renderedEl) {
    renderedEl.innerHTML = renderSpecMarkdown(specMd);
    renderedEl.hidden = activeSpecView !== "rendered";
  }
  if (specEditor) {
    if (specEditor.value !== specMd) specEditor.value = specMd;
    specEditor.hidden = activeSpecView !== "edit";
  }
  if (witEl) {
    witEl.hidden = activeSpecView !== "wit";
    if (specVerify?.wit) {
      witEl.textContent = specVerify.wit;
    } else if (specVerify?.spec && !specVerify.spec.ok) {
      witEl.textContent =
        `// orchestrator.wasm::emit_wit unavailable: ${specVerify.spec.error}`;
    } else {
      witEl.textContent = "// Generating .wit via orchestrator.wasm...";
    }
  }

  renderSpecPills(specMd, specVerify, preset);
}

function renderBugBanner(preset) {
  const banner = byId("pg-bug-banner");
  const titleEl = byId("pg-bug-title");
  const descEl = byId("pg-bug-desc");
  if (!banner || !preset) return;

  if (activeAgentMode === "buggy") {
    banner.hidden = false;
    if (titleEl) titleEl.textContent = preset.bugTitle || "Simulated Agent Bug";
    if (descEl) descEl.textContent = preset.bugExplanation || "";
  } else {
    banner.hidden = true;
  }
}

function setGateState(id, state, detail) {
  const card = byId(id);
  const detailEl = byId(`${id}-detail`);
  if (card) card.dataset.state = state;
  if (detailEl) detailEl.textContent = detail;
}

function renderHoodContent() {
  const editorWrap = byId("pg-ir-editor-wrap");
  const outEl = byId("pg-hood-output");
  if (!editorWrap || !outEl) return;

  if (activeHoodView === "ir") {
    editorWrap.hidden = false;
    outEl.hidden = true;
    return;
  }

  editorWrap.hidden = true;
  outEl.hidden = false;
  outEl.replaceChildren();

  const run = lastPipelineResult?.run;
  if (!run) return;

  if (!run.parsed.ok) {
    const pre = document.createElement("pre");
    pre.className = "pg-pre pg-pre-err";
    pre.textContent =
      `sexpr_parser.wasm rejected input:\n  ${run.parsed.error}\n\nTokens lexed before error: ${run.parsed.lex.tokens.length}`;
    outEl.appendChild(pre);
    return;
  }

  if (activeHoodView === "tokens") {
    const list = document.createElement("div");
    list.className = "token-list";
    const cap = Math.min(run.parsed.lex.tokens.length, 400);
    for (let i = 0; i < cap; i += 1) {
      const tok = run.parsed.lex.tokens[i];
      const chip = document.createElement("span");
      chip.className = `tok-chip tok-${tok.kind}`;
      chip.textContent = `${tok.kind}: ${tok.text}`;
      chip.title = `line ${tok.line}, col ${tok.col}`;
      list.appendChild(chip);
    }
    outEl.appendChild(list);
    return;
  }

  const pre = document.createElement("pre");
  if (activeHoodView === "verdict") {
    pre.className = run.specVerify?.ok ? "pg-pre" : "pg-pre pg-pre-err";
    if (run.specVerify?.verdictJson) {
      try {
        pre.textContent = JSON.stringify(
          JSON.parse(run.specVerify.verdictJson),
          null,
          2,
        );
      } catch {
        pre.textContent = run.specVerify.verdictJson;
      }
    } else if (run.specVerify?.failures?.length) {
      pre.textContent = `orchestrator.wasm verdict unavailable:\n  ${
        run.specVerify.failures.join("\n  ")
      }`;
    } else {
      pre.textContent = "orchestrator.wasm verdict not yet available.";
    }
  } else if (activeHoodView === "ast") {
    pre.className = "pg-pre";
    pre.textContent = formatAstTree(run.parsed);
  } else if (activeHoodView === "smt") {
    pre.className = "pg-pre";
    pre.textContent = run.vcs?.ok
      ? `${formatVcSummary(run.vcs)}\n\n${run.vcs.smtBundle}`
      : `smt_vcgen.wasm unavailable: ${run.vcs?.error ?? "check failed"}`;
  } else {
    pre.className = run.check.ok ? "pg-pre" : "pg-pre pg-pre-err";
    pre.textContent = formatCheckReport(run.check);
  }
  outEl.appendChild(pre);
}

function renderProofPanel(report, statusText = null, isErr = false) {
  const box = byId("pg-proof-panel");
  if (!box) return;
  if (statusText !== null) {
    box.hidden = false;
    box.className = isErr ? "pg-proof-panel pg-proof-err" : "pg-proof-panel";
    box.textContent = statusText;
    return;
  }
  if (!report) {
    box.hidden = true;
    box.textContent = "";
    return;
  }
  box.hidden = false;
  box.className = report.allProved
    ? "pg-proof-panel pg-proof-ok"
    : "pg-proof-panel pg-proof-err";
  box.textContent = formatProofReport(report);
}

function renderSpecGate(sv, preset) {
  if (!sv) {
    setGateState("gate-spec", "running", "Running spec_parser.wasm...");
    return;
  }
  if (!sv.spec.ok) {
    setGateState("gate-spec", "fail", `Spec syntax error: ${sv.spec.error}`);
    return;
  }
  if (!sv.ok) {
    setGateState("gate-spec", "fail", sv.failures[0] ?? "Boundary violation");
    return;
  }
  const s = sv.spec;
  const capSummary = s.hasAllowlist
    ? `Only: ${s.allow.length > 0 ? s.allow.join(", ") : "none"}`
    : "unconstrained";
  const polPart = preset?.policyPath ? " · _plate.trn.md OK" : "";
  const expPart = sv.exports
    ? `${sv.exports.matched}/${s.exportCount} exports`
    : `${s.exportCount} exports`;
  const budPart = s.maxWasmBytes !== null && sv.verdict
    ? ` · ${sv.verdict.wasmBytes} B <= ${formatByteLimit(s.maxWasmBytes)}`
    : "";
  setGateState(
    "gate-spec",
    "pass",
    `${s.name} · ${capSummary} · ${expPart}${budPart}${polPart}`,
  );
}

function renderPipelineGates(run, sizes) {
  const statsEl = byId("pg-stats");
  const proveBtn = byId("pg-prove-btn");
  const preset = getCurrentPreset();
  const totalCompilerBytes = sizes.lexer + sizes.parser + sizes.checker +
    sizes.vcgen + sizes.emitter + sizes.specParser + sizes.plateLinker +
    sizes.orchestrator;
  const sizeSummary = `8 / 8 self-hosted browser passes (${
    (totalCompilerBytes / 1000).toFixed(1)
  } KB .wasm total)`;

  const vcCount = run.vcs?.queries?.length ?? 0;
  if (proveBtn) proveBtn.disabled = !run.vcs?.ok || vcCount === 0;

  renderSpecPane(preset, run.specVerify);
  renderSpecGate(run.specVerify, preset);

  if (!run.parsed.ok) {
    setGateState("gate-parse", "fail", `Syntax error: ${run.parsed.error}`);
    setGateState("gate-check", "blocked", "Blocked by parse error");
    setGateState("gate-prove", "blocked", "Blocked by parse error");
    setGateState("gate-emit", "blocked", "No .wasm emitted");
    if (statsEl) statsEl.textContent = sizeSummary;
    renderProofPanel(null);
    syncRunnerControls(run, preset);
    renderHoodContent();
    return;
  }

  setGateState(
    "gate-parse",
    "pass",
    `${run.parsed.lex.tokens.length} tokens -> ${run.parsed.nodeCount} AST nodes`,
  );

  const check = run.check;
  const effs = check.effects.length > 0 ? check.effects.join(", ") : "pure";
  if (check.ok) {
    setGateState(
      "gate-check",
      "pass",
      `${check.fnCount} fn · effects=[${effs}] · 0 errors`,
    );
  } else {
    const first = check.diagnostics[0];
    setGateState(
      "gate-check",
      "fail",
      `${check.diagCount} error(s): ${first?.code ?? "CHECK"} — ${
        first?.message ?? "rejected"
      }`,
    );
    renderProofPanel(
      null,
      `ir_checker.wasm rejected the agent implementation before emission:\n${
        formatCheckReport(check)
      }`,
      true,
    );
  }

  if (lastProofReport) {
    const total = lastProofReport.total ??
      lastProofReport.results?.length ?? 0;
    const allProved = lastProofReport.allProved ??
      (lastProofReport.failed === 0);
    if (allProved) {
      setGateState(
        "gate-prove",
        "pass",
        `Z3 PROVED ${lastProofReport.proved}/${total} obligations in ${
          (lastProofReport.elapsedMs ?? 0).toFixed(0)
        } ms`,
      );
    } else {
      const items = lastProofReport.results ??
        lastProofReport.obligations ?? [];
      const firstFail = items.find((o) => o.status !== "proved");
      const witnessObj = firstFail?.witness ?? firstFail?.counterexample;
      const witness = witnessObj && Object.keys(witnessObj).length > 0
        ? ` (${JSON.stringify(witnessObj)})`
        : "";
      setGateState(
        "gate-prove",
        "fail",
        `Z3 REFUTED ${lastProofReport.failed}/${total}${witness}`,
      );
    }
  } else if (vcCount > 0) {
    setGateState(
      "gate-prove",
      activeAgentMode === "buggy" && getCurrentPreset()?.bugKind === "z3"
        ? "warn"
        : "ready",
      `${vcCount} SMT-LIB2 VC(s) ready — click "Prove Live with Z3"`,
    );
  } else {
    setGateState("gate-prove", "pass", "0 obligations (trivial)");
  }

  if (run.emitted) {
    setGateState(
      "gate-emit",
      "pass",
      `${run.emitted.wasmBytes.byteLength} B .wasm validated in ${
        run.totalElapsedMs.toFixed(1)
      } ms`,
    );
  } else {
    setGateState("gate-emit", "blocked", "Blocked by capability/static check");
  }

  if (statsEl) {
    const totalMs = run.totalElapsedMs + (run.specVerify?.elapsedMs ?? 0);
    statsEl.textContent = `${sizeSummary} · verified & compiled in ${
      totalMs.toFixed(1)
    } ms`;
  }
  if (check.ok && !lastProofReport) {
    if (run.specVerify && !run.specVerify.ok) {
      renderProofPanel(
        null,
        `Spec/Policy boundary gate rejected build:\n  ${
          run.specVerify.failures.join("\n  ")
        }`,
        true,
      );
    } else {
      renderProofPanel(null);
    }
  }
  syncRunnerControls(run, preset);
  renderHoodContent();
}

async function runLiveZ3Proofs() {
  const proveBtn = byId("pg-prove-btn");
  if (!lastPipelineResult?.run?.vcs?.queries?.length || !proveBtn) return;

  const { queries } = lastPipelineResult.run.vcs;
  proveBtn.disabled = true;
  setGateState("gate-prove", "running", "Running Z3 (Wasm) in browser...");
  renderProofPanel(
    null,
    "Loading official z3-solver WebAssembly build (first run downloads ~12 MB, cached by browser)...",
    false,
  );

  try {
    const report = await proveQueriesWithZ3(queries, (msg) => {
      setGateState("gate-prove", "running", msg);
      renderProofPanel(null, msg, false);
    });
    lastProofReport = report;
    // Refresh orchestrator.wasm JSON verdict with live Z3 proof counts
    if (lastPipelineResult?.mods) {
      const preset = getCurrentPreset();
      lastPipelineResult.run.specVerify = await verifySpecPipelineWithWasm(
        lastPipelineResult.mods,
        activeSpecText,
        byId("pg-source")?.value ?? "",
        lastPipelineResult.run,
        { policyMd: preset?.policy ?? null, proofReport: report },
      );
    }
    renderPipelineGates(lastPipelineResult.run, lastPipelineResult.sizes);
    renderProofPanel(report);
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    setGateState("gate-prove", "fail", `Z3 error: ${msg}`);
    renderProofPanel(null, `Z3-in-Wasm error:\n  ${msg}`, true);
  } finally {
    proveBtn.disabled = false;
  }
}

async function runCompilerPipeline() {
  const seq = ++parseSeq;
  const editor = byId("pg-source");
  if (!editor) return;
  const source = editor.value;
  const preset = getCurrentPreset();
  lastProofReport = null;

  try {
    const [
      lexer,
      parser,
      checker,
      vcgen,
      emitter,
      specParser,
      plateLinker,
      orchestrator,
    ] = await Promise.all([
      fetchWasm("sexpr_lexer"),
      fetchWasm("sexpr_parser"),
      fetchWasm("ir_checker"),
      fetchWasm("smt_vcgen"),
      fetchWasm("wasm_emit"),
      fetchWasm("spec_parser"),
      fetchWasm("plate_linker"),
      fetchWasm("orchestrator"),
    ]);
    if (seq !== parseSeq) return;

    const run = await compileSourceWithWasm(
      lexer.mod,
      parser.mod,
      checker.mod,
      emitter.mod,
      source,
    );
    run.vcs = run.parsed.ok
      ? await generateVcsFromAst(vcgen.mod, source, run.parsed)
      : null;

    const stage3Mods = {
      specParserMod: specParser.mod,
      plateLinkerMod: plateLinker.mod,
      orchestratorMod: orchestrator.mod,
    };
    run.specVerify = await verifySpecPipelineWithWasm(
      stage3Mods,
      activeSpecText,
      source,
      run,
      { policyMd: preset?.policy ?? null },
    );
    if (seq !== parseSeq) return;

    const sizes = {
      lexer: lexer.bytes,
      parser: parser.bytes,
      checker: checker.bytes,
      vcgen: vcgen.bytes,
      emitter: emitter.bytes,
      specParser: specParser.bytes,
      plateLinker: plateLinker.bytes,
      orchestrator: orchestrator.bytes,
    };
    lastPipelineResult = { run, sizes, mods: stage3Mods };
    renderPipelineGates(run, sizes);

    if (run.emitted && run.specVerify.ok) {
      await runCompiledWasm(run.emitted);
    }
  } catch (err) {
    if (seq !== parseSeq) return;
    setGateState(
      "gate-spec",
      "fail",
      err instanceof Error ? err.message : String(err),
    );
  }
}

function syncAgentModeButtons() {
  for (const btn of document.querySelectorAll("[data-agent-mode]")) {
    const active = btn.getAttribute("data-agent-mode") === activeAgentMode;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-pressed", String(active));
  }
}

function applyPreset(key) {
  const preset = presets[key];
  const editor = byId("pg-source");
  if (!preset || !editor) return;

  activeAgentMode = "verified";
  activeSpecText = preset.spec || "";
  syncAgentModeButtons();
  renderSpecPane(preset, null);
  renderBugBanner(preset);

  editor.value = preset.source;
  const textIn = byId("pg-exec-text");
  const argsIn = byId("pg-exec-args");
  const hintEl = byId("pg-exec-hint");
  if (textIn) textIn.value = preset.defaultText ?? "";
  if (argsIn) argsIn.value = preset.defaultArgs ?? "";
  if (hintEl) {
    hintEl.textContent = preset.argHint ?? "";
    hintEl.hidden = !preset.argHint;
  }
  runCompilerPipeline();
}

function setAgentMode(mode) {
  const preset = getCurrentPreset();
  const editor = byId("pg-source");
  if (!preset || !editor) return;
  activeAgentMode = mode;
  syncAgentModeButtons();
  renderBugBanner(preset);
  editor.value = mode === "buggy" && preset.buggySource
    ? preset.buggySource
    : preset.source;
  runCompilerPipeline();
}

function initPlaygroundControls() {
  const presetSel = byId("pg-preset");
  const editor = byId("pg-source");
  const unlockCb = byId("pg-unlock-ir");
  if (!presetSel || !editor) return;

  presetSel.replaceChildren();
  for (const [key, item] of Object.entries(presets)) {
    const opt = document.createElement("option");
    opt.value = key;
    opt.textContent = item.label;
    presetSel.appendChild(opt);
  }

  presetSel.addEventListener("change", () => applyPreset(presetSel.value));

  for (const btn of document.querySelectorAll("[data-spec-view]")) {
    btn.addEventListener("click", () => {
      activeSpecView = btn.getAttribute("data-spec-view") || "rendered";
      for (const b of document.querySelectorAll("[data-spec-view]")) {
        b.classList.toggle(
          "active",
          b.getAttribute("data-spec-view") === activeSpecView,
        );
      }
      renderSpecPane(getCurrentPreset(), lastPipelineResult?.run?.specVerify);
    });
  }

  let specDebounceTimer = null;
  const specEditor = byId("pg-spec-editor");
  specEditor?.addEventListener("input", () => {
    activeSpecText = specEditor.value;
    const resetBtn = byId("pg-spec-reset");
    if (resetBtn) {
      resetBtn.hidden = activeSpecText === (getCurrentPreset()?.spec || "");
    }
    clearTimeout(specDebounceTimer);
    specDebounceTimer = setTimeout(() => runCompilerPipeline(), 180);
  });

  byId("pg-spec-reset")?.addEventListener("click", () => {
    const preset = getCurrentPreset();
    if (!preset) return;
    activeSpecText = preset.spec || "";
    renderSpecPane(preset, null);
    runCompilerPipeline();
  });

  for (const btn of document.querySelectorAll("[data-agent-mode]")) {
    btn.addEventListener("click", () => {
      setAgentMode(btn.getAttribute("data-agent-mode") || "verified");
    });
  }

  for (const btn of document.querySelectorAll("[data-hood-view]")) {
    btn.addEventListener("click", () => {
      activeHoodView = btn.getAttribute("data-hood-view") || "ir";
      for (const b of document.querySelectorAll("[data-hood-view]")) {
        b.classList.toggle(
          "active",
          b.getAttribute("data-hood-view") === activeHoodView,
        );
      }
      renderHoodContent();
    });
  }

  unlockCb?.addEventListener("change", () => {
    editor.readOnly = !unlockCb.checked;
    editor.classList.toggle("pg-editor-unlocked", unlockCb.checked);
  });

  let debounceTimer = null;
  editor.addEventListener("input", () => {
    if (editor.readOnly) return;
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => runCompilerPipeline(), 180);
  });

  byId("pg-prove-btn")?.addEventListener("click", runLiveZ3Proofs);
  byId("pg-download-btn")?.addEventListener("click", () => {
    downloadCompiledWasm(
      lastPipelineResult?.run?.emitted?.wasmBytes,
      byId("pg-preset")?.value,
    );
  });
  byId("pg-exec-fn")?.addEventListener("change", () => {
    syncRunnerInputVisibility();
    runCompiledWasm(lastPipelineResult?.run?.emitted);
  });
  byId("pg-exec-btn")?.addEventListener("click", () => {
    runCompiledWasm(lastPipelineResult?.run?.emitted);
  });

  const firstKey = Object.keys(presets)[0];
  if (firstKey) {
    presetSel.value = firstKey;
    applyPreset(firstKey);
  }
}

async function boot() {
  initThemeToggle();
  initFlywheel();
  await loadPresets();
  initPlaygroundControls();
}

boot();
