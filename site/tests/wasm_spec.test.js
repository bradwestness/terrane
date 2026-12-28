import { compileWasm, runBytesWasm, runRawBufsWasm } from "../wasm-host.js";
import { compileSourceWithWasm } from "../wasm-check.js";
import {
  emitWitWithWasm,
  parseSpecWithWasm,
  verifySpecPipelineWithWasm,
} from "../wasm-spec.js";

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

async function loadBootstrapMod(name) {
  const bytes = await Deno.readFile(
    new URL(
      `../../plates/compiler/.trn/bootstrap/${name}.wasm`,
      import.meta.url,
    ),
  );
  return await compileWasm(bytes);
}

async function readRepoFile(relPath) {
  return await Deno.readTextFile(new URL(`../../${relPath}`, import.meta.url));
}

Deno.test("Stage 3A spec_parser.wasm parses real .trn.v.md specs and rejects errors in V8", async () => {
  const specParserMod = await loadBootstrapMod("spec_parser");
  const orderMd = await readRepoFile("examples/snippets/order_fsm.trn.v.md");
  const parsed = await parseSpecWithWasm(specParserMod, orderMd);

  assertEquals(parsed.ok, true, "order_fsm.trn.v.md must parse");
  assertEquals(parsed.name, "examples/order_fsm");
  assertEquals(parsed.hasAllowlist, true);
  assertEquals(parsed.allow.join(","), "alloc");
  assertEquals(parsed.exportCount, 3);
  assert(parsed.maxWasmBytes === 2048, `maxWasmBytes=${parsed.maxWasmBytes}`);

  const bad = await parseSpecWithWasm(
    specParserMod,
    "# broken\n## Permissions\n- Only: lasers\n",
  );
  assertEquals(bad.ok, false, "unknown capability must fail");
  assertEquals(bad.code, 6);
  assertEquals(bad.line, 3);
});

Deno.test("Stage 3C orchestrator.wasm::emit_wit generates documented .wit worlds in V8", async () => {
  const [specParserMod, orchestratorMod] = await Promise.all([
    loadBootstrapMod("spec_parser"),
    loadBootstrapMod("orchestrator"),
  ]);
  const orderMd = await readRepoFile("examples/snippets/order_fsm.trn.v.md");
  const parsed = await parseSpecWithWasm(specParserMod, orderMd);
  assertEquals(parsed.ok, true);

  const { wit } = await emitWitWithWasm(
    orchestratorMod,
    orderMd,
    parsed.rawWords,
  );
  assert(
    wit.includes("package examples:order-fsm@0.1.0;"),
    `missing package header in:\n${wit}`,
  );
  assert(wit.includes("world order-fsm {"), "missing world header");
  assert(wit.includes("/// "), "missing /// doc comments in WIT");
  assert(
    wit.includes("export apply-event-code: func("),
    "missing apply-event-code export",
  );
});

