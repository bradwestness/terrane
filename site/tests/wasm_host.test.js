// Deno integration tests executing the REAL Terrane-compiled .wasm binaries
// inside V8's WebAssembly engine to guarantee browser playground parity.

import {
  compileWasm,
  formatAstTree,
  lexWithWasm,
  parseSexprsWithWasm,
  runBytesWasm,
  runScalarWasm,
  runTwoBytesWasm,
} from "../wasm-host.js";
import {
  checkModuleWithWasm,
  compileSourceWithWasm,
  formatCheckReport,
} from "../wasm-check.js";
import {
  buildProofReport,
  formatProofReport,
  formatVcSummary,
  generateVcsWithWasm,
  parseZ3Model,
} from "../wasm-prove.js";

const DIST = new URL("../../site-dist/wasm/", import.meta.url);
const REPO = new URL("../../", import.meta.url);

function assertEquals(actual, expected, msg = "") {
  if (actual !== expected) {
    throw new Error(
      `Assertion failed${
        msg ? ` (${msg})` : ""
      }: expected ${expected}, got ${actual}`,
    );
  }
}

function assert(cond, msg) {
  if (!cond) {
    throw new Error(`Assertion failed: ${msg}`);
  }
}

async function loadCompiled(name) {
  const bytes = await Deno.readFile(new URL(`${name}.wasm`, DIST));
  return { mod: await compileWasm(bytes), bytes: bytes.byteLength };
}

Deno.test("self-hosted sexpr_lexer.wasm + sexpr_parser.wasm parse sexpr_parser.trn in V8", async () => {
  const lexer = await loadCompiled("sexpr_lexer");
  const parser = await loadCompiled("sexpr_parser");
  assert(lexer.bytes <= 2048, `lexer wasm too big: ${lexer.bytes}`);
  assert(parser.bytes <= 2048, `parser wasm too big: ${parser.bytes}`);

  const selfSrc = await Deno.readTextFile(
    new URL("plates/compiler/.trn/sexpr_parser.trn", REPO),
  );
  const lexOut = await lexWithWasm(lexer.mod, selfSrc);
  assert(
    lexOut.tokens.length > 500,
    `expected >500 tokens, got ${lexOut.tokens.length}`,
  );

  const parseOut = await parseSexprsWithWasm(lexer.mod, parser.mod, selfSrc);
  assert(parseOut.ok, `expected self-parse ok, got ${parseOut.error}`);
  assertEquals(parseOut.exprs.length, 1, "one top-level module form");
  assertEquals(
    parseOut.nodeCount,
    948,
    "exact AST node count matches self-hosted parser",
  );

  const formatted = formatAstTree(parseOut.exprs);
  assert(
    formatted.includes("compiler/sexpr_parser"),
    "AST tree contains module name",
  );
});

Deno.test("self-hosted parser catches unclosed list and unexpected close with exact line:col", async () => {
  const lexer = await loadCompiled("sexpr_lexer");
  const parser = await loadCompiled("sexpr_parser");

  const unclosed = await parseSexprsWithWasm(
    lexer.mod,
    parser.mod,
    "(module ok\n  (fn a\n",
  );
  assert(!unclosed.ok, "unclosed list must fail");
  assertEquals(unclosed.line, 2);
  assertEquals(unclosed.col, 3);

  const extraClose = await parseSexprsWithWasm(
    lexer.mod,
    parser.mod,
    "(module ok))\n",
  );
  assert(!extraClose.ok, "unexpected close must fail");
  assertEquals(extraClose.line, 1);
  assertEquals(extraClose.col, 12);
});

