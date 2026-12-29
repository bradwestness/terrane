function assert(cond, msg) {
  if (!cond) throw new Error(msg || "assertion failed");
}

async function readText(relFromSiteTests) {
  return await Deno.readTextFile(new URL(relFromSiteTests, import.meta.url));
}

async function readJson(relFromSiteTests) {
  return JSON.parse(await readText(relFromSiteTests));
}

function collectRegexPatterns(node, out = []) {
  if (!node || typeof node !== "object") return out;
  if (Array.isArray(node)) {
    for (const item of node) collectRegexPatterns(item, out);
    return out;
  }
  for (const k of ["match", "begin", "end"]) {
    if (typeof node[k] === "string") out.push(node[k]);
  }
  for (const v of Object.values(node)) {
    if (v && typeof v === "object") collectRegexPatterns(v, out);
  }
  return out;
}

Deno.test("tree-sitter-terrane grammar.js, tree-sitter.json, queries, and corpus are consistent", async () => {
  const tsJson = await readJson(
    "../../editors/tree-sitter-terrane/tree-sitter.json",
  );
  assert(
    Array.isArray(tsJson.grammars) && tsJson.grammars[0]?.name === "terrane",
    "tree-sitter.json must register terrane grammar",
  );
  assert(
    tsJson.grammars[0].scope === "source.terrane",
    "tree-sitter.json scope must be source.terrane",
  );

  // Evaluate grammar.js with a minimal Tree-sitter DSL mock to verify syntax and rule completeness.
  const grammarSrc = await readText(
    "../../editors/tree-sitter-terrane/grammar.js",
  );
  const dsl = {
    grammar: (spec) => spec,
    seq: (...a) => ({ type: "SEQ", members: a }),
    choice: (...a) => ({ type: "CHOICE", members: a }),
    repeat: (x) => ({ type: "REPEAT", content: x }),
    repeat1: (x) => ({ type: "REPEAT1", content: x }),
    optional: (x) => ({ type: "OPTIONAL", content: x }),
    token: (x) => ({ type: "TOKEN", content: x }),
    field: (name, content) => ({ type: "FIELD", name, content }),
    alias: (content, value) => ({ type: "ALIAS", content, value }),
    prec: Object.assign((n, x) => ({ type: "PREC", n, x }), {
      left: (n, x) => ({ type: "PREC_LEFT", n, x }),
      right: (n, x) => ({ type: "PREC_RIGHT", n, x }),
    }),
  };
  const mod = { exports: null };
  const fn = new Function(
    "module",
    "exports",
    ...Object.keys(dsl),
    grammarSrc,
  );
  fn(mod, {}, ...Object.values(dsl));
  const spec = mod.exports;
  assert(
    spec && spec.name === "terrane",
    "grammar.js must export terrane spec",
  );

  const ruleProxy = new Proxy({}, {
    get: (_, prop) => ({ type: "SYMBOL", name: String(prop) }),
  });
  const requiredRules = [
    "source_file",
    "comment",
    "module_form",
    "use_form",
    "const_form",
    "struct_form",
    "enum_form",
    "fn_type_form",
    "fn_form",
    "params_clause",
    "param_decl",
    "ownership_mode",
    "eff_clause",
    "capability",
    "contract_form",
    "let_form",
    "host_call",
    "hole_expr",
    "primitive_type",
    "typed_hole",
  ];
  for (const r of requiredRules) {
    assert(typeof spec.rules[r] === "function", `missing grammar rule: ${r}`);
    spec.rules[r](ruleProxy);
  }

  for (
    const q of ["highlights.scm", "locals.scm", "indents.scm", "folds.scm"]
  ) {
    const text = await readText(
      `../../editors/tree-sitter-terrane/queries/${q}`,
    );
    assert(text.trim().length > 20, `query file ${q} must be non-empty`);
  }
  const corpus = await readText(
    "../../editors/tree-sitter-terrane/test/corpus/terrane.txt",
  );
  assert(
    corpus.includes("clamp_transfer"),
    "corpus must cover contract module",
  );
  assert(corpus.includes("(hole ?todo)"), "corpus must cover typed holes");
});