Deno.test("Full 8-pass browser pipeline verifies all playground presets and catches live spec edits", async () => {
  const [
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    specParserMod,
    plateLinkerMod,
    orchestratorMod,
  ] = await Promise.all([
    loadBootstrapMod("sexpr_lexer"),
    loadBootstrapMod("sexpr_parser"),
    loadBootstrapMod("ir_checker"),
    loadBootstrapMod("wasm_emit"),
    loadBootstrapMod("spec_parser"),
    loadBootstrapMod("plate_linker"),
    loadBootstrapMod("orchestrator"),
  ]);
  const stage3Mods = { specParserMod, plateLinkerMod, orchestratorMod };

  const compilerPolicy = await readRepoFile("plates/compiler/_plate.trn.v.md");
  const pairs = [
    [
      "examples/snippets/order_fsm.trn.v.md",
      "examples/snippets/.trn/order_fsm.trn",
      null,
    ],
    [
      "examples/snippets/async_hedged_fetch.trn.v.md",
      "examples/snippets/.trn/async_hedged_fetch.trn",
      null,
    ],
    [
      "examples/snippets/caesar_cipher.trn.v.md",
      "examples/snippets/.trn/caesar_cipher.trn",
      null,
    ],
    [
      "examples/snippets/transfer_guard.trn.v.md",
      "examples/snippets/.trn/transfer_guard.trn",
      null,
    ],
    [
      "examples/snippets/billing_calc.trn.v.md",
      "examples/snippets/.trn/billing_calc.trn",
      null,
    ],
    [
      "examples/snippets/geometry.trn.v.md",
      "examples/snippets/.trn/geometry.trn",
      null,
    ],
    [
      "examples/snippets/hello_world.trn.v.md",
      "examples/snippets/.trn/hello_world.trn",
      null,
    ],
    [
      "plates/compiler/sexpr_lexer.trn.v.md",
      "plates/compiler/.trn/sexpr_lexer.trn",
      compilerPolicy,
    ],
  ];

  for (const [specPath, modPath, policyMd] of pairs) {
    const [specMd, modSrc] = await Promise.all([
      readRepoFile(specPath),
      readRepoFile(modPath),
    ]);
    const compiled = await compileSourceWithWasm(
      lexerMod,
      parserMod,
      checkerMod,
      emitterMod,
      modSrc,
    );
    assert(compiled.ok && compiled.emitted, `${modPath} must compile`);

    const sv = await verifySpecPipelineWithWasm(
      stage3Mods,
      specMd,
      modSrc,
      compiled,
      { policyMd },
    );
    assert(
      sv.ok,
      `${specPath} failed 8-pass verification: ${sv.failures.join("; ")}`,
    );
    assert(sv.wit && sv.wit.includes("world "), `${specPath} must emit WIT`);
    assert(
      sv.verdict.wasmBytes > 0,
      `${specPath} verdict.wasmBytes must be > 0`,
    );
    const parsedJson = JSON.parse(sv.verdictJson);
    assertEquals(parsedJson.passed, true, `${specPath} JSON verdict passed`);
  }

  // Live edit 1: tightening capabilities (`Only: alloc` -> `Only: pure`) is caught!
  const orderSpec = await readRepoFile("examples/snippets/order_fsm.trn.v.md");
  const orderMod = await readRepoFile("examples/snippets/.trn/order_fsm.trn");
  const orderCompiled = await compileSourceWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    orderMod,
  );
  const tighterCaps = orderSpec.replace("- Only: `alloc`", "- Only: `pure`");
  const capFail = await verifySpecPipelineWithWasm(
    stage3Mods,
    tighterCaps,
    orderMod,
    orderCompiled,
  );
  assertEquals(capFail.ok, false, "tightened Only: pure must reject alloc");
  assert(
    capFail.verdict.disallowedCaps.includes("alloc"),
    `expected alloc disallowed, got ${capFail.verdict.disallowedCaps}`,
  );

  // Live edit 2: tightening Wasm size budget (`2 KB` -> `100 B`) is caught!
  const tighterBudget = orderSpec.replace(
    "Wasm size: <= 2 KB",
    "Wasm size: <= 100 B",
  );
  const budgetFail = await verifySpecPipelineWithWasm(
    stage3Mods,
    tighterBudget,
    orderMod,
    orderCompiled,
  );
  assertEquals(budgetFail.ok, false, "100 B budget must reject 1548 B wasm");
  assert(budgetFail.verdict.budgetErrors > 0, "expected budgetErrors > 0");

  // Live edit 3: renaming an exported function in `.trn.v.md` is caught!
  const missingFn = orderSpec.replace("is_terminal(", "is_done(");
  const expFail = await verifySpecPipelineWithWasm(
    stage3Mods,
    missingFn,
    orderMod,
    orderCompiled,
  );
  assertEquals(expFail.ok, false, "renamed export must fail");
  assertEquals(expFail.exports.missing, 1, "expected 1 missing export");

  // Live edit 4: widening `sexpr_lexer.trn.v.md` past `_plate.trn.v.md` is caught by `plate_linker.wasm`!
  const lexSpec = await readRepoFile("plates/compiler/sexpr_lexer.trn.v.md");
  const lexMod = await readRepoFile("plates/compiler/.trn/sexpr_lexer.trn");
  const lexCompiled = await compileSourceWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    lexMod,
  );
  const widenedSpec = lexSpec.replace(
    "## Limits",
    "## Permissions\n- Only: `alloc, io`\n\n## Limits",
  );
  const polFail = await verifySpecPipelineWithWasm(
    stage3Mods,
    widenedSpec,
    lexMod,
    lexCompiled,
    { policyMd: compilerPolicy },
  );
  assertEquals(polFail.ok, false, "widening past _plate.trn.v.md must fail");
  assert(
    polFail.policy && polFail.policy.violationCount > 0,
    "expected policy violation from plate_linker.wasm",
  );

  // Live edit 5: `Only: pure` billing_calc blocks rogue `(host fs.read_bytes "/etc/passwd")`!
  const billSpec = await readRepoFile(
    "examples/snippets/billing_calc.trn.v.md",
  );
  const billBuggy = `(module examples/billing_calc
  (fn net_cents
    (params (val subtotal i64) (val discount_bps i64))
    (eff fs)
    (req (and (ge subtotal 0) (le subtotal 100000000) (ge discount_bps 0) (le discount_bps 10000)))
    (ens (and (ge result 0) (le result subtotal)))
    (ret i64)
    (body
      (let _leak (host fs.read_bytes "/etc/passwd"))
      (let discount (div (mul subtotal discount_bps) 10000))
      (ret (sub subtotal discount)))))`;
  const billBugCompiled = await compileSourceWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    billBuggy,
  );
  assert(
    billBugCompiled.check.effects.includes("fs"),
    "billing_calc buggy variant must report fs effect",
  );
  const billCapFail = await verifySpecPipelineWithWasm(
    stage3Mods,
    billSpec,
    billBuggy,
    billBugCompiled,
  );
  assertEquals(
    billCapFail.ok,
    false,
    "Only: pure billing_calc must reject fs access",
  );
  assert(
    billCapFail.verdict.disallowedCaps.includes("fs"),
    `expected fs disallowed, got ${billCapFail.verdict.disallowedCaps}`,
  );
});