Deno.test("verified example wasm modules run deterministically in browser host shim", async () => {
  const ring = await loadCompiled("ring_math");
  const r1 = await runScalarWasm(ring.mod, "clamp_add", [7, 8, 10]);
  assertEquals(r1.returnValue, 10n);
  const r2 = await runScalarWasm(ring.mod, "clamp_add", [3, 4, 10]);
  assertEquals(r2.returnValue, 7n);

  const arena = await loadCompiled("arena_sum");
  const a1 = await runScalarWasm(arena.mod, "fill_and_sum", [10]);
  assertEquals(a1.returnValue, 55n);
  assertEquals(a1.arenaBytesUsed, 80);

  const bscan = await loadCompiled("byte_scan");
  const text = new TextEncoder().encode("(hello terrane) ; (ignored)\n()");
  const bUpper = await runBytesWasm(bscan.mod, "ascii_upper", text, {
    outputKind: "bytes",
  });
  assertEquals(
    new TextDecoder().decode(bUpper.outputBytes),
    "(HELLO TERRANE) ; (IGNORED)\n()",
  );
  const bParens = await runBytesWasm(bscan.mod, "count_parens", text, {
    outputKind: "scalar",
  });
  assertEquals(bParens.returnI64, 4n);

  const eff = await loadCompiled("effect_logger");
  const e1 = await runScalarWasm(eff.mod, "emit_sample", [3], { seed: 42 });
  const e2 = await runScalarWasm(eff.mod, "emit_sample", [3], { seed: 42 });
  const e3 = await runScalarWasm(eff.mod, "emit_sample", [3], { seed: 99 });
  assertEquals(e1.returnValue, 3n);
  assertEquals(e1.ioLog.length, 6);
  assertEquals(e1.clockReads, 3);
  assertEquals(e1.rngDraws, 3);
  // Bit-for-bit identical to `terrane run examples/effect_logger.trn --fn emit_sample --args 3 --seed 42`
  assertEquals(
    e1.ioLog.map((v) => v.toString()).join(","),
    "1000,6255019084209693600,1010,-4016670646968046118,1020,-3871288216479333770",
    "bit-for-bit parity with native Terrane runtime",
  );
  assertEquals(
    e1.ioLog.join(","),
    e2.ioLog.join(","),
    "deterministic for same seed",
  );
  assert(e1.ioLog.join(",") !== e3.ioLog.join(","), "different seed diverges");
});

Deno.test("Stage 1C ir_checker.wasm checks itself and catches capability/loop/hole errors in V8", async () => {
  const lexer = await loadCompiled("sexpr_lexer");
  const parser = await loadCompiled("sexpr_parser");
  const checker = await loadCompiled("ir_checker");
  assert(
    checker.bytes <= 73728,
    `checker wasm exceeds 72 KB spec ceiling: ${checker.bytes}`,
  );

  const selfSrc = await Deno.readTextFile(
    new URL("plates/compiler/.trn/ir_checker.trn", REPO),
  );
  const selfRun = await checkModuleWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    selfSrc,
  );
  assert(
    selfRun.ok,
    `expected ir_checker.wasm self-check ok, got ${
      JSON.stringify(selfRun.check?.diagnostics)
    }`,
  );
  assert(
    selfRun.check.fnCount >= 48,
    `expected ir_checker to have >= 48 functions, got ${selfRun.check.fnCount}`,
  );
  assertEquals(selfRun.check.effects.join(","), "alloc");
  assert(formatCheckReport(selfRun.check).includes("OK (0 diagnostics)"));

  const badSrc = `(module demo/escape
    (fn bad
      (params (val n i64))
      (eff)
      (ret i64)
      (body
        (let b (alloc n))
        (break)
        (ret (hole ?todo)))))`;
  const badRun = await checkModuleWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    badSrc,
  );
  assert(!badRun.ok, "bad module must fail Stage 1C check");
  const codes = badRun.check.diagnostics.map((d) => d.code);
  assert(
    codes.includes("E_MISSING_EFFECT"),
    `missing E_MISSING_EFFECT: ${codes}`,
  );
  assert(
    codes.includes("E_BREAK_OUTSIDE_LOOP"),
    `missing E_BREAK_OUTSIDE_LOOP: ${codes}`,
  );
  assert(
    codes.includes("E_UNRESOLVED_HOLE"),
    `missing E_UNRESOLVED_HOLE: ${codes}`,
  );
});

