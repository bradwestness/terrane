// Live in-browser `.wasm` execution controls and download helper for the Terrane playground.

import { runBytesWasm, runScalarWasm } from "./wasm-host.js";

function byId(id) {
  return document.getElementById(id);
}

/** @param {string} fnName */
export function inferFnMode(fnName) {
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

function parseIntInput(id, fallback) {
  const raw = byId(id)?.value ?? "";
  const parsed = Number.parseInt(raw, 10);
  return Number.isFinite(parsed) ? parsed : fallback;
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

export function syncRunnerInputVisibility() {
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

export function syncRunnerControls(run, preset) {
  const runner = byId("pg-runner");
  const blockedEl = byId("pg-runner-blocked");
  const fnSel = byId("pg-exec-fn");
  const dlBtn = byId("pg-download-btn");
  if (!runner || !fnSel || !dlBtn) return;

  if (!run.emitted) {
    runner.hidden = true;
    if (blockedEl) {
      blockedEl.hidden = false;
      blockedEl.textContent =
        "Execution blocked: static check failed, so zero .wasm bytes were emitted.";
    }
    dlBtn.disabled = true;
    return;
  }

  if (run.specVerify && !run.specVerify.ok) {
    runner.hidden = true;
    if (blockedEl) {
      blockedEl.hidden = false;
      blockedEl.textContent = `Execution blocked by Spec/Policy gate: ${
        run.specVerify.failures[0] ?? "boundary check failed"
      }`;
    }
    dlBtn.disabled = true;
    return;
  }

  runner.hidden = false;
  if (blockedEl) blockedEl.hidden = true;
  dlBtn.disabled = false;

  const fnWrap = byId("pg-exec-fn-wrap");
  const seedWrap = byId("pg-exec-seed-wrap");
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
  } else if (
    preset?.defaultFn && run.emitted.exports.includes(preset.defaultFn)
  ) {
    fnSel.value = preset.defaultFn;
  }
  if (fnWrap) fnWrap.hidden = run.emitted.exports.length <= 1;
  if (seedWrap) seedWrap.hidden = !preset?.showSeed;
  syncRunnerInputVisibility();
}

export async function runCompiledWasm(emitted) {
  const out = byId("pg-exec-out");
  const fnName = byId("pg-exec-fn")?.value ?? "";
  if (!out || !emitted || !fnName) return;

  const { mod, wasmBytes } = emitted;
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
          `${fnName}(...) => "${decoded}"\n(self-compiled ${wasmBytes.byteLength} B .wasm · ${res.arenaBytesUsed} B arena · ${
            res.elapsedMs.toFixed(2)
          } ms)`;
      } else {
        out.textContent =
          `${fnName}(...) => ${res.returnI64}\n(self-compiled ${wasmBytes.byteLength} B .wasm · ${
            res.elapsedMs.toFixed(2)
          } ms)`;
      }
      return;
    }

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
    const asyncPart = res.asyncCancellations > 0 || res.virtualElapsedMs > 0n
      ? ` · virtual_clock=+${res.virtualElapsedMs}ms · cancelled=${res.asyncCancellations}`
      : "";
    const retText = mode.out === "bytes" && res.outputBytes
      ? JSON.stringify(new TextDecoder().decode(res.outputBytes))
      : `${res.returnValue ?? "unit"}`;
    out.textContent = `${stdoutPrefix}${fnName}(${
      args.join(", ")
    }) => ${retText}${ioPart}${asyncPart}\n(self-compiled ${wasmBytes.byteLength} B .wasm · ${res.arenaBytesUsed} B arena · ${
      res.elapsedMs.toFixed(2)
    } ms)`;
  } catch (err) {
    out.textContent = `Execution error: ${
      err instanceof Error ? err.message : String(err)
    }`;
  }
}

export function downloadCompiledWasm(wasmBytes, moduleKey) {
  if (!wasmBytes) return;
  const blob = new Blob([wasmBytes], { type: "application/wasm" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${moduleKey || "terrane_module"}.wasm`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}
