// Scroll-driven & interactive Agent Inner-Loop Flywheel controller.
// Smoothly animates the sticky SVG flywheel arc, orbiting indicator, active node glow,
// and center MCP hub as the user scrolls through the 5 workflow stages (or clicks steps).

const STEP_META = [
  {
    index: 0,
    label: "Human Spec",
    tool: ".trn.md",
    caption: "Define what, never how",
    accent: "var(--accent)",
    innerLoop: false,
  },
  {
    index: 1,
    label: "Agent Patch",
    tool: "terrane_graph_put",
    caption: "Agent writes canonical .trn",
    accent: "var(--accent-secondary)",
    innerLoop: true,
  },
  {
    index: 2,
    label: "Static Oracle",
    tool: "terrane_check",
    caption: "Types, ownership & caps",
    accent: "var(--accent-secondary)",
    innerLoop: true,
  },
  {
    index: 3,
    label: "Z3 Proof Loop",
    tool: "terrane_prove",
    caption: "Counterexample -> auto-fix",
    accent: "var(--accent-warm)",
    innerLoop: true,
  },
  {
    index: 4,
    label: "Verified Wasm",
    tool: "terrane_run",
    caption: "Ship without reading .trn",
    accent: "var(--accent)",
    innerLoop: false,
  },
];

// Full circumference of the main SVG flywheel orbit (r = 152)
const ORBIT_RADIUS = 152;
const ORBIT_CIRC = 2 * Math.PI * ORBIT_RADIUS;

export function initFlywheel() {
  const section = document.getElementById("flywheel");
  if (!section) return;

  const cards = Array.from(section.querySelectorAll("[data-fw-step]"));
  const nodes = Array.from(section.querySelectorAll("[data-fw-node]"));
  const dots = Array.from(section.querySelectorAll("[data-fw-dot]"));
  const arc = document.getElementById("fw-progress-arc");
  const rotor = document.getElementById("fw-rotor");
  const innerArc = document.getElementById("fw-inner-loop");
  const hubStep = document.getElementById("fw-hub-step");
  const hubTitle = document.getElementById("fw-hub-title");
  const hubTool = document.getElementById("fw-hub-tool");
  const hubCaption = document.getElementById("fw-hub-caption");
  const prevBtn = document.getElementById("fw-prev");
  const nextBtn = document.getElementById("fw-next");

  if (cards.length === 0) return;

  let activeIndex = 0;

  if (arc) {
    arc.setAttribute("stroke-dasharray", `${ORBIT_CIRC.toFixed(1)}`);
  }

  function applyStep(idx, scrollFrac = null) {
    const clamped = Math.max(0, Math.min(STEP_META.length - 1, idx));
    activeIndex = clamped;
    const meta = STEP_META[clamped];

    for (let i = 0; i < cards.length; i += 1) {
      const isCurrent = i === clamped;
      cards[i].classList.toggle("active", isCurrent);
      cards[i].classList.toggle("completed", i < clamped);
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

    const progress = scrollFrac !== null
      ? Math.max(0.08, Math.min(1, scrollFrac))
      : (clamped + 1) / STEP_META.length;

    if (arc) {
      const offset = ORBIT_CIRC * (1 - progress);
      arc.style.strokeDashoffset = `${offset.toFixed(1)}`;
    }
    if (rotor) {
      // Node angles are -90deg (top), -18deg, 54deg, 126deg, 198deg (72deg apart).
      const deg = scrollFrac !== null ? scrollFrac * 288 : clamped * 72;
      rotor.style.transform = `rotate(${deg.toFixed(1)}deg)`;
    }
    if (innerArc) {
      innerArc.classList.toggle("pulse", meta.innerLoop);
    }

    if (hubStep) hubStep.textContent = `STEP 0${clamped + 1} / 05`;
    if (hubTitle) hubTitle.textContent = meta.label;
    if (hubTool) hubTool.textContent = meta.tool;
    if (hubCaption) hubCaption.textContent = meta.caption;

    if (prevBtn) prevBtn.disabled = clamped === 0;
    if (nextBtn) nextBtn.disabled = clamped === STEP_META.length - 1;
  }

  function scrollToStep(idx) {
    const clamped = Math.max(0, Math.min(cards.length - 1, idx));
    applyStep(clamped);
    const reduced = globalThis.matchMedia?.(
      "(prefers-reduced-motion: reduce)",
    ).matches;
    cards[clamped].scrollIntoView({
      behavior: reduced ? "auto" : "smooth",
      block: "center",
    });
  }

  // Click handlers on SVG nodes, step dots, cards, and Prev/Next buttons
  for (const node of nodes) {
    const idx = Number.parseInt(node.getAttribute("data-fw-node") ?? "0", 10);
    node.addEventListener("click", () => scrollToStep(idx));
    node.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        scrollToStep(idx);
      }
    });
  }
  for (const dot of dots) {
    const idx = Number.parseInt(dot.getAttribute("data-fw-dot") ?? "0", 10);
    dot.addEventListener("click", () => scrollToStep(idx));
  }
  for (const card of cards) {
    const idx = Number.parseInt(card.getAttribute("data-fw-step") ?? "0", 10);
    card.addEventListener("click", () => applyStep(idx));
  }
  prevBtn?.addEventListener("click", () => scrollToStep(activeIndex - 1));
  nextBtn?.addEventListener("click", () => scrollToStep(activeIndex + 1));

  // Scroll-driven interpolation across the 5 narrative cards
  let rafPending = false;
  function updateFromScroll() {
    rafPending = false;
    const vh = globalThis.innerHeight || 800;
    const focusY = vh * 0.42;

    let closest = 0;
    let bestDist = Number.POSITIVE_INFINITY;
    for (let i = 0; i < cards.length; i += 1) {
      const rect = cards[i].getBoundingClientRect();
      const center = rect.top + rect.height * 0.5;
      const dist = Math.abs(center - focusY);
      if (dist < bestDist) {
        bestDist = dist;
        closest = i;
      }
    }

    const firstTop = cards[0].getBoundingClientRect().top +
      cards[0].getBoundingClientRect().height * 0.5;
    const lastTop = cards[cards.length - 1].getBoundingClientRect().top +
      cards[cards.length - 1].getBoundingClientRect().height * 0.5;
    const span = Math.max(1, lastTop - firstTop);
    const rawFrac = (focusY - firstTop) / span;
    const clampedFrac = Math.max(0, Math.min(1, rawFrac));

    // Map 0..1 scroll progress to arc 0.2..1.0 and rotor 0..288deg
    applyStep(closest, 0.2 + clampedFrac * 0.8);
  }

  function onScroll() {
    if (!rafPending) {
      rafPending = true;
      globalThis.requestAnimationFrame(updateFromScroll);
    }
  }

  globalThis.addEventListener("scroll", onScroll, { passive: true });
  globalThis.addEventListener("resize", onScroll, { passive: true });
  applyStep(0);
}
