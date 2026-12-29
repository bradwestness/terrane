// Live Wasm-Backed Syntax Highlighter & Inline LSP Diagnostics for Terrane Playground.
// Drives `.trn` highlighting directly from `sexpr_lexer.wasm` UTF-8 token spans
// (`highlights.scm` taxonomy), highlights `.trn.v.md`, SMT-LIB2, and `.wit` live,
// and aggregates structured `line:col` diagnostics from `spec_parser.wasm`,
// `sexpr_parser.wasm`, `ir_checker.wasm`, and `z3.wasm`.

const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder("utf-8");

const words = (s) => new Set(s.trim().split(/\s+/));

const TRN_KEYWORDS = words(
  "module use as const struct field enum variant fn ghost_fn fn_type params eff ret body " +
    "let let_mut set set_field host if then elif else while for switch match case default " +
    "break continue do arena_scope scope spawn join race select lambda closure fn_ref cap call call_fn",
);

const TRN_CONTRACTS_AND_CAPS = words(
  "req ens inv decreases assert lemma old val mv ref mut " +
    "pure alloc io fs net http db clock rand rng proc async smt dom ffi wasm",
);

const TRN_TYPES = words("i64 i32 f64 bool bytes buf unit int string");

const TRN_OPERATORS = words(
  "add sub mul div div_u rem rem_u neg band bor bxor shl shr shr_u " +
    "eq ne lt lt_u le le_u gt gt_u ge ge_u and or not implies forall exists " +
    "fadd fsub fmul fdiv fmin fmax fabs fneg fsqrt ffloor fceil ftrunc fnearest " +
    "feq fne flt fle fgt fge i64_to_f64 f64_to_i64 f64_to_bits f64_from_bits " +
    "alloc_bytes len load store load_u8 store_u8 copy_bytes subslice_bytes subslice_buf new get make tag",
);

const TRN_NAME_INTRODUCERS = words(
  "fn ghost_fn call module struct enum variant host",
);

const SMT_KEYWORDS = words(
  "declare-const declare-fun define-fun assert check-sat get-model set-logic push pop " +
    "forall exists let ite and or not => Int Bool Array BitVec",
);

const WIT_KEYWORDS = words(
  "package interface world import export func record enum variant flags resource type use",
);

const WIT_TYPES = words(
  "s64 u64 s32 u32 u8 f64 f32 bool string list option result tuple",
);

const NUM_RE = /^-?(?:0x[0-9a-fA-F_]+|[0-9][0-9_]*(?:\.[0-9_]+)?)$/;
const PASCAL_RE = /^[A-Z][A-Za-z0-9_]*$/;
const SPEC_BULLET_RE =
  /^(\s*-\s+)(Only:|Deny:|Allow:|Given\b|When\b|Returns\b|Invariant\b|Decreases\b|Ensures\b|Requires\b|Wasm size:|Memory:|Fuel:|Overflow:|Max [^:]+:)([\s\S]*)$/;
