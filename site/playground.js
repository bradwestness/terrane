// Spec-First Interactive Browser Playground for Terrane (terrane.westness.cc).
// Leads with the human-authored `.trn.v.md` VerifiedMark spec, chains Terrane's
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
import { renderSpecMarkdown } from "./markdown-render.js";
import {
  downloadCompiledWasm,
  runCompiledWasm,
  syncRunnerControls,
  syncRunnerInputVisibility,
} from "./wasm-runner.js";
import {
  decodePlaygroundHash,
  encodePlaygroundHash,
} from "./playground-permalink.js";
import {
  extractDiagnostics,
  highlightSmt2,
  highlightSpecMarkdown,
  highlightTrnFromTokens,
  highlightWit,
} from "./wasm-syntax.js";

const FALLBACK_PRESETS = {
  order_fsm: {
    label: "order_fsm.trn.v.md — Order Fulfillment Lifecycle",
    specPath: "examples/snippets/order_fsm.trn.v.md",
    modulePath: "examples/snippets/.trn/order_fsm.trn",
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
let activeSpecView = "rendered"; // "rendered" | "edit" | "split"
let activeAgentMode = "verified"; // "verified" | "buggy"
let activeHoodView = "passes"; // "passes" | "ir" | "wit" | "smt" | "verdict" | "ast" | "tokens"
let activeSpecText = "";
let lastPipelineResult = null;
let lastProofReport = null;
let parseSeq = 0;
let shareResetTimer = null;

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

function syncBackdropScroll(ta, backdrop) {
  if (!ta || !backdrop) return;
  backdrop.scrollTop = ta.scrollTop;
  backdrop.scrollLeft = ta.scrollLeft;
}

function selectLineInTextarea(ta, backdrop, lineNo, colNo = 1) {
  if (!ta) return;
  const lines = ta.value.split("\n");
  const idx = Math.max(0, Math.min(lines.length - 1, (lineNo || 1) - 1));
  let offset = 0;
  for (let i = 0; i < idx; i += 1) offset += lines[i].length + 1;
  const lineLen = lines[idx]?.length ?? 0;
  const colOff = Math.max(0, Math.min(lineLen, (colNo || 1) - 1));
  ta.focus();
  ta.setSelectionRange(offset + colOff, offset + lineLen);
  const linePx = parseFloat(getComputedStyle(ta).lineHeight) || 19.5;
  ta.scrollTop = Math.max(0, idx * linePx - ta.clientHeight * 0.35);
  syncBackdropScroll(ta, backdrop);
}

function jumpToDiagnostic(diag) {
  if (!diag) return;
  const preset = getCurrentPreset();
  if (diag.target === "spec") {
    if (activeSpecView === "rendered") {
      activeSpecView = "edit";
      renderSpecPane(preset);
    }
    selectLineInTextarea(
      byId("pg-spec-editor"),
      byId("pg-spec-backdrop"),
      diag.line,
      diag.col,
    );
  } else {
    if (activeSpecView !== "split") {
      activeSpecView = "split";
      renderSpecPane(preset);
    }
    selectLineInTextarea(
      byId("pg-source"),
      byId("pg-source-backdrop"),
      diag.line,
      diag.col,
    );
  }
}

function renderDiagnosticsBar(diags) {
  const box = byId("pg-diag-list");
  if (!box) return;
  box.replaceChildren();
  if (!diags || diags.length === 0) {
    box.hidden = true;
    return;
  }
  box.hidden = false;
  for (const diag of diags.slice(0, 6)) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "pg-diag-item";
    btn.title = `Jump to ${
      diag.target === "spec" ? ".trn.v.md" : ".trn"
    } line ${diag.line}:${diag.col}`;

    const loc = document.createElement("code");
    loc.className = "pg-diag-loc";
    loc.textContent = `${
      diag.target === "spec" ? "spec" : ".trn"
    }:${diag.line}:${diag.col}`;

    const stage = document.createElement("span");
    stage.className = "pg-diag-stage";
    stage.textContent = diag.code || diag.stage;

    const msg = document.createElement("span");
    msg.className = "pg-diag-msg";
    msg.textContent = diag.message;

    btn.append(loc, stage, msg);
    btn.addEventListener("click", () => jumpToDiagnostic(diag));
    box.appendChild(btn);
  }
}

function syncCodeBackdrops(
  run = lastPipelineResult?.run,
  proofReport = lastProofReport,
) {
  const specTa = byId("pg-spec-editor");
  const diags = extractDiagnostics(
    run,
    proofReport,
    specTa?.value ?? activeSpecText,
  );
  const specErrLines = new Set();
  const irErrLines = new Set();
  for (const d of diags) {
    if (d.target === "spec" && d.line > 0) specErrLines.add(d.line);
    if (d.target === "ir" && d.line > 0) irErrLines.add(d.line);
  }

  const specBackdrop = byId("pg-spec-backdrop");
  if (specTa && specBackdrop) {
    specBackdrop.innerHTML = highlightSpecMarkdown(specTa.value, specErrLines);
    syncBackdropScroll(specTa, specBackdrop);
  }

  const irTa = byId("pg-source");
  const irBackdrop = byId("pg-source-backdrop");
  if (irTa && irBackdrop) {
    const tokens = run?.parsed?.lex?.tokens ?? null;
    irBackdrop.innerHTML = highlightTrnFromTokens(
      irTa.value,
      tokens,
      irErrLines,
    );
    syncBackdropScroll(irTa, irBackdrop);
  }

  renderDiagnosticsBar(diags);
}

function syncSplitEditorPlacement() {
  const editor = byId("pg-source");
  const sourceWrap = byId("pg-source-wrap");
  const splitSlot = byId("pg-split-ir-slot");
  const hoodWrap = byId("pg-ir-editor-wrap");
  const workflow = byId("pg-workflow");
  const splitGrid = byId("pg-split-grid");
  const splitSpecHead = byId("pg-split-spec-head");
  const splitIrCol = byId("pg-split-ir-col");
  const unlockCb = byId("pg-unlock-ir");
  const isSplit = activeSpecView === "split";

  if (workflow) workflow.classList.toggle("pg-workflow-split", isSplit);
  if (splitGrid) {
    splitGrid.dataset.split = isSplit ? "true" : "false";
    splitGrid.hidden = activeSpecView === "rendered";
  }
  if (splitSpecHead) splitSpecHead.hidden = !isSplit;
  if (splitIrCol) splitIrCol.hidden = !isSplit;

  const moveEl = sourceWrap || editor;
  if (editor && moveEl && splitSlot && hoodWrap) {
    if (isSplit) {
      if (moveEl.parentElement !== splitSlot) splitSlot.appendChild(moveEl);
      editor.readOnly = false;
      editor.classList.add("pg-editor-unlocked");
      sourceWrap?.classList.add("is-unlocked");
    } else {
      if (moveEl.parentElement !== hoodWrap) hoodWrap.appendChild(moveEl);
      const unlocked = Boolean(unlockCb?.checked);
      editor.readOnly = !unlocked;
      editor.classList.toggle("pg-editor-unlocked", unlocked);
      sourceWrap?.classList.toggle("is-unlocked", unlocked);
    }
  }

  for (const b of document.querySelectorAll("[data-spec-view]")) {
    b.classList.toggle(
      "active",
      b.getAttribute("data-spec-view") === activeSpecView,
    );
  }
  syncCodeBackdrops();
}

function renderSpecPane(preset) {
  const pathEl = byId("pg-spec-path");
  const renderedEl = byId("pg-spec-rendered");
  const specEditor = byId("pg-spec-editor");
  const resetBtn = byId("pg-spec-reset");
  const modPathEl = byId("pg-module-path");
  if (!preset) return;

  if (pathEl) {
    const fullPath = preset.specPath || preset.label;
    pathEl.textContent = fullPath.split("/").pop() || fullPath;
    pathEl.title = fullPath;
  }
  if (modPathEl) modPathEl.textContent = preset.modulePath || "agent.trn";

  const specMd = activeSpecText;
  const isDirty = specMd !== (preset.spec || "");
  if (resetBtn) resetBtn.hidden = !isDirty;

  if (renderedEl) {
    renderedEl.innerHTML = renderSpecMarkdown(specMd);
    renderedEl.hidden = activeSpecView !== "rendered";
  }
  if (specEditor && specEditor.value !== specMd) {
    specEditor.value = specMd;
  }
  syncSplitEditorPlacement();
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

function setChipState(id, state, label) {
  const chip = byId(id);
  if (!chip) return;
  chip.dataset.state = state;
  if (label !== undefined) chip.textContent = label;
}

function setVerdict(state, title, summary) {
  const card = byId("pg-verdict-card");
  const titleEl = byId("pg-verdict-title");
  const summaryEl = byId("pg-verdict-summary");
  if (card) card.dataset.state = state;
  if (titleEl) titleEl.textContent = title;
  if (summaryEl) summaryEl.textContent = summary;
}

function renderHoodContent() {
  const passesWrap = byId("pg-passes-wrap");
  const editorWrap = byId("pg-ir-editor-wrap");
  const unlockWrap = byId("pg-unlock-wrap");
  const outEl = byId("pg-hood-output");
  if (!editorWrap || !outEl) return;

  if (unlockWrap) unlockWrap.hidden = activeHoodView !== "ir";

  if (activeHoodView === "passes") {
    if (passesWrap) passesWrap.hidden = false;
    editorWrap.hidden = true;
    outEl.hidden = true;
    return;
  }

  if (passesWrap) passesWrap.hidden = true;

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

  if (activeHoodView === "wit") {
    const pre = document.createElement("pre");
    pre.className = "pg-pre";
    if (run.specVerify?.wit) {
      pre.innerHTML = highlightWit(run.specVerify.wit);
    } else if (run.specVerify?.spec && !run.specVerify.spec.ok) {
      pre.className = "pg-pre pg-pre-err";
      pre.textContent =
        `// orchestrator.wasm::emit_wit unavailable: ${run.specVerify.spec.error}`;
    } else {
      pre.textContent = "// Generating .wit via orchestrator.wasm...";
    }
    outEl.appendChild(pre);
    return;
  }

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
    if (run.vcs?.ok) {
      pre.innerHTML = highlightSmt2(
        `${formatVcSummary(run.vcs)}\n\n${run.vcs.smtBundle}`,
      );
    } else {
      pre.textContent = `smt_vcgen.wasm unavailable: ${
        run.vcs?.error ?? "check failed"
      }`;
    }
  } else {
    pre.className = run.check.ok ? "pg-pre" : "pg-pre pg-pre-err";
    pre.textContent = formatCheckReport(run.check);
  }
  outEl.appendChild(pre);
}

function renderWitnessCard(report) {
  const card = byId("pg-witness-card");
  const titleEl = byId("pg-witness-title");
  const pillsEl = byId("pg-witness-pills");
  if (!card || !pillsEl) return;

  if (!report || report.allProved) {
    card.hidden = true;
    pillsEl.replaceChildren();
    return;
  }
  const items = report.results ?? report.obligations ?? [];
  const firstFail = items.find((o) => o.status !== "proved");
  if (!firstFail) {
    card.hidden = true;
    pillsEl.replaceChildren();
    return;
  }
  const witnessObj = firstFail.witness ?? firstFail.counterexample ?? {};
  const entries = Object.entries(witnessObj);
  if (titleEl) {
    const fnLabel = firstFail.function ? `${firstFail.function} · ` : "";
    const kindLabel = firstFail.kind || "contract";
    titleEl.textContent = `Z3 Counterexample (${fnLabel}${kindLabel})`;
  }
  pillsEl.replaceChildren();
  if (entries.length > 0) {
    for (const [k, v] of entries) {
      const pill = document.createElement("span");
      pill.className = "pg-witness-pill";
      pill.textContent = `${k} = ${v}`;
      pillsEl.appendChild(pill);
    }
  } else {
    const pill = document.createElement("span");
    pill.className = "pg-witness-pill";
    pill.textContent = `refuted at line ${firstFail.line ?? "?"}`;
    pillsEl.appendChild(pill);
  }
  card.hidden = false;
}

function renderProofPanel(report, statusText = null, isErr = false) {
  const box = byId("pg-proof-panel");
  if (!box) return;
  if (statusText !== null) {
    renderWitnessCard(null);
    box.hidden = false;
    box.className = isErr ? "pg-proof-panel pg-proof-err" : "pg-proof-panel";
    box.textContent = statusText;
    return;
  }
  if (!report) {
    renderWitnessCard(null);
    box.hidden = true;
    box.textContent = "";
    return;
  }
  renderWitnessCard(report);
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
  const polPart = preset?.policyPath ? " · _plate.trn.v.md OK" : "";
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

  renderSpecPane(preset);
  renderSpecGate(run.specVerify, preset);

  const specOk = Boolean(run.specVerify?.ok);
  setChipState(
    "chip-spec",
    !run.specVerify ? "running" : specOk ? "pass" : "fail",
    specOk ? "Spec OK" : "Spec failed",
  );

  if (!run.parsed.ok) {
    setGateState("gate-parse", "fail", `Syntax error: ${run.parsed.error}`);
    setGateState("gate-check", "blocked", "Blocked by parse error");
    setGateState("gate-prove", "blocked", "Blocked by parse error");
    setGateState("gate-emit", "blocked", "No .wasm emitted");
    setChipState("chip-check", "fail", "Parse error");
    setChipState("chip-prove", "blocked", "Z3 blocked");
    setChipState("chip-emit", "blocked", "No .wasm");
    setVerdict("fail", "Blocked: syntax error", run.parsed.error);
    if (statsEl) statsEl.textContent = sizeSummary;
    renderProofPanel(null);
    syncRunnerControls(run, preset);
    renderHoodContent();
    syncCodeBackdrops(run, null);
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
    setChipState("chip-check", "pass", `Only: ${effs}`);
  } else {
    const first = check.diagnostics[0];
    setGateState(
      "gate-check",
      "fail",
      `${check.diagCount} error(s): ${first?.code ?? "CHECK"} — ${
        first?.message ?? "rejected"
      }`,
    );
    setChipState("chip-check", "fail", "Capabilities failed");
    renderProofPanel(
      null,
      `ir_checker.wasm rejected the agent implementation before emission:\n${
        formatCheckReport(check)
      }`,
      true,
    );
  }

  let z3State = "ready";
  let z3Chip = "Z3 ready";
  if (lastProofReport) {
    const total = lastProofReport.total ??
      lastProofReport.results?.length ?? 0;
    const allProved = lastProofReport.allProved ??
      (lastProofReport.failed === 0);
    if (allProved) {
      z3State = "pass";
      z3Chip = `Z3 ${lastProofReport.proved}/${total} proved`;
      setGateState(
        "gate-prove",
        "pass",
        `Z3 PROVED ${lastProofReport.proved}/${total} obligations in ${
          (lastProofReport.elapsedMs ?? 0).toFixed(0)
        } ms`,
      );
    } else {
      z3State = "fail";
      z3Chip = `Z3 ${lastProofReport.failed}/${total} refuted`;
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
    z3State = activeAgentMode === "buggy" && preset?.bugKind === "z3"
      ? "warn"
      : "ready";
    z3Chip = `${vcCount} Z3 check${vcCount === 1 ? "" : "s"} ready`;
    setGateState(
      "gate-prove",
      z3State,
      `${vcCount} SMT-LIB2 VC(s) ready — click "Prove with Z3"`,
    );
  } else {
    z3State = "pass";
    z3Chip = "Z3 0 VCs";
    setGateState("gate-prove", "pass", "0 obligations (trivial)");
  }
  setChipState("chip-prove", z3State, z3Chip);

  if (run.emitted) {
    setGateState(
      "gate-emit",
      "pass",
      `${run.emitted.wasmBytes.byteLength} B .wasm validated in ${
        run.totalElapsedMs.toFixed(1)
      } ms`,
    );
    setChipState(
      "chip-emit",
      "pass",
      `${run.emitted.wasmBytes.byteLength} B .wasm`,
    );
  } else {
    setGateState("gate-emit", "blocked", "Blocked by capability/static check");
    setChipState("chip-emit", "blocked", "No .wasm");
  }

  // Summarize overall verdict cleanly in one card
  if (!check.ok) {
    const first = check.diagnostics[0];
    setVerdict(
      "fail",
      "Blocked before emission",
      `${first?.code ?? "CHECK"}: ${
        first?.message ?? "Static/capability check failed"
      }`,
    );
  } else if (run.specVerify && !run.specVerify.ok) {
    setVerdict(
      "fail",
      "Blocked by spec boundary",
      run.specVerify.failures[0] ?? "Spec or policy boundary violated",
    );
  } else if (
    lastProofReport &&
    !(lastProofReport.allProved ?? (lastProofReport.failed === 0))
  ) {
    setVerdict(
      "fail",
      "Refuted by Z3 formal proof",
      `Z3 found a concrete counterexample violating the spec contract.`,
    );
  } else if (lastProofReport) {
    setVerdict(
      "pass",
      "Verified & formally proved",
      `All ${lastProofReport.proved} Z3 obligations proved · ${
        run.emitted?.wasmBytes.byteLength ?? 0
      } B .wasm ready to run.`,
    );
  } else if (activeAgentMode === "buggy" && preset?.bugKind === "z3") {
    setVerdict(
      "warn",
      "Contract bug injected — click Prove with Z3",
      `Static checks passed, but ${vcCount} Z3 contract obligation(s) are ready to refute the bug.`,
    );
  } else {
    setVerdict(
      "pass",
      "Checks passed — ready to prove & run",
      `${run.emitted?.wasmBytes.byteLength ?? 0} B .wasm compiled in ${
        run.totalElapsedMs.toFixed(1)
      } ms · click Prove with Z3 for live SMT proofs.`,
    );
  }

  if (statsEl) {
    const totalMs = run.totalElapsedMs + (run.specVerify?.elapsedMs ?? 0);
    statsEl.textContent = `100% in-browser · ${sizeSummary} · ${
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
  syncCodeBackdrops(run, lastProofReport);
}

async function runLiveZ3Proofs() {
  const proveBtn = byId("pg-prove-btn");
  if (!lastPipelineResult?.run?.vcs?.queries?.length || !proveBtn) return;

  const { queries } = lastPipelineResult.run.vcs;
  proveBtn.disabled = true;
  setGateState("gate-prove", "running", "Running Z3 (Wasm) in browser...");
  setChipState("chip-prove", "running", "Running Z3...");
  setVerdict(
    "running",
    "Running Z3 in browser...",
    "Solving SMT-LIB2 obligations with z3.wasm.",
  );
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
  renderSpecPane(preset);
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

async function applyOneClickFix(reproveWithZ3 = false) {
  const preset = getCurrentPreset();
  const editor = byId("pg-source");
  if (!preset || !editor) return;
  activeAgentMode = "verified";
  syncAgentModeButtons();
  renderBugBanner(preset);
  editor.value = preset.source;
  await runCompilerPipeline();
  if (reproveWithZ3 && lastPipelineResult?.run?.vcs?.queries?.length) {
    await runLiveZ3Proofs();
  }
}

async function shareCurrentPermalink() {
  const presetKey = byId("pg-preset")?.value || Object.keys(presets)[0] || "";
  const preset = presets[presetKey] || null;
  const shareBtn = byId("pg-share-btn");
  const shareLabel = byId("pg-share-label");
  try {
    const hash = await encodePlaygroundHash(
      {
        preset: presetKey,
        mode: activeAgentMode,
        split: activeSpecView === "split",
        spec: activeSpecText,
        source: byId("pg-source")?.value ?? "",
        args: byId("pg-exec-args")?.value ?? "",
        text: byId("pg-exec-text")?.value ?? "",
        fn: byId("pg-exec-fn")?.value ?? "",
      },
      preset,
    );
    const loc = globalThis.location;
    const nextUrl = `${loc.origin}${loc.pathname}${loc.search}${hash}`;
    globalThis.history.replaceState(null, "", hash);
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(nextUrl).catch(() => {});
    }
    if (shareBtn && shareLabel) {
      shareBtn.classList.add("copied");
      shareLabel.textContent = "Link copied";
      clearTimeout(shareResetTimer);
      shareResetTimer = setTimeout(() => {
        shareBtn.classList.remove("copied");
        shareLabel.textContent = "Share";
      }, 2200);
    }
  } catch (err) {
    if (shareLabel) {
      shareLabel.textContent = err instanceof Error ? "Too large" : "Error";
    }
  }
}

async function applyHashStateIfPresent() {
  const decoded = await decodePlaygroundHash(globalThis.location.hash);
  if (!decoded) return false;
  const presetKey = presets[decoded.preset]
    ? decoded.preset
    : Object.keys(presets)[0];
  const preset = presets[presetKey];
  const presetSel = byId("pg-preset");
  const editor = byId("pg-source");
  if (!preset || !presetSel || !editor) return false;

  presetSel.value = presetKey;
  activeAgentMode = decoded.mode === "buggy" ? "buggy" : "verified";
  activeSpecView = decoded.split ? "split" : "rendered";
  activeSpecText = decoded.spec ?? (preset.spec || "");
  syncAgentModeButtons();
  renderSpecPane(preset);
  renderBugBanner(preset);

  editor.value = decoded.source ??
    (activeAgentMode === "buggy" && preset.buggySource
      ? preset.buggySource
      : preset.source);
  const textIn = byId("pg-exec-text");
  const argsIn = byId("pg-exec-args");
  const hintEl = byId("pg-exec-hint");
  if (textIn) textIn.value = decoded.text ?? (preset.defaultText ?? "");
  if (argsIn) argsIn.value = decoded.args ?? (preset.defaultArgs ?? "");
  if (hintEl) {
    hintEl.textContent = preset.argHint ?? "";
    hintEl.hidden = !preset.argHint;
  }
  await runCompilerPipeline();
  const fnSel = byId("pg-exec-fn");
  if (decoded.fn && fnSel) {
    const hasOpt = [...fnSel.options].some((o) => o.value === decoded.fn);
    if (hasOpt) {
      fnSel.value = decoded.fn;
      syncRunnerInputVisibility();
      await runCompiledWasm(lastPipelineResult?.run?.emitted);
    }
  }
  return true;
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
      renderSpecPane(getCurrentPreset());
    });
  }

  byId("pg-share-btn")?.addEventListener("click", shareCurrentPermalink);
  byId("pg-fix-btn")?.addEventListener("click", () => {
    applyOneClickFix(Boolean(lastProofReport));
  });

  let specDebounceTimer = null;
  const specEditor = byId("pg-spec-editor");
  const specBackdrop = byId("pg-spec-backdrop");
  const irBackdrop = byId("pg-source-backdrop");
  specEditor?.addEventListener("scroll", () => {
    syncBackdropScroll(specEditor, specBackdrop);
  });
  editor.addEventListener("scroll", () => {
    syncBackdropScroll(editor, irBackdrop);
  });
  specEditor?.addEventListener("input", () => {
    activeSpecText = specEditor.value;
    syncCodeBackdrops(null, null);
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
    renderSpecPane(preset);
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
    byId("pg-source-wrap")?.classList.toggle("is-unlocked", unlockCb.checked);
  });

  let debounceTimer = null;
  editor.addEventListener("input", () => {
    if (editor.readOnly) return;
    syncCodeBackdrops(null, null);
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

  globalThis.addEventListener("hashchange", () => {
    applyHashStateIfPresent();
  });

  applyHashStateIfPresent().then((restored) => {
    if (!restored) {
      const firstKey = Object.keys(presets)[0];
      if (firstKey) {
        presetSel.value = firstKey;
        applyPreset(firstKey);
      }
    }
  });
}

async function boot() {
  initThemeToggle();
  await loadPresets();
  initPlaygroundControls();
}

boot();
