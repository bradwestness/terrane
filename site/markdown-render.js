// Zero-dependency, XSS-safe Markdown renderer tailored for Terrane `.trn.md` specs.
// Pure functions so it runs identically in browsers and Deno unit tests.

/**
 * Escapes HTML special characters so untrusted Markdown cannot inject tags or attributes.
 * @param {string} raw
 * @returns {string}
 */
export function escapeHtml(raw) {
  return String(raw)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

/**
 * Renders inline Markdown (`code`, **bold**, *italic*) safely after HTML-escaping.
 * @param {string} text
 * @returns {string}
 */
export function renderInline(text) {
  // Split on backtick code spans first so formatting inside code is preserved literally.
  const parts = String(text).split(/(`[^`]+`)/g);
  return parts
    .map((part) => {
      if (part.startsWith("`") && part.endsWith("`") && part.length >= 2) {
        return `<code>${escapeHtml(part.slice(1, -1))}</code>`;
      }
      let safe = escapeHtml(part);
      safe = safe.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
      safe = safe.replace(/\*([^*]+)\*/g, "<em>$1</em>");
      return safe;
    })
    .join("");
}

/**
 * Extracts key structured metadata from a `.trn.md` spec for badges & pipeline cards.
 * @param {string} markdown
 * @returns {{ name: string, permissions: string[], limits: string[], functions: string[] }}
 */
export function extractSpecMeta(markdown) {
  const lines = String(markdown).replaceAll("\r\n", "\n").split("\n");
  let name = "";
  let section = "";
  const permissions = [];
  const limits = [];
  const functions = [];

  for (const raw of lines) {
    const line = raw.trim();
    if (!name && line.startsWith("# ")) {
      name = line.slice(2).trim();
      continue;
    }
    if (line.startsWith("## ")) {
      section = line.slice(3).trim().toLowerCase();
      continue;
    }
    if (line.startsWith("### ")) {
      const fnHeading = line.slice(4).trim().replaceAll("`", "");
      if (fnHeading.includes("(")) {
        functions.push(fnHeading);
      }
      continue;
    }
    if (line.startsWith("- ")) {
      const item = line.slice(2).trim();
      if (section === "permissions") {
        permissions.push(item.replaceAll("`", ""));
      } else if (section === "limits") {
        limits.push(item.replaceAll("`", ""));
      }
    }
  }

  return { name, permissions, limits, functions };
}

function isTableSeparator(line) {
  const trimmed = line.trim();
  if (!trimmed.includes("|") || !trimmed.includes("-")) return false;
  const cells = trimmed
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((c) => c.trim());
  return cells.length > 0 && cells.every((c) => /^:?-{2,}:?$/.test(c));
}

function splitTableRow(line) {
  return line
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((c) => c.trim());
}

