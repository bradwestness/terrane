// Pinned Scrollytelling & Interactive Agent Inner-Loop Flywheel controller.
// Keeps the flywheel dial + active narrative card locked in the viewport across both
// mobile and desktop while scrolling down scrubs through all 5 stages (or tapping
// Next / Prev / nodes / dots glides smoothly to that stage without losing the dial).

const STEP_META = [
  {
    index: 0,
    label: "Human Spec",
    tool: ".trn.md",
    caption: "Define what, never how",
    innerLoop: false,
  },
  {
    index: 1,
    label: "Agent Patch",
    tool: "terrane_graph_put",
    caption: "Agent writes canonical .trn",
    innerLoop: true,
  },
  {
    index: 2,
    label: "Static Oracle",
    tool: "terrane_check",
    caption: "Types, ownership & caps",
    innerLoop: true,
  },
  {
    index: 3,
    label: "Z3 Proof Loop",
    tool: "terrane_prove",
    caption: "Counterexample -> auto-fix",
    innerLoop: true,
  },
  {
    index: 4,
    label: "Verified Wasm",
    tool: "terrane_run",
    caption: "Ship without reading .trn",
    innerLoop: false,
  },
];

// Full circumference of the main SVG flywheel orbit (r = 152)
const ORBIT_RADIUS = 152;
const ORBIT_CIRC = 2 * Math.PI * ORBIT_RADIUS;

/**
 * Pure scrollytelling progress calculation for a pinned sticky stage inside a tall runway.
 * Returns normalized scroll progress `progress` in [0, 1], active step index `step` in
 * [0, stepCount - 1], and whether sticky runway scrolling is active (`pinnedRunway`).
 */
export function computeScrollyState(
  runwayTop,
  runwayHeight,
  stageHeight,
  stickyTop,
  stepCount = STEP_META.length,
) {
  const maxStep = Math.max(1, stepCount - 1);
  const scrollable = runwayHeight - stageHeight;
  if (scrollable <= 4) {
    return { progress: 0, step: 0, pinnedRunway: false };
  }
  const raw = (stickyTop - runwayTop) / scrollable;
  const progress = Math.max(0, Math.min(1, raw));
  const step = Math.max(0, Math.min(maxStep, Math.round(progress * maxStep)));
  return { progress, step, pinnedRunway: true };
}

/**
 * Computes the document `scrollY` that centers step `idx` cleanly inside the pinned
 * scrollytelling runway so the sticky stage never leaves the viewport.
 */
export function targetScrollYForStep(
  idx,
  runwayDocTop,
  runwayHeight,
  stageHeight,
  stickyTop,
  stepCount = STEP_META.length,
) {
  const maxStep = Math.max(1, stepCount - 1);
  const clamped = Math.max(0, Math.min(maxStep, idx));
  const scrollable = Math.max(0, runwayHeight - stageHeight);
  const frac = clamped / maxStep;
  return Math.round(runwayDocTop - stickyTop + frac * scrollable);
}