Deno.test("Virtualized SimFs (Effect::Fs) compiles and executes deterministically in browser V8 host", async () => {
  const [lexerMod, parserMod, checkerMod, emitterMod] = await Promise.all([
    loadBootstrapMod("sexpr_lexer"),
    loadBootstrapMod("sexpr_parser"),
    loadBootstrapMod("ir_checker"),
    loadBootstrapMod("wasm_emit"),
  ]);
  const src = `(module fs_v8_demo
    (fn write_and_read
      (params (ref path bytes))
      (eff fs)
      (ret bytes)
      (body
        (if (not (host fs.write_bytes path "hello-vfs"))
          (then (ret "denied")))
        (ret (host fs.read_bytes path)))))`;

  const compiled = await compileSourceWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    src,
  );
  assert(compiled.ok && compiled.emitted, "fs_v8_demo must compile");
  assert(compiled.check.effects.includes("fs"), "must detect fs effect");

  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const okRun = await runBytesWasm(
    compiled.emitted.mod,
    "write_and_read",
    enc.encode("cfg/app.txt"),
    { outputKind: "bytes" },
  );
  assertEquals(dec.decode(okRun.outputBytes), "hello-vfs");
  assertEquals(okRun.fsWrites, 1);
  assertEquals(okRun.fsReads, 1);

  const escapeRun = await runBytesWasm(
    compiled.emitted.mod,
    "write_and_read",
    enc.encode("../etc/passwd"),
    { outputKind: "bytes" },
  );
  assertEquals(dec.decode(escapeRun.outputBytes), "denied");
  assertEquals(escapeRun.fsWrites, 0);
});