Deno.test("tree-sitter-tarmac grammar.js, tree-sitter.json, queries, and corpus are consistent", async () => {
  const tsJson = await readJson(
    "../../editors/tree-sitter-tarmac/tree-sitter.json",
  );
  assert(
    Array.isArray(tsJson.grammars) && tsJson.grammars[0]?.name === "tarmac",
    "tree-sitter.json must register tarmac grammar",
  );
  assert(
    tsJson.grammars[0].scope === "text.html.tarmac",
    "tree-sitter.json scope must be text.html.tarmac",
  );
  assert(
    Array.isArray(tsJson.grammars[0]["file-types"]) &&
      tsJson.grammars[0]["file-types"].includes("tmc.html"),
    "tree-sitter.json must include tmc.html",
  );

  const grammarSrc = await readText(
    "../../editors/tree-sitter-tarmac/grammar.js",
  );
  const dsl = {
    grammar: (spec) => spec,
    seq: (...a) => ({ type: "SEQ", members: a }),
    choice: (...a) => ({ type: "CHOICE", members: a }),
    repeat: (x) => ({ type: "REPEAT", content: x }),
    repeat1: (x) => ({ type: "REPEAT1", content: x }),
    optional: (x) => ({ type: "OPTIONAL", content: x }),
    token: (x) => ({ type: "TOKEN", content: x }),
    field: (name, content) => ({ type: "FIELD", name, content }),
    alias: (content, value) => ({ type: "ALIAS", content, value }),
    prec: Object.assign((n, x) => ({ type: "PREC", n, x }), {
      left: (n, x) => ({ type: "PREC_LEFT", n, x }),
      right: (n, x) => ({ type: "PREC_RIGHT", n, x }),
    }),
  };
  const mod = { exports: null };
  const fn = new Function(
    "module",
    "exports",
    ...Object.keys(dsl),
    grammarSrc,
  );
  fn(mod, {}, ...Object.values(dsl));
  const spec = mod.exports;
  assert(spec && spec.name === "tarmac", "grammar.js must export tarmac spec");

  const ruleProxy = new Proxy({}, {
    get: (_, prop) => ({ type: "SYMBOL", name: String(prop) }),
  });
  const requiredRules = [
    "template",
    "params_directive",
    "param_decl",
    "param_type",
    "extends_directive",
    "include_directive",
    "yield_directive",
    "slot_block",
    "if_block",
    "else_clause",
    "each_block",
    "raw_directive",
    "asset_directive",
    "svg_directive",
    "wasm_directive",
    "interpolation",
    "member_expr",
    "content",
  ];
  for (const r of requiredRules) {
    assert(typeof spec.rules[r] === "function", `missing grammar rule: ${r}`);
    spec.rules[r](ruleProxy);
  }

  for (
    const q of [
      "highlights.scm",
      "injections.scm",
      "indents.scm",
      "folds.scm",
    ]
  ) {
    const text = await readText(
      `../../editors/tree-sitter-tarmac/queries/${q}`,
    );
    assert(text.trim().length > 20, `query file ${q} must be non-empty`);
  }
  const inj = await readText(
    "../../editors/tree-sitter-tarmac/queries/injections.scm",
  );
  assert(
    inj.includes('injection.language "html"'),
    "injections.scm must inject html into Tarmac content nodes",
  );
  const corpus = await readText(
    "../../editors/tree-sitter-tarmac/test/corpus/tarmac.txt",
  );
  assert(
    corpus.includes("@extends('layouts/base.tmc.html')"),
    "corpus must cover @extends with .tmc.html",
  );
  assert(
    corpus.includes("@each(item in items)"),
    "corpus must cover @each loops",
  );
});