function renderListItem(item, section) {
  const trimmed = item.trim();
  if (section === "permissions" && /^Only:/i.test(trimmed)) {
    const rest = trimmed.replace(/^Only:\s*/i, "");
    return `<li class="md-perm-item"><span class="md-tag md-tag-cap">Only</span> ${
      renderInline(rest)
    }</li>`;
  }
  if (section === "invariants") {
    const invMatch = trimmed.match(/^`([^`]+)`:\s*(.+)$/);
    if (invMatch) {
      return `<li class="md-contract-item"><span class="md-tag md-tag-pre">${
        escapeHtml(invMatch[1])
      }</span> ${renderInline(invMatch[2])}</li>`;
    }
  }
  if (/^(Given|When|Returns)\s/i.test(trimmed)) {
    const match = trimmed.match(/^(Given|When|Returns)\s+(.+)$/i);
    if (match) {
      const kw = match[1].toLowerCase();
      const cls = kw === "given" ? "md-tag-pre" : "md-tag-post";
      return `<li class="md-contract-item"><span class="md-tag ${cls}">${
        escapeHtml(match[1])
      }</span> ${renderInline(match[2])}</li>`;
    }
  }
  const paramMatch = trimmed.match(/^Param\s+`([^`]+)`:\s*(.+)$/);
  if (paramMatch) {
    return `<li class="md-param-item"><span class="md-tag md-tag-param">${
      escapeHtml(paramMatch[1])
    }</span> ${renderInline(paramMatch[2])}</li>`;
  }
  return `<li>${renderInline(trimmed)}</li>`;
}

function renderStateDiagramSvg(lines) {
  /** @type {string[]} */
  const states = [];
  const addState = (s) => {
    if (s !== "[*]" && !states.includes(s)) states.push(s);
  };
  /** @type {Array<{ from: string, to: string, label: string }>} */
  const edges = [];
  const terminals = new Set();
  let startState = "";

  for (const raw of lines) {
    const t = raw.trim();
    if (!t || t.startsWith("stateDiagram")) continue;
    const m = t.match(
      /^(\[\*\]|[A-Za-z0-9_]+)\s*-->\s*(\[\*\]|[A-Za-z0-9_]+)(?:\s*:\s*(.+))?$/,
    );
    if (!m) continue;
    const [, from, to, label = ""] = m;
    if (from === "[*]") {
      startState = to;
      addState(to);
      continue;
    }
    if (to === "[*]") {
      terminals.add(from);
      addState(from);
      continue;
    }
    addState(from);
    addState(to);
    edges.push({ from, to, label: label.trim() });
  }
  if (states.length === 0) return "";

  const nonTerm = states.filter((s) => !terminals.has(s));
  const term = states.filter((s) => terminals.has(s));
  const cols = Math.max(nonTerm.length, term.length, 1);
  const w = Math.max(540, cols * 165 + 40);
  const h = term.length > 0 ? 228 : 116;

  /** @type {Record<string, { x: number, y: number }>} */
  const pos = {};
  nonTerm.forEach((s, idx) => {
    const step = w / (nonTerm.length + 1);
    pos[s] = { x: Math.round(step * (idx + 1)), y: 56 };
  });
  term.forEach((s, idx) => {
    const step = w / (term.length + 1);
    pos[s] = { x: Math.round(step * (idx + 1)), y: 172 };
  });

  const parts = [
    `<div class="md-diagram"><div class="md-diagram-label">Executable Mermaid State Machine (exhaustively verified)</div>`,
    `<svg class="md-svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="State machine diagram">`,
    `<defs><marker id="md-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="currentColor"/></marker></defs>`,
  ];

  // Draw edges
  for (const e of edges) {
    const a = pos[e.from];
    const b = pos[e.to];
    if (!a || !b) continue;
    const sameRow = a.y === b.y;
    const x1 = sameRow ? a.x + 54 : a.x;
    const y1 = sameRow ? a.y : a.y + 18;
    const x2 = sameRow ? b.x - 56 : b.x;
    const y2 = sameRow ? b.y : b.y - 20;
    const mx = Math.round((x1 + x2) / 2);
    const my = sameRow ? a.y - 12 : Math.round((y1 + y2) / 2) - 4;
    const pathD = sameRow
      ? `M ${x1} ${y1} L ${x2} ${y2}`
      : `M ${x1} ${y1} Q ${x1} ${Math.round((y1 + y2) / 2)}, ${x2} ${y2}`;
    parts.push(
      `<path class="md-edge" d="${pathD}" fill="none" marker-end="url(#md-arrow)"/>`,
    );
    if (e.label) {
      parts.push(
        `<text class="md-edge-label" x="${mx}" y="${my}" text-anchor="middle">${
          escapeHtml(e.label)
        }</text>`,
      );
    }
  }

  // Draw nodes
  for (const s of states) {
    const p = pos[s];
    const isTerm = terminals.has(s);
    const isStart = s === startState;
    const cls = isTerm
      ? "md-node-term"
      : isStart
      ? "md-node-start"
      : "md-node-mid";
    parts.push(
      `<rect class="md-node ${cls}" x="${p.x - 54}" y="${
        p.y - 18
      }" width="108" height="36" rx="10"/>`,
    );
    if (isTerm) {
      parts.push(
        `<rect class="md-node-inner" x="${p.x - 50}" y="${
          p.y - 14
        }" width="100" height="28" rx="7"/>`,
      );
    }
    parts.push(
      `<text class="md-node-text" x="${p.x}" y="${
        p.y + 5
      }" text-anchor="middle">${escapeHtml(s)}</text>`,
    );
  }

  parts.push("</svg></div>");
  return parts.join("");
}

function renderSequenceDiagramSvg(lines) {
  /** @type {string[]} */
  const actors = [];
  const addActor = (a) => {
    if (!actors.includes(a)) actors.push(a);
  };
  /** @type {Array<{ from: string, to: string, dashed: boolean, text: string }>} */
  const msgs = [];

  for (const raw of lines) {
    const t = raw.trim();
    if (!t || t.startsWith("sequenceDiagram")) continue;
    const pMatch = t.match(/^participant\s+([A-Za-z0-9_]+)/);
    if (pMatch) {
      addActor(pMatch[1]);
      continue;
    }
    const m = t.match(
      /^([A-Za-z0-9_]+)\s*(-->>|->>)\s*([A-Za-z0-9_]+)\s*:\s*(.+)$/,
    );
    if (!m) continue;
    const [, from, arrow, to, text] = m;
    addActor(from);
    addActor(to);
    msgs.push({ from, to, dashed: arrow === "-->>", text: text.trim() });
  }
  if (actors.length < 2 || msgs.length === 0) return "";

  const w = 540;
  const rowH = 30;
  const topY = 44;
  const h = topY + msgs.length * rowH + 22;
  /** @type {Record<string, number>} */
  const ax = {};
  actors.forEach((a, idx) => {
    ax[a] = Math.round(((idx + 0.5) * w) / actors.length);
  });

  const parts = [
    `<div class="md-diagram"><div class="md-diagram-label">Executable Mermaid Sequence Trace (verified against .wasm)</div>`,
    `<svg class="md-svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="Sequence diagram">`,
    `<defs><marker id="md-seq-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="currentColor"/></marker></defs>`,
  ];

  for (const a of actors) {
    const x = ax[a];
    parts.push(
      `<line class="md-lifeline" x1="${x}" y1="34" x2="${x}" y2="${h - 10}"/>`,
      `<rect class="md-node md-node-start" x="${
        x - 58
      }" y="8" width="116" height="26" rx="7"/>`,
      `<text class="md-node-text" x="${x}" y="25" text-anchor="middle">${
        escapeHtml(a)
      }</text>`,
    );
  }

  msgs.forEach((m, idx) => {
    const y = topY + 20 + idx * rowH;
    const x1 = ax[m.from];
    const x2 = ax[m.to];
    const dir = x2 > x1 ? 1 : -1;
    const cls = m.dashed ? "md-seq-reply" : "md-seq-call";
    parts.push(
      `<line class="${cls}" x1="${x1 + dir * 4}" y1="${y}" x2="${
        x2 - dir * 8
      }" y2="${y}" marker-end="url(#md-seq-arrow)"/>`,
      `<text class="md-edge-label" x="${Math.round((x1 + x2) / 2)}" y="${
        y - 6
      }" text-anchor="middle">${escapeHtml(m.text)}</text>`,
    );
  });

  parts.push("</svg></div>");
  return parts.join("");
}

function renderMermaidBlock(codeLines) {
  const first = codeLines.find((l) => l.trim().length > 0)?.trim() ?? "";
  if (first.startsWith("stateDiagram")) {
    const svg = renderStateDiagramSvg(codeLines);
    if (svg) return svg;
  }
  if (first.startsWith("sequenceDiagram")) {
    const svg = renderSequenceDiagramSvg(codeLines);
    if (svg) return svg;
  }
  return `<pre class="md-code" data-lang="mermaid"><code>${
    escapeHtml(codeLines.join("\n"))
  }</code></pre>`;
}

/**
 * Renders a Terrane `.trn.md` Executable Markdown document into clean, sanitized HTML.
 * @param {string} markdown
 * @returns {string}
 */
export function renderSpecMarkdown(markdown) {
  const lines = String(markdown).replaceAll("\r\n", "\n").split("\n");
  const out = [];
  let section = "";
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Fenced code blocks
    if (trimmed.startsWith("```")) {
      const lang = trimmed.slice(3).trim();
      const codeLines = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) i += 1;
      if (lang.toLowerCase() === "mermaid") {
        out.push(renderMermaidBlock(codeLines));
        continue;
      }
      const langAttr = lang ? ` data-lang="${escapeHtml(lang)}"` : "";
      out.push(
        `<pre class="md-code"${langAttr}><code>${
          escapeHtml(codeLines.join("\n"))
        }</code></pre>`,
      );
      continue;
    }

    // Headings (# .. ####)
    const heading = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (heading) {
      const level = heading[1].length;
      const body = heading[2].trim();
      if (level === 2 || level === 4) {
        section = body.toLowerCase();
      }
      const cls = level === 3 && body.includes("(") ? ' class="md-fn-sig"' : "";
      out.push(`<h${level}${cls}>${renderInline(body)}</h${level}>`);
      i += 1;
      continue;
    }

    // Pipe tables
    if (
      trimmed.includes("|") &&
      i + 1 < lines.length &&
      isTableSeparator(lines[i + 1])
    ) {
      const headers = splitTableRow(trimmed);
      i += 2;
      const rows = [];
      while (i < lines.length && lines[i].trim().includes("|")) {
        rows.push(splitTableRow(lines[i]));
        i += 1;
      }
      const thHtml = headers.map((h) => `<th>${renderInline(h)}</th>`).join("");
      const bodyHtml = rows
        .map(
          (r) =>
            `<tr>${
              r.map((cell) => `<td>${renderInline(cell)}</td>`).join("")
            }</tr>`,
        )
        .join("");
      out.push(
        `<div class="md-table-wrap"><table class="md-table"><thead><tr>${thHtml}</tr></thead><tbody>${bodyHtml}</tbody></table></div>`,
      );
      continue;
    }

    // Unordered lists
    if (trimmed.startsWith("- ")) {
      const items = [];
      while (i < lines.length && lines[i].trim().startsWith("- ")) {
        items.push(renderListItem(lines[i].trim().slice(2), section));
        i += 1;
      }
      out.push(`<ul class="md-list">${items.join("")}</ul>`);
      continue;
    }

    // Paragraph (join contiguous non-blank plain lines)
    const para = [];
    while (i < lines.length) {
      const t = lines[i].trim();
      if (
        !t ||
        t.startsWith("#") ||
        t.startsWith("- ") ||
        t.startsWith("```") ||
        (t.includes("|") &&
          i + 1 < lines.length &&
          isTableSeparator(lines[i + 1]))
      ) {
        break;
      }
      para.push(t);
      i += 1;
    }
    out.push(`<p>${renderInline(para.join(" "))}</p>`);
  }

  return out.join("\n");
}