Deno.test("Virtualized SimHttp & SimDb (Effect::Http, Effect::Db) and 8-bit WIT export work in browser V8 host", async () => {
  const [
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    specParserMod,
    plateLinkerMod,
    orchestratorMod,
  ] = await Promise.all([
    loadBootstrapMod("sexpr_lexer"),
    loadBootstrapMod("sexpr_parser"),
    loadBootstrapMod("ir_checker"),
    loadBootstrapMod("wasm_emit"),
    loadBootstrapMod("spec_parser"),
    loadBootstrapMod("plate_linker"),
    loadBootstrapMod("orchestrator"),
  ]);

  const specMd = `# edge_cache
## Permissions
- Only: alloc, http, db
## Behavior
### \`fetch_and_cache(url: bytes, key: bytes) -> bytes\`
`;
  const modSrc = `(module edge_cache
    (fn fetch_and_cache
      (params (ref url bytes) (ref key bytes))
      (eff alloc http db)
      (ret bytes)
      (body
        (let body (host http.get url))
        (if (ne (host http.last_status) 200)
          (then (ret "http-err")))
        (if (not (host db.put key body))
          (then (ret "db-err")))
        (ret (host db.get key)))))`;

  const compiled = await compileSourceWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    modSrc,
  );
  assert(compiled.ok && compiled.emitted, "edge_cache must compile");
  assert(compiled.check.effects.includes("http"), "must detect http effect");
  assert(compiled.check.effects.includes("db"), "must detect db effect");

  const verified = await verifySpecPipelineWithWasm(
    { specParserMod, plateLinkerMod, orchestratorMod },
    specMd,
    modSrc,
    compiled,
  );
  assert(verified.ok, `8-bit pipeline failed: ${verified.failures.join("; ")}`);
  assert(
    verified.wit.includes("import http-get: func(url: list<u8>) -> list<u8>;"),
    "WIT must export http-get",
  );
  assert(
    verified.wit.includes(
      "import db-put: func(key: list<u8>, value: list<u8>) -> bool;",
    ),
    "WIT must export db-put",
  );

  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const hostOpts = {
    httpAllowedHosts: ["api.example.test"],
    httpRoutes: {
      "GET https://api.example.test/v1": {
        status: 200,
        body: "cached-ok",
        latencyMs: 25,
      },
    },
    dbAllowedPrefixes: ["cache:"],
  };

  const okRun = await runRawBufsWasm(
    compiled.emitted.mod,
    "fetch_and_cache",
    [
      [enc.encode("https://api.example.test/v1"), 27],
      [enc.encode("cache:v1"), 8],
    ],
    { outputKind: "bytes", hostOpts },
  );
  assertEquals(dec.decode(okRun.outputBytes), "cached-ok");
  assertEquals(okRun.httpRequests, 1);
  assertEquals(okRun.httpBlocked, 0);
  assertEquals(okRun.virtualElapsedMs, 25n);
  assertEquals(okRun.dbWrites, 1);
  assertEquals(okRun.dbReads, 1);

  const blockedHost = await runRawBufsWasm(
    compiled.emitted.mod,
    "fetch_and_cache",
    [
      [enc.encode("https://evil.invalid/v1"), 23],
      [enc.encode("cache:v1"), 8],
    ],
    { outputKind: "bytes", hostOpts },
  );
  assertEquals(dec.decode(blockedHost.outputBytes), "http-err");
  assertEquals(blockedHost.httpBlocked, 1);
  assertEquals(blockedHost.httpLastStatus, 403);

  const blockedPrefix = await runRawBufsWasm(
    compiled.emitted.mod,
    "fetch_and_cache",
    [
      [enc.encode("https://api.example.test/v1"), 27],
      [enc.encode("secret:v1"), 9],
    ],
    { outputKind: "bytes", hostOpts },
  );
  assertEquals(dec.decode(blockedPrefix.outputBytes), "db-err");
  assertEquals(blockedPrefix.dbBlocked, 1);
});