Deno.test("Stage 2A wasm_emit.wasm compiles caesar_cipher.trn live and reaches Stage 2 parity in V8", async () => {
  const lexer = await loadCompiled("sexpr_lexer");
  const parser = await loadCompiled("sexpr_parser");
  const checker = await loadCompiled("ir_checker");
  const emitter = await loadCompiled("wasm_emit");

  // 1. Live-compile caesar_cipher.trn in V8 and run ROT13 on "Hello, Terrane!"
  const caesarSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/caesar_cipher.trn", REPO),
  );
  const compiled = await compileSourceWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    emitter.mod,
    caesarSrc,
  );
  assert(compiled.ok && compiled.emitted, "caesar_cipher must compile cleanly");

  const msg = new TextEncoder().encode("Hello, Terrane!");
  const shifted = await runBytesWasm(compiled.emitted.mod, "shift_ascii", msg, {
    extraArgs: [13],
    outputKind: "bytes",
  });
  assertEquals(
    new TextDecoder().decode(shifted.outputBytes),
    "Uryyb, Greenar!",
  );
  const words = await runBytesWasm(compiled.emitted.mod, "count_words", msg, {
    outputKind: "scalar",
  });
  assertEquals(words.returnI64, 2n);

  // 2. Self-compile multi-file wasm_emit/*.trn inside V8 -> Stage 2 emitter, then verify Stage 2
  //    compiles caesar_cipher.trn to the EXACT same bytes as Stage 1!
  const emitterParts = [
    "00_tables_and_helpers.trn",
    "10_expr_and_stmt.trn",
    "20_driver.trn",
  ];
  const mergedBodies = [];
  for (const part of emitterParts) {
    const raw = await Deno.readTextFile(
      new URL(`plates/compiler/.trn/wasm_emit/${part}`, REPO),
    );
    const modIdx = raw.indexOf("(module ");
    const nlIdx = raw.indexOf("\n", modIdx);
    const closeIdx = raw.lastIndexOf(")");
    mergedBodies.push(raw.slice(nlIdx + 1, closeIdx));
  }
  const emitterSrc = `(module compiler/wasm_emit\n${
    mergedBodies.join("\n")
  }\n)\n`;
  const stage2 = await compileSourceWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    emitter.mod,
    emitterSrc,
  );
  assert(stage2.ok && stage2.emitted, "wasm_emit.trn must self-compile in V8");

  const stage2Caesar = await compileSourceWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    stage2.emitted.mod,
    caesarSrc,
  );
  assert(
    stage2Caesar.ok && stage2Caesar.emitted,
    "Stage 2 emitter must compile caesar_cipher",
  );
  assertEquals(
    stage2Caesar.emitted.wasmBytes.join(","),
    compiled.emitted.wasmBytes.join(","),
    "Stage 1 and Stage 2 emit identical .wasm bytes in V8",
  );

  // 3. Live-compile hello_world.trn (UTF-8 string literals + io.write_bytes) in V8
  const helloSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/hello_world.trn", REPO),
  );
  const compiledHello = await compileSourceWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    emitter.mod,
    helloSrc,
  );
  assert(
    compiledHello.ok && compiledHello.emitted,
    "hello_world must compile cleanly in V8",
  );
  const greeted = await runScalarWasm(compiledHello.emitted.mod, "greet", [3]);
  assertEquals(greeted.returnValue, 3n);
  assertEquals(
    greeted.stdout,
    "Hello, Terrane!\nHello, Terrane!\nHello, Terrane!\n",
  );
  const bannerRes = await runScalarWasm(
    compiledHello.emitted.mod,
    "banner",
    [],
    {
      outputKind: "bytes",
    },
  );
  assertEquals(
    new TextDecoder().decode(bannerRes.outputBytes),
    "Hello, Terrane!\n",
  );

  // 4. Live-compile geometry.trn (nested structs, set_field, memory.copy, memory.grow > 2 MiB) in V8
  const geomSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/geometry.trn", REPO),
  );
  const compiledGeom = await compileSourceWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    emitter.mod,
    geomSrc,
  );
  assert(
    compiledGeom.ok && compiledGeom.emitted,
    "geometry must compile cleanly in V8",
  );
  const shiftRes = await runScalarWasm(
    compiledGeom.emitted.mod,
    "shift_manhattan",
    [10, 20, 5, 7],
  );
  assertEquals(shiftRes.returnValue, 42n);
  const rectRes = await runScalarWasm(
    compiledGeom.emitted.mod,
    "rect_right_edge",
    [10, 5, 25, 12],
  );
  assertEquals(rectRes.returnValue, 35n);
  const concatRes = await runTwoBytesWasm(
    compiledGeom.emitted.mod,
    "concat_bytes",
    new TextEncoder().encode("Hello, "),
    new TextEncoder().encode("Terrane!"),
    { outputKind: "bytes" },
  );
  assertEquals(
    new TextDecoder().decode(concatRes.outputBytes),
    "Hello, Terrane!",
  );
  const growRes = await runScalarWasm(
    compiledGeom.emitted.mod,
    "grow_arena_probe",
    [2048],
  );
  assertEquals(growRes.returnValue, 2097152n);
  assert(growRes.arenaBytesUsed >= 2097152, "arena must grow past 2 MiB");

  // 5. Live-compile order_fsm.trn (unit enums, payload enum, nested exhaustive match) in V8
  const fsmSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/order_fsm.trn", REPO),
  );
  const compiledFsm = await compileSourceWithWasm(
    lexer.mod,
    parser.mod,
    checker.mod,
    emitter.mod,
    fsmSrc,
  );
  assert(
    compiledFsm.ok && compiledFsm.emitted,
    "order_fsm must compile cleanly in V8",
  );
  const fsmOk = await runScalarWasm(
    compiledFsm.emitted.mod,
    "apply_event_code",
    [0, 0],
  );
  assertEquals(fsmOk.returnValue, 1n);
  const fsmTerm = await runScalarWasm(
    compiledFsm.emitted.mod,
    "apply_event_code",
    [3, 4],
  );
  assertEquals(fsmTerm.returnValue, -1n);
});