const INLINE_MD_RE = /(`[^`\n]+`|\*\*[^*\n]+\*\*|\b\d+(?:\.\d+)?\b)/g;

export function escapeHtml(text) {
  return String(text)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function span(cls, text) {
  if (!text) return "";
  if (!text.includes("\n")) {
    return `<span class="tok-${cls}">${escapeHtml(text)}</span>`;
  }
  return text
    .split("\n")
    .map((
      part,
    ) => (part ? `<span class="tok-${cls}">${escapeHtml(part)}</span>` : ""))
    .join("\n");
}

function highlightGapComments(text) {
  if (!text) return "";
  if (!text.includes(";")) return escapeHtml(text);
  return text
    .split("\n")
    .map((line) => {
      const idx = line.indexOf(";");
      if (idx === -1) return escapeHtml(line);
      return escapeHtml(line.slice(0, idx)) + span("cm", line.slice(idx));
    })
    .join("\n");
}

function classifyTrnAtom(word, prevWord) {
  if (word.startsWith('"') || word.startsWith('b"')) return "str";
  if (word.startsWith("?")) return "err";
  if (word === "true" || word === "false" || NUM_RE.test(word)) return "num";
  if (TRN_KEYWORDS.has(word)) return "kw";
  if (TRN_CONTRACTS_AND_CAPS.has(word)) return "ct";
  if (TRN_TYPES.has(word)) return "ty";
  if (TRN_OPERATORS.has(word)) return "op";
  if (TRN_NAME_INTRODUCERS.has(prevWord)) return "fn";
  if (PASCAL_RE.test(word)) return "ty";
  return null;
}

function wrapLines(htmlStr, source, errorLines) {
  const lines = htmlStr.split("\n");
  const hasErr = errorLines && errorLines.size > 0;
  const wrapped = lines.map((lineHtml, idx) => {
    const lineNo = idx + 1;
    const cls = hasErr && errorLines.has(lineNo)
      ? "pg-code-line is-error"
      : "pg-code-line";
    const body = lineHtml.length > 0 ? lineHtml : " ";
    return `<span class="${cls}">${body}</span>`;
  });
  // Ensure trailing newline renders with matching vertical height in `<pre>`
  if (source.endsWith("\n") && wrapped.length > 0) {
    wrapped[wrapped.length - 1] = `<span class="${
      hasErr && errorLines.has(lines.length)
        ? "pg-code-line is-error"
        : "pg-code-line"
    }"> </span>`;
  }
  return wrapped.join("");
}