Deno.test("terrane-vscode manifest, language configs, and TextMate grammars compile cleanly", async () => {
  const pkg = await readJson("../../editors/terrane-vscode/package.json");
  assert(
    pkg.name === "terrane" && pkg.publisher === "bradwestness",
    "unexpected package identity",
  );
  assert(
    pkg.main === "./extension.js",
    "extension entry must be ./extension.js",
  );
  assert(
    !pkg.dependencies || Object.keys(pkg.dependencies).length === 0,
    "terrane-vscode must remain zero-npm-dependency",
  );
  const langIds = new Set((pkg.contributes?.languages || []).map((l) => l.id));
  assert(
    langIds.has("terrane") && langIds.has("terrane-spec") &&
      langIds.has("tarmac"),
    "missing language IDs",
  );
  const tarmacLang = pkg.contributes.languages.find((l) => l.id === "tarmac");
  assert(
    tarmacLang.extensions.includes(".tmc.html") &&
      tarmacLang.extensions.includes(".tmc.xml") &&
      tarmacLang.extensions.includes(".tmc.svg"),
    "tarmac language must register compound .tmc.* extensions",
  );

  await readJson("../../editors/terrane-vscode/language-configuration.json");
  await readJson(
    "../../editors/terrane-vscode/spec-language-configuration.json",
  );
  await readJson(
    "../../editors/terrane-vscode/tarmac-language-configuration.json",
  );

  const extJs = await readText("../../editors/terrane-vscode/extension.js");
  assert(
    extJs.includes('language: "tarmac"'),
    "extension.js must attach terrane lsp to tarmac documents",
  );

  const trnTm = await readJson(
    "../../editors/terrane-vscode/syntaxes/terrane.tmLanguage.json",
  );
  const specTm = await readJson(
    "../../editors/terrane-vscode/syntaxes/terrane-spec.tmLanguage.json",
  );
  const tarmacTm = await readJson(
    "../../editors/terrane-vscode/syntaxes/tarmac.tmLanguage.json",
  );
  const paveTm = await readJson(
    "../../editors/terrane-vscode/syntaxes/pave-html.injection.tmLanguage.json",
  );

  assert(trnTm.scopeName === "source.terrane", "terrane scopeName mismatch");
  assert(
    specTm.scopeName === "text.md.terrane-spec",
    "terrane-spec scopeName mismatch",
  );
  assert(
    tarmacTm.scopeName === "text.html.tarmac",
    "tarmac scopeName mismatch",
  );
  assert(
    paveTm.scopeName === "text.html.pave.injection",
    "pave injection scopeName mismatch",
  );

  for (
    const [label, grammar] of [
      ["trn", trnTm],
      ["spec", specTm],
      ["tarmac", tarmacTm],
      ["pave", paveTm],
    ]
  ) {
    const patterns = collectRegexPatterns(grammar);
    assert(
      patterns.length >= 3,
      `${label} grammar expected >= 3 regex patterns`,
    );
    for (const pat of patterns) {
      // Ensure every TextMate regex compiles cleanly as a standard RegExp.
      new RegExp(pat, "u");
    }
  }

  // Spot-check key token matches against real syntax patterns.
  const fnRe = new RegExp(trnTm.repository["fn-decl"].match);
  assert(fnRe.test("(fn clamp_transfer"), "fn-decl pattern must match (fn ...");
  const hostRe = new RegExp(trnTm.repository["host-call"].match);
  assert(
    hostRe.test("(host fs.read_bytes"),
    "host-call pattern must match (host fs.read_bytes",
  );
  const sigRe = new RegExp(specTm.repository["export-signature-heading"].match);
  assert(
    sigRe.test("### `clamp_transfer(amount: int) -> int`"),
    "spec signature pattern must match VerifiedMark heading",
  );
  const tmcPathRe = new RegExp(tarmacTm.repository["path-directive"].match);
  assert(
    tmcPathRe.test("@extends('layouts/base.tmc.html')"),
    "tarmac path-directive must match @extends('layouts/base.tmc.html')",
  );
  const paveTagRe = new RegExp(paveTm.patterns[1].match);
  assert(
    paveTagRe.test("<pave-copy>"),
    "pave injection must match <pave-copy>",
  );
});

Deno.test("linguist pack, .gitattributes, and Editor-Setup docs are consistent", async () => {
  const ling = await readText("../../editors/linguist/languages.terrane.yml");
  assert(
    ling.includes("tm_scope: source.terrane"),
    "linguist YAML must use source.terrane",
  );
  assert(ling.includes('".trn"'), "linguist YAML must register .trn");
  assert(
    ling.includes("tm_scope: text.html.tarmac"),
    "linguist YAML must register text.html.tarmac",
  );
  assert(
    ling.includes('".tmc.html"'),
    "linguist YAML must register .tmc.html",
  );

  const attrs = await readText("../../.gitattributes");
  assert(
    attrs.includes("**/.trn/**/*.trn linguist-generated=true"),
    ".gitattributes must preserve **/.trn/**/*.trn linguist-generated=true",
  );

  const doc = await readText("../../docs/Editor-Setup.md");
  for (
    const needle of [
      "terrane-vscode",
      "tree-sitter-terrane",
      "tree-sitter-tarmac",
      ".tmc.html",
      "terrane lsp",
      "terrane mcp",
    ]
  ) {
    assert(doc.includes(needle), `Editor-Setup.md missing ${needle}`);
  }
});
