import { computeScrollyState, targetScrollYForStep } from "../flywheel.js";

function assert(cond, msg) {
  if (!cond) throw new Error(`Assertion failed: ${msg}`);
}

function assertEquals(actual, expected, msg = "") {
  if (actual !== expected) {
    throw new Error(
      `Assertion failed${
        msg ? ` (${msg})` : ""
      }: expected ${expected}, got ${actual}`,
    );
  }
}

Deno.test("computeScrollyState maps runway scroll positions cleanly across all 5 steps", () => {
  const runwayH = 3000;
  const stageH = 800;
  const stickyTop = 56;
  const scrollable = runwayH - stageH; // 2200

  // Before runway reaches sticky top -> step 0, progress 0
  const before = computeScrollyState(300, runwayH, stageH, stickyTop, 5);
  assertEquals(before.progress, 0, "before progress");
  assertEquals(before.step, 0, "before step");
  assertEquals(before.pinnedRunway, true, "before pinned");

  // Each exact step target scrollY round-trips to that exact step & symmetric progress
  for (let i = 0; i < 5; i += 1) {
    const runwayDocTop = 900;
    const scrollY = targetScrollYForStep(
      i,
      runwayDocTop,
      runwayH,
      stageH,
      stickyTop,
      5,
    );
    const runwayViewportTop = runwayDocTop - scrollY;
    const state = computeScrollyState(
      runwayViewportTop,
      runwayH,
      stageH,
      stickyTop,
      5,
    );
    assertEquals(state.step, i, `step ${i} round-trip`);
    assert(
      Math.abs(state.progress - i / 4) < 0.002,
      `progress for step ${i}: ${state.progress}`,
    );
    assert(scrollY >= runwayDocTop - stickyTop, "target scrollY >= pin start");
    assert(
      scrollY <= runwayDocTop - stickyTop + scrollable,
      "target scrollY <= pin end",
    );
  }

  // Past runway bottom -> clamped at step 4, progress 1
  const after = computeScrollyState(-5000, runwayH, stageH, stickyTop, 5);
  assertEquals(after.progress, 1, "after progress");
  assertEquals(after.step, 4, "after step");
});

Deno.test("computeScrollyState falls back cleanly when sticky runway is disabled", () => {
  const state = computeScrollyState(100, 700, 700, 56, 5);
  assertEquals(state.pinnedRunway, false, "disabled runway fallback");
});
