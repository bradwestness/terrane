import {
  decodePlaygroundHash,
  encodePlaygroundHash,
  initWorkbenchWasm,
} from "../workbench-wasm.js";

const DIST = new URL("../../site-dist/wasm/", import.meta.url);

async function ensureWb() {
  if (!globalThis.window) globalThis.window = globalThis;
  await initWorkbenchWasm(
    await Deno.readFile(new URL("workbench_core.wasm", DIST)),
  );
}

function assert(cond, msg) {
  if (!cond) throw new Error(msg || "assertion failed");
}

function assertEquals(actual, expected, msg) {
  if (actual !== expected) {
    throw new Error(
      `${msg || "assertEquals"}: expected ${JSON.stringify(expected)}, got ${
        JSON.stringify(actual)
      }`,
    );
  }
}

Deno.test("encodePlaygroundHash / decodePlaygroundHash round-trip full custom spec + IR + Unicode", async () => {
  await ensureWb();
  const customSpec =
    "# demo/custom\n\n## Permissions\n- Only: `pure`\n\nChecks €100 <= limit.\n";
  const customSource =
    "(module demo/custom\n  (fn f (params (val x i64)) (eff) (ret i64) (body (ret (add x 42)))))\n";
  const hash = await encodePlaygroundHash({
    preset: "z3_counterexample",
    mode: "buggy",
    split: true,
    spec: customSpec,
    source: customSource,
    args: "15000, 3000, 10000",
    text: "Hello Terrane",
    fn: "f",
  });

  assert(hash.startsWith("#code="), "hash must start with #code=");
  assert(
    !/[+/=]/.test(hash.slice("#code=".length)),
    "hash must be URL-safe unpadded base64url",
  );

  const decoded = await decodePlaygroundHash(hash);
  assert(decoded !== null, "decoded state must not be null");
  assertEquals(decoded.preset, "z3_counterexample");
  assertEquals(decoded.mode, "buggy");
  assertEquals(decoded.split, true);
  assertEquals(decoded.spec, customSpec);
  assertEquals(decoded.source, customSource);
  assertEquals(decoded.args, "15000, 3000, 10000");
  assertEquals(decoded.text, "Hello Terrane");
  assertEquals(decoded.fn, "f");
});

Deno.test("encodePlaygroundHash omits redundant preset-matching spec and source for short links", async () => {
  await ensureWb();
  const basePreset = {
    spec: "# big\n" + "x".repeat(2000),
    source: "(module big)\n" + "; comment\n".repeat(200),
    buggySource: "(module big_bug)\n" + "; bug\n".repeat(200),
    defaultArgs: "10, 20",
    defaultText: "",
    defaultFn: "run",
  };
  const hash = await encodePlaygroundHash(
    {
      preset: "order_fsm",
      mode: "buggy",
      split: false,
      spec: basePreset.spec,
      source: basePreset.buggySource,
      args: "10, 20",
      text: "",
      fn: "run",
    },
    basePreset,
  );
  assert(
    hash.length < 80,
    `preset-only hash should be compact (<80 chars), got ${hash.length}: ${hash}`,
  );

  const decoded = await decodePlaygroundHash(hash);
  assertEquals(decoded?.preset, "order_fsm");
  assertEquals(decoded?.mode, "buggy");
  assertEquals(decoded?.spec, null);
  assertEquals(decoded?.source, null);
});

Deno.test("decodePlaygroundHash gracefully rejects malformed, non-matching, and invalid hashes", async () => {
  await ensureWb();
  assertEquals(await decodePlaygroundHash(""), null);
  assertEquals(await decodePlaygroundHash("#playground"), null);
  assertEquals(await decodePlaygroundHash("#code="), null);
  assertEquals(await decodePlaygroundHash("#code=!!!not-base64!!!"), null);
  assertEquals(await decodePlaygroundHash("#code=AAAA"), null);
  assertEquals(await decodePlaygroundHash(`#code=${"A".repeat(40000)}`), null);
});