Deno.test("Stage 2B smt_vcgen.wasm generates SMT-LIB2 VCs and parses Z3 models in V8", async () => {
  const lexer = await loadCompiled("sexpr_lexer");
  const parser = await loadCompiled("sexpr_parser");
  const vcgen = await loadCompiled("smt_vcgen");
  assert(
    vcgen.bytes <= 106496,
    `smt_vcgen.wasm exceeds 104 KB compiler plate ceiling: ${vcgen.bytes}`,
  );

  const helloSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/hello_world.trn", REPO),
  );
  const helloVcs = await generateVcsWithWasm(
    lexer.mod,
    parser.mod,
    vcgen.mod,
    helloSrc,
  );
  assert(helloVcs.ok, "hello_world vcgen must succeed");
  assertEquals(helloVcs.queries.length, 4, "hello_world has 4 SMT obligations");
  assert(
    formatVcSummary(helloVcs).includes("(check-sat)"),
    "SMT summary includes SMT-LIB2 script",
  );

  const ringSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/ring_math.trn", REPO),
  );
  const ringVcs = await generateVcsWithWasm(
    lexer.mod,
    parser.mod,
    vcgen.mod,
    ringSrc,
  );
  assertEquals(ringVcs.queries.length, 6, "ring_math has 6 SMT obligations");
  assert(
    ringVcs.queries.some((q) => q.kind === "div_non_zero"),
    "ring_math includes div_non_zero obligation",
  );

  const geomSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/geometry.trn", REPO),
  );
  const geomVcs = await generateVcsWithWasm(
    lexer.mod,
    parser.mod,
    vcgen.mod,
    geomSrc,
  );
  assert(geomVcs.ok, "geometry vcgen must succeed");
  assertEquals(geomVcs.queries.length, 17, "geometry has 17 SMT obligations");
  assert(
    geomVcs.queries.some((q) => q.kind === "copy_bytes_bounds"),
    "geometry includes copy_bytes_bounds obligations",
  );

  const fsmSrc = await Deno.readTextFile(
    new URL("examples/snippets/.trn/order_fsm.trn", REPO),
  );
  const fsmVcs = await generateVcsWithWasm(
    lexer.mod,
    parser.mod,
    vcgen.mod,
    fsmSrc,
  );
  assert(fsmVcs.ok, "order_fsm vcgen must succeed");
  assertEquals(fsmVcs.queries.length, 19, "order_fsm has 19 SMT obligations");

  const parsedModel = parseZ3Model("((p_x (- 1)) (p_b 0))", [
    ["x", "p_x"],
    ["b", "p_b"],
  ]);
  assertEquals(parsedModel.x, "-1");
  assertEquals(parsedModel.b, "0");

  // Proof report shape regression test (used by playground.js & wasm-spec.js)
  const okReport = buildProofReport([
    {
      function: "apply_event_code",
      kind: "ensures",
      line: 10,
      col: 5,
      status: "proved",
      witness: null,
    },
  ], 12.5);
  assertEquals(okReport.total, 1);
  assertEquals(okReport.proved, 1);
  assertEquals(okReport.failed, 0);
  assertEquals(okReport.allProved, true);
  assertEquals(okReport.obligations.length, 1);
  assert(formatProofReport(okReport).includes("1/1 obligations proved"));

  const failReport = buildProofReport([
    {
      function: "apply_event_code",
      kind: "ensures",
      line: 10,
      col: 5,
      status: "counterexample",
      witness: { state: "3", event: "3" },
    },
  ], 9.2);
  assertEquals(failReport.total, 1);
  assertEquals(failReport.proved, 0);
  assertEquals(failReport.failed, 1);
  assertEquals(failReport.allProved, false);
  assertEquals(failReport.obligations[0].witness.state, "3");
  assert(formatProofReport(failReport).includes("COUNTEREXAMPLE"));
});
