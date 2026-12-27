// Client-side search, copy-code buttons, and mobile navigation drawer for Terrane Docs.
(function () {
  const input = document.getElementById("docs-search-input");
  const resultsEl = document.getElementById("docs-search-results");
  const menuBtn = document.getElementById("docs-menu-toggle");
  const sidebar = document.getElementById("docs-sidebar");
  let indexData = null;
  let activeIdx = -1;

  if (menuBtn && sidebar) {
    menuBtn.addEventListener("click", () => {
      const open = sidebar.classList.toggle("open");
      menuBtn.setAttribute("aria-expanded", open ? "true" : "false");
    });
  }

  for (const btn of document.querySelectorAll(".docs-copy-btn")) {
    btn.addEventListener("click", async () => {
      const block = btn.closest(".docs-code-block");
      const code = block ? block.querySelector("code") : null;
      if (!code || !navigator.clipboard) return;
      try {
        await navigator.clipboard.writeText(code.textContent || "");
        const span = btn.querySelector("span");
        if (span) {
          const prev = span.textContent;
          span.textContent = "Copied";
          setTimeout(() => {
            span.textContent = prev;
          }, 1400);
        }
      } catch (_err) {
        // Ignore clipboard permission errors
      }
    });
  }

  async function ensureIndex() {
    if (indexData !== null) return indexData;
    try {
      const resp = await fetch("search-index.json");
      if (resp.ok) {
        indexData = await resp.json();
      } else {
        indexData = [];
      }
    } catch (_err) {
      indexData = [];
    }
    return indexData;
  }

  function scoreDoc(doc, terms) {
    const titleL = (doc.title || "").toLowerCase();
    const secL = (doc.section || "").toLowerCase();
    const headsL = (doc.headings || []).join(" ").toLowerCase();
    const textL = (doc.text || "").toLowerCase();
    let score = 0;
    for (const t of terms) {
      let hit = false;
      if (titleL.includes(t)) {
        score += 12;
        hit = true;
      }
      if (secL.includes(t)) {
        score += 5;
        hit = true;
      }
      if (headsL.includes(t)) {
        score += 6;
        hit = true;
      }
      if (textL.includes(t)) {
        score += 2;
        hit = true;
      }
      if (!hit) return 0;
    }
    return score;
  }

  function makeSnippet(text, term) {
    if (!text) return "";
    const low = text.toLowerCase();
    const pos = term ? low.indexOf(term) : 0;
    const start = Math.max(0, pos - 40);
    const slice = text.slice(start, start + 115).trim();
    return (start > 0 ? "…" : "") + slice +
      (start + 115 < text.length ? "…" : "");
  }

  function renderResults(matches, firstTerm) {
    if (!resultsEl) return;
    resultsEl.textContent = "";
    activeIdx = -1;
    if (!matches.length) {
      const empty = document.createElement("div");
      empty.className = "docs-search-empty";
      empty.textContent = "No matching guides found.";
      resultsEl.appendChild(empty);
      resultsEl.hidden = false;
      return;
    }
    for (const m of matches.slice(0, 8)) {
      const a = document.createElement("a");
      a.className = "docs-search-item";
      a.href = m.href;

      const sec = document.createElement("span");
      sec.className = "docs-search-item-sec";
      sec.textContent = m.section;

      const title = document.createElement("span");
      title.className = "docs-search-item-title";
      title.textContent = m.title;

      const snip = document.createElement("span");
      snip.className = "docs-search-item-snip";
      snip.textContent = makeSnippet(m.text, firstTerm);

      a.appendChild(sec);
      a.appendChild(title);
      a.appendChild(snip);
      resultsEl.appendChild(a);
    }
    resultsEl.hidden = false;
  }

  if (input && resultsEl) {
    input.addEventListener("input", async () => {
      const q = input.value.trim().toLowerCase();
      if (!q) {
        resultsEl.hidden = true;
        return;
      }
      const docs = await ensureIndex();
      const terms = q.split(/\s+/).filter(Boolean);
      const ranked = docs
        .map((d) => ({ doc: d, score: scoreDoc(d, terms) }))
        .filter((x) => x.score > 0)
        .sort((a, b) => b.score - a.score)
        .map((x) => x.doc);
      renderResults(ranked, terms[0] || "");
    });

    input.addEventListener("keydown", (e) => {
      const links = resultsEl.querySelectorAll("a.docs-search-item");
      if (e.key === "Escape") {
        resultsEl.hidden = true;
        input.blur();
        return;
      }
      if (!links.length) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        activeIdx = (activeIdx + 1) % links.length;
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        activeIdx = (activeIdx - 1 + links.length) % links.length;
      } else if (e.key === "Enter" && activeIdx >= 0) {
        e.preventDefault();
        links[activeIdx].click();
        return;
      } else {
        return;
      }
      links.forEach((el, i) => el.classList.toggle("active", i === activeIdx));
    });

    document.addEventListener("click", (e) => {
      if (!resultsEl.contains(e.target) && e.target !== input) {
        resultsEl.hidden = true;
      }
    });

    document.addEventListener("keydown", (e) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (
          sidebar && !sidebar.classList.contains("open") &&
          globalThis.innerWidth <= 860
        ) {
          sidebar.classList.add("open");
        }
        input.focus();
        input.select();
      }
    });
  }
})();
