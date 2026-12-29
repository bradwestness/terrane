import {
  extractSpecMeta,
  initWorkbenchWasm,
  renderSpecMarkdown,
} from "../workbench-wasm.js";
import { compileWasm, runScalarWasm } from "../wasm-host.js";

const REPO = new URL("../../", import.meta.url);
const DIST = new URL("../../site-dist/wasm/", import.meta.url);

async function ensureWb() {
  if (!globalThis.window) globalThis.window = globalThis;
  await initWorkbenchWasm(
    await Deno.readFile(new URL("workbench_core.wasm", DIST)),
  );
}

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

Deno.test("renderSpecMarkdown renders real order_fsm.trn.v.md with SVG state machine and tables", async () => {
  await ensureWb();
  const md = await Deno.readTextFile(
    new URL("examples/snippets/order_fsm.trn.v.md", REPO),
  );
  const meta = extractSpecMeta(md);
  assertEquals(meta.name, "examples/order_fsm");
  assert(meta.permissions.some((p) => p.includes("alloc")), "alloc permission");
  assertEquals(meta.functions.length, 3, "3 exported functions");

  const html = renderSpecMarkdown(md);
  assert(html.includes("<h1"), "renders h1 title");
  assert(html.includes('class="md-fn-sig"'), "renders styled fn signatures");
  assert(html.includes('class="md-table"'), "renders example tables");
  assert(
    html.includes("Executable Mermaid State Machine"),
    "renders stateDiagram-v2 into inline SVG",
  );
  assert(
    html.includes("Pending") && html.includes("Shipped") &&
      html.includes("Authorize"),
    "SVG contains states and transition labels",
  );
  assert(
    html.includes("Executable Mermaid Sequence Trace"),
    "renders sequenceDiagram into inline SVG",
  );
});

Deno.test("renderSpecMarkdown escapes raw HTML and prevents XSS injection", async () => {
  await ensureWb();
  const hostile = `# xss<script>alert(1)</script>

Click <img src=x onerror=alert(2)> or **bold** and \`<tag>\`.

| col |
| --- |
| <svg onload=alert(3)> |
`;
  const html = renderSpecMarkdown(hostile);
  assert(!html.includes("<script>"), "must escape script tag");
  assert(!html.includes("<img "), "must escape img tag");
  assert(!html.includes("<svg onload"), "must escape inline svg");
  assert(html.includes("&lt;script&gt;"), "escaped text preserved");
  assert(html.includes("<strong>bold</strong>"), "markdown bold works");
  assert(html.includes("<code>&lt;tag&gt;</code>"), "code span escaped");
});

Deno.test("business-logic order_fsm.wasm and async_hedged_fetch.wasm run deterministically in V8", async () => {
  const orderBytes = await Deno.readFile(new URL("order_fsm.wasm", DIST));
  const orderMod = await compileWasm(orderBytes);
  // Pending (0) + Authorize (0) => 1
  const okStep = await runScalarWasm(orderMod, "apply_event_code", [0, 0]);
  assertEquals(okStep.returnValue, 1n, "Pending + Authorize -> 1");
  // Shipped (3) + Cancel (3) => -1 (terminal state rejected)
  const badStep = await runScalarWasm(orderMod, "apply_event_code", [3, 3]);
  assertEquals(badStep.returnValue, -1n, "Shipped + Cancel -> -1");

  const asyncBytes = await Deno.readFile(
    new URL("async_hedged_fetch.wasm", DIST),
  );
  const asyncMod = await compileWasm(asyncBytes);
  const fast = await runScalarWasm(asyncMod, "fetch_with_timeout", [
    20,
    100,
    42,
  ]);
  assertEquals(fast.returnValue, 42n, "fast fetch wins race");
  assertEquals(fast.asyncCancellations, 1, "timeout branch cancelled");

  const timedOut = await runScalarWasm(asyncMod, "fetch_with_timeout", [
    150,
    50,
    42,
  ]);
  assertEquals(timedOut.returnValue, -1n, "slow fetch times out");

  const fanout = await runScalarWasm(asyncMod, "parallel_fanout", [
    30,
    80,
    10,
    32,
  ]);
  assertEquals(fanout.returnValue, 42n, "join sums both branches");
  assertEquals(
    fanout.virtualElapsedMs,
    100n,
    "join advances clock by max(dt)=80 plus two clock.now ticks (20)",
  );

  const h1 = await runScalarWasm(
    asyncMod,
    "hedged_request",
    [20, 40, 15, 250],
    { seed: 500 },
  );
  const h2 = await runScalarWasm(
    asyncMod,
    "hedged_request",
    [20, 40, 15, 250],
    { seed: 500 },
  );
  assertEquals(h1.returnValue, h2.returnValue, "deterministic for same seed");
  assert(
    h1.returnValue === 101n || h1.returnValue === 202n,
    `expected primary (101) or backup (202), got ${h1.returnValue}`,
  );
  assert(h1.asyncCancellations >= 2, "nested races cancel losing replicas");
});