function highlightSexprFallback(source, smt = false) {
  const out = [];
  let i = 0;
  const n = source.length;
  let prevWord = "";
  while (i < n) {
    const ch = source[i];
    if (ch === ";") {
      let j = source.indexOf("\n", i);
      if (j === -1) j = n;
      out.push(span("cm", source.slice(i, j)));
      i = j;
      continue;
    }
    if (ch === "(" || ch === ")") {
      out.push(span("pun", ch));
      if (ch === ")") prevWord = "";
      i += 1;
      continue;
    }
    if (ch === '"' || (ch === "b" && source[i + 1] === '"')) {
      const start = i;
      i += ch === "b" ? 2 : 1;
      while (i < n && source[i] !== '"') {
        i += source[i] === "\\" && i + 1 < n ? 2 : 1;
      }
      if (i < n) i += 1;
      out.push(span("str", source.slice(start, i)));
      prevWord = "";
      continue;
    }
    if (/\s/.test(ch)) {
      let j = i + 1;
      while (j < n && /\s/.test(source[j])) j += 1;
      out.push(escapeHtml(source.slice(i, j)));
      i = j;
      continue;
    }
    let j = i;
    while (j < n && !/\s|[();"]/.test(source[j])) j += 1;
    const word = source.slice(i, j);
    if (smt) {
      if (SMT_KEYWORDS.has(word)) out.push(span("kw", word));
      else if (word === "true" || word === "false" || NUM_RE.test(word)) {
        out.push(span("num", word));
      } else if ("+-*/<=>=".includes(word)) out.push(span("op", word));
      else out.push(escapeHtml(word));
    } else {
      const cls = classifyTrnAtom(word, prevWord);
      out.push(cls ? span(cls, word) : escapeHtml(word));
      prevWord = word;
    }
    i = j;
  }
  return out.join("");
}

/**
 * Highlights `.trn` IR source using live UTF-8 token spans emitted by `sexpr_lexer.wasm`,
 * preserving 100% character-for-character alignment with a transparent `<textarea>` overlay.
 *
 * @param {string} source
 * @param {Array<{ kind: string, text: string, start: number, len: number }> | null} tokens
 * @param {Set<number> | null} [errorLines]
 */
export function highlightTrnFromTokens(source, tokens, errorLines = null) {
  if (!tokens || tokens.length === 0) {
    return wrapLines(highlightSexprFallback(source, false), source, errorLines);
  }
  const srcBytes = UTF8_ENC.encode(source);
  const out = [];
  let cursor = 0;
  let prevWord = "";

  for (const tok of tokens) {
    const start = tok.start;
    const end = start + tok.len;
    if (
      typeof start !== "number" ||
      typeof tok.len !== "number" ||
      start < cursor ||
      end > srcBytes.length
    ) {
      // Token buffer no longer matches edited text (mid-keystroke); use fallback seamlessly.
      return wrapLines(
        highlightSexprFallback(source, false),
        source,
        errorLines,
      );
    }
    if (start > cursor) {
      const gap = UTF8_DEC.decode(srcBytes.subarray(cursor, start));
      out.push(highlightGapComments(gap));
    }
    const raw = UTF8_DEC.decode(srcBytes.subarray(start, end));
    if (tok.kind === "lparen" || tok.kind === "rparen") {
      out.push(span("pun", raw));
      if (tok.kind === "rparen") prevWord = "";
    } else {
      const cls = classifyTrnAtom(raw, prevWord);
      out.push(cls ? span(cls, raw) : escapeHtml(raw));
      prevWord = raw;
    }
    cursor = end;
  }

  if (cursor < srcBytes.length) {
    out.push(highlightGapComments(UTF8_DEC.decode(srcBytes.subarray(cursor))));
  }
  return wrapLines(out.join(""), source, errorLines);
}

function highlightInlineMd(text) {
  let out = "";
  let pos = 0;
  INLINE_MD_RE.lastIndex = 0;
  let match = INLINE_MD_RE.exec(text);
  while (match) {
    if (match.index > pos) out += escapeHtml(text.slice(pos, match.index));
    const tok = match[0];
    if (tok.startsWith("`")) out += span("str", tok);
    else if (tok.startsWith("**")) out += span("kw", tok);
    else out += span("num", tok);
    pos = match.index + tok.length;
    match = INLINE_MD_RE.exec(text);
  }
  if (pos < text.length) out += escapeHtml(text.slice(pos));
  return out;
}

/**
 * Highlights a VerifiedMark `.trn.v.md` specification live with per-line error markers.
 * @param {string} source
 * @param {Set<number> | null} [errorLines]
 */
export function highlightSpecMarkdown(source, errorLines = null) {
  const lines = source.split("\n");
  let fenceLang = "";
  const rendered = [];

  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith("```")) {
      fenceLang = fenceLang ? "" : trimmed.slice(3).trim().toLowerCase();
      rendered.push(span("pun", line));
      continue;
    }
    if (fenceLang) {
      if (fenceLang === "trn" || fenceLang === "lisp") {
        rendered.push(highlightSexprFallback(line, false));
      } else if (fenceLang === "smt2") {
        rendered.push(highlightSexprFallback(line, true));
      } else {
        rendered.push(escapeHtml(line));
      }
      continue;
    }
    if (line.startsWith("### ")) {
      rendered.push(span("pun", "### ") + highlightInlineMd(line.slice(4)));
      continue;
    }
    if (line.startsWith("## ")) {
      rendered.push(span("kw", line));
      continue;
    }
    if (line.startsWith("# ")) {
      rendered.push(span("fn", line));
      continue;
    }
    if (trimmed.startsWith("|") && trimmed.endsWith("|")) {
      const parts = line.split("|");
      rendered.push(
        parts
          .map((cell, idx) =>
            idx === 0 || idx === parts.length - 1
              ? escapeHtml(cell)
              : highlightInlineMd(cell)
          )
          .join(span("pun", "|")),
      );
      continue;
    }
    const bullet = SPEC_BULLET_RE.exec(line);
    if (bullet) {
      rendered.push(
        span("pun", bullet[1]) +
          span("ct", bullet[2]) +
          highlightInlineMd(bullet[3]),
      );
      continue;
    }
    rendered.push(highlightInlineMd(line));
  }

  return wrapLines(rendered.join("\n"), source, errorLines);
}

/** Highlights SMT-LIB2 bundles in the Under the Hood inspector. */
export function highlightSmt2(text) {
  return highlightSexprFallback(text, true);
}