export function initFlywheel() {
  const section = document.getElementById("flywheel");
  const runway = document.getElementById("fw-runway");
  const stage = document.getElementById("fw-stage");
  if (!section || !runway || !stage) return;

  const cards = Array.from(section.querySelectorAll("[data-fw-step]"));
  const nodes = Array.from(section.querySelectorAll("[data-fw-node]"));
  const dots = Array.from(section.querySelectorAll("[data-fw-dot]"));
  const arc = document.getElementById("fw-progress-arc");
  const rotor = document.getElementById("fw-rotor");
  const innerArc = document.getElementById("fw-inner-loop");
  const progressBar = document.getElementById("fw-progress-bar");
  const hubStep = document.getElementById("fw-hub-step");
  const hubTitle = document.getElementById("fw-hub-title");
  const hubTool = document.getElementById("fw-hub-tool");
  const hubCaption = document.getElementById("fw-hub-caption");
  const prevBtn = document.getElementById("fw-prev");
  const nextBtn = document.getElementById("fw-next");
  const topbar = document.querySelector(".topbar");

  if (cards.length === 0) return;

  let activeIndex = 0;

  if (arc) {
    arc.setAttribute("stroke-dasharray", `${ORBIT_CIRC.toFixed(1)}`);
  }

  function getStickyTop() {
    const h = topbar ? Math.round(topbar.getBoundingClientRect().height) : 58;
    document.documentElement.style.setProperty("--topbar-h", `${h}px`);
    return h;
  }

  function applyStep(idx, progressFrac = null) {
    const maxStep = STEP_META.length - 1;
    const clamped = Math.max(0, Math.min(maxStep, idx));
    activeIndex = clamped;
    const meta = STEP_META[clamped];

    for (let i = 0; i < cards.length; i += 1) {
      const isCurrent = i === clamped;
      cards[i].classList.toggle("active", isCurrent);
      cards[i].classList.toggle("past", i < clamped);
      cards[i].classList.toggle("future", i > clamped);
      cards[i].setAttribute("aria-hidden", String(!isCurrent));
    }

    for (let i = 0; i < nodes.length; i += 1) {
      const isCurrent = i === clamped;
      nodes[i].classList.toggle("active", isCurrent);
      nodes[i].classList.toggle("completed", i < clamped);
      nodes[i].setAttribute("aria-pressed", String(isCurrent));
    }

    for (let i = 0; i < dots.length; i += 1) {
      dots[i].classList.toggle("active", i === clamped);
      dots[i].setAttribute("aria-current", i === clamped ? "step" : "false");
    }

    const p = progressFrac !== null
      ? Math.max(0, Math.min(1, progressFrac))
      : clamped / maxStep;

    // Arc fills from 20% (Step 1) to 100% (Step 5); rotor orbits 0deg -> 288deg (72deg per node).
    const arcFill = 0.2 + p * 0.8;
    if (arc) {
      const offset = ORBIT_CIRC * (1 - arcFill);
      arc.style.strokeDashoffset = `${offset.toFixed(1)}`;
    }
    if (rotor) {
      const deg = p * 288;
      rotor.style.transform = `rotate(${deg.toFixed(1)}deg)`;
    }
    if (progressBar) {
      progressBar.style.transform = `scaleX(${arcFill.toFixed(4)})`;
    }
    if (innerArc) {
      innerArc.classList.toggle("pulse", meta.innerLoop);
    }

    if (hubStep) hubStep.textContent = `STEP 0${clamped + 1} / 05`;
    if (hubTitle) hubTitle.textContent = meta.label;
    if (hubTool) hubTool.textContent = meta.tool;
    if (hubCaption) hubCaption.textContent = meta.caption;

    if (prevBtn) prevBtn.disabled = clamped === 0;
    if (nextBtn) nextBtn.disabled = clamped === maxStep;
  }

  function goToStep(idx) {
    const maxStep = STEP_META.length - 1;
    const clamped = Math.max(0, Math.min(maxStep, idx));
    const stickyTop = getStickyTop();
    const runwayRect = runway.getBoundingClientRect();
    const runwayHeight = runway.offsetHeight;
    const stageHeight = stage.offsetHeight;

    // When reduced-motion or ultra-short viewport disables sticky runway, switch in place without scrolling.
    if (runwayHeight - stageHeight <= 4) {
      applyStep(clamped);
      return;
    }

    const runwayDocTop = (globalThis.scrollY || 0) + runwayRect.top;
    const targetY = targetScrollYForStep(
      clamped,
      runwayDocTop,
      runwayHeight,
      stageHeight,
      stickyTop,
      STEP_META.length,
    );
    const reduced = globalThis.matchMedia?.(
      "(prefers-reduced-motion: reduce)",
    ).matches;

    applyStep(clamped, clamped / maxStep);
    globalThis.scrollTo({
      top: Math.max(0, targetY),
      behavior: reduced ? "auto" : "smooth",
    });
  }

  for (const node of nodes) {
    const idx = Number.parseInt(node.getAttribute("data-fw-node") ?? "0", 10);
    node.addEventListener("click", () => goToStep(idx));
    node.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        goToStep(idx);
      }
    });
  }
  for (const dot of dots) {
    const idx = Number.parseInt(dot.getAttribute("data-fw-dot") ?? "0", 10);
    dot.addEventListener("click", () => goToStep(idx));
  }
  prevBtn?.addEventListener("click", () => goToStep(activeIndex - 1));
  nextBtn?.addEventListener("click", () => goToStep(activeIndex + 1));

  // Scroll-driven scrubbing across the pinned runway
  let rafPending = false;
  function updateFromScroll() {
    rafPending = false;
    const stickyTop = getStickyTop();
    const rect = runway.getBoundingClientRect();
    const state = computeScrollyState(
      rect.top,
      runway.offsetHeight,
      stage.offsetHeight,
      stickyTop,
      STEP_META.length,
    );
    if (state.pinnedRunway) {
      applyStep(state.step, state.progress);
    }
  }

  function onScroll() {
    if (!rafPending) {
      rafPending = true;
      globalThis.requestAnimationFrame(updateFromScroll);
    }
  }

  globalThis.addEventListener("scroll", onScroll, { passive: true });
  globalThis.addEventListener("resize", onScroll, { passive: true });
  getStickyTop();
  applyStep(0, 0);
}