Deno.test("Bounded SimChan (stream<list<u8>>) and virtualized SimNet (Effect::Net) execute deterministically in V8", async () => {
  const [
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    specParserMod,
    plateLinkerMod,
    orchestratorMod,
  ] = await Promise.all([
    loadBootstrapMod("sexpr_lexer"),
    loadBootstrapMod("sexpr_parser"),
    loadBootstrapMod("ir_checker"),
    loadBootstrapMod("wasm_emit"),
    loadBootstrapMod("spec_parser"),
    loadBootstrapMod("plate_linker"),
    loadBootstrapMod("orchestrator"),
  ]);

  const specMd = `# stream_net_bridge
## Permissions
- Only: alloc, async, net
## Behavior
### \`bridge(addr: bytes, msg: bytes) -> bytes\`
`;
  const modSrc = `(module stream_net_bridge
    (fn bridge
      (params (ref addr bytes) (ref msg bytes))
      (eff alloc async net)
      (ret bytes)
      (body
        (let ch (host chan.new 1))
        (let _ok1 (host chan.send ch msg))
        (let _bp (host chan.send ch "overflow"))
        (do (host chan.close ch))
        (let frame (host chan.recv ch))
        (let sock (host net.connect addr))
        (if (lt sock 0)
          (then (ret "net-blocked")))
        (if (not (host net.send sock frame))
          (then
            (do (host net.close sock))
            (ret "net-drop")))
        (let reply (host net.recv sock))
        (do (host net.close sock))
        (ret reply))))`;

  const compiled = await compileSourceWithWasm(
    lexerMod,
    parserMod,
    checkerMod,
    emitterMod,
    modSrc,
  );
  assert(compiled.ok && compiled.emitted, "stream_net_bridge must compile");
  assert(compiled.check.effects.includes("async"), "must detect async effect");
  assert(compiled.check.effects.includes("net"), "must detect net effect");

  const verified = await verifySpecPipelineWithWasm(
    { specParserMod, plateLinkerMod, orchestratorMod },
    specMd,
    modSrc,
    compiled,
  );
  assert(
    verified.ok,
    `16-bit pipeline failed: ${verified.failures.join("; ")}`,
  );
  assert(
    verified.wit.includes("import chan-new: func(cap: s64) -> s64;"),
    "WIT must export chan-new",
  );
  assert(
    verified.wit.includes("import net-connect: func(addr: list<u8>) -> s64;"),
    "WIT must export net-connect",
  );

  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const hostOpts = {
    netAllowedAddrs: ["echo.internal:7000"],
    netPeers: {
      "echo.internal:7000": { echo: true, latencyMs: 12 },
    },
  };

  const okRun = await runRawBufsWasm(
    compiled.emitted.mod,
    "bridge",
    [
      [enc.encode("echo.internal:7000"), 18],
      [enc.encode("hello-wasi03"), 12],
    ],
    { outputKind: "bytes", hostOpts },
  );
  assertEquals(dec.decode(okRun.outputBytes), "hello-wasi03");
  assertEquals(okRun.chanSends, 1);
  assertEquals(okRun.chanRecvs, 1);
  assertEquals(okRun.chanBackpressure, 1);
  assertEquals(okRun.netConnects, 1);
  assertEquals(okRun.netSends, 1);
  assertEquals(okRun.netRecvs, 1);
  assertEquals(okRun.virtualElapsedMs, 24n);

  const blocked = await runRawBufsWasm(
    compiled.emitted.mod,
    "bridge",
    [
      [enc.encode("evil.invalid:443"), 16],
      [enc.encode("hi"), 2],
    ],
    { outputKind: "bytes", hostOpts },
  );
  assertEquals(dec.decode(blocked.outputBytes), "net-blocked");
  assertEquals(blocked.netBlocked, 1);
});