/** Highlights generated `.wit` interfaces in the Under the Hood inspector. */
export function highlightWit(text) {
  return text
    .split("\n")
    .map((line) => {
      const cmIdx = line.indexOf("//");
      const body = cmIdx === -1 ? line : line.slice(0, cmIdx);
      const comment = cmIdx === -1 ? "" : span("cm", line.slice(cmIdx));
      const parts = body.split(/([{}():;,<>]|\s+|->)/);
      const colored = parts
        .map((part) => {
          if (!part) return "";
          if (/^\s+$/.test(part)) return part;
          if (/^[{}():;,<>]$|^->$/.test(part)) return span("pun", part);
          if (WIT_KEYWORDS.has(part)) return span("kw", part);
          if (WIT_TYPES.has(part)) return span("ty", part);
          if (NUM_RE.test(part)) return span("num", part);
          return escapeHtml(part);
        })
        .join("");
      return colored + comment;
    })
    .join("\n");
}

function findSpecBoundaryLine(specText, message) {
  if (!specText) return 1;
  const lines = specText.split("\n");
  const lower = String(message || "").toLowerCase();
  let pattern = null;
  if (lower.includes("capability") || lower.includes("capabilities")) {
    pattern = /^\s*-\s+(?:Only|Allow|Deny):/i;
  } else if (
    lower.includes("wasm") ||
    lower.includes("limit") ||
    lower.includes("ceiling")
  ) {
    pattern = /^\s*-\s+(?:Wasm size|Memory|Fuel):/i;
  } else if (lower.includes("export")) {
    pattern = /^\s*###\s+`/;
  }
  if (pattern) {
    const idx = lines.findIndex((l) => pattern.test(l));
    if (idx >= 0) return idx + 1;
  }
  return 1;
}

/**
 * Extracts structured LSP-style diagnostics across all Wasm passes + live Z3 proofs.
 * @param {any} run
 * @param {any} [proofReport]
 * @param {string} [specText]
 * @returns {Array<{ target: "spec" | "ir", line: number, col: number, severity: "error" | "warning", stage: string, code: string, message: string }>}
 */
export function extractDiagnostics(run, proofReport = null, specText = "") {
  const out = [];
  if (!run) return out;

  if (run.specVerify?.spec && !run.specVerify.spec.ok) {
    out.push({
      target: "spec",
      line: Math.max(1, run.specVerify.spec.line ?? 1),
      col: 1,
      severity: "error",
      stage: "spec_parser.wasm",
      code: "E_SPEC",
      message: run.specVerify.spec.error ||
        "invalid VerifiedMark specification",
    });
  } else if (run.specVerify && !run.specVerify.ok) {
    for (const msg of run.specVerify.failures ?? []) {
      out.push({
        target: "spec",
        line: findSpecBoundaryLine(specText, msg),
        col: 1,
        severity: "error",
        stage: "orchestrator.wasm",
        code: "E_BOUNDARY",
        message: msg,
      });
    }
  }

  if (run.parsed && !run.parsed.ok) {
    out.push({
      target: "ir",
      line: Math.max(1, run.parsed.line ?? 1),
      col: Math.max(1, run.parsed.col ?? 1),
      severity: "error",
      stage: "sexpr_parser.wasm",
      code: "E_PARSE",
      message: run.parsed.error || "S-expression syntax error",
    });
  }

  if (run.check && !run.check.ok) {
    for (const d of run.check.diagnostics ?? []) {
      out.push({
        target: "ir",
        line: Math.max(1, d.line ?? 1),
        col: Math.max(1, d.col ?? 1),
        severity: "error",
        stage: "ir_checker.wasm",
        code: d.code || "E_CHECK",
        message: d.message || "static check failed",
      });
    }
  }

  if (proofReport && !proofReport.allProved) {
    const items = proofReport.results ?? proofReport.obligations ?? [];
    for (const item of items) {
      if (item.status === "proved") continue;
      const witnessObj = item.witness ?? item.counterexample ?? {};
      const pairs = Object.entries(witnessObj)
        .map(([k, v]) => `${k}=${v}`)
        .join(", ");
      const fnPrefix = item.function ? `${item.function}: ` : "";
      const suffix = pairs ? ` (${pairs})` : "";
      out.push({
        target: "ir",
        line: Math.max(1, item.line ?? 1),
        col: Math.max(1, item.col ?? 1),
        severity: "error",
        stage: "z3.wasm",
        code: "Z3_REFUTED",
        message: `${fnPrefix}${item.kind || "contract"} refuted${suffix}`,
      });
    }
  }

  return out;
}
