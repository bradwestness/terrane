#!/usr/bin/env python3
"""Compile docs/*.md into a first-class, zero-Node static documentation portal under site-dist/docs/."""
from __future__ import annotations

import html
import json
import pathlib
import re
import sys
from dataclasses import dataclass

from syntax_highlight import highlight_code

LUCIDE_SEARCH = '<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>'
LUCIDE_MENU = '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="4" x2="20" y1="12" y2="12"/><line x1="4" x2="20" y1="6" y2="6"/><line x1="4" x2="20" y1="18" y2="18"/></svg>'
LUCIDE_COPY = '<svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>'
LUCIDE_CHEVRON_LEFT = '<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 18-6-6 6-6"/></svg>'
LUCIDE_CHEVRON_RIGHT = '<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>'
LUCIDE_CHEVRON_DOWN = '<svg class="docs-nav-chevron" xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>'
LUCIDE_EXT = '<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>'
LUCIDE_MOON = '<svg class="icon-moon" xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>'
LUCIDE_SUN = '<svg class="icon-sun" xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>'


@dataclass
class NavItem:
    label: str
    href: str
    page_slug: str | None  # None for external links
    section: str


def slugify(text: str, used: set[str]) -> str:
    clean = re.sub(r"`[^`]*`", lambda m: m.group(0)[1:-1], text)
    clean = re.sub(r"<[^>]+>", "", clean)
    s = re.sub(r"[^a-z0-9]+", "-", clean.lower()).strip("-") or "section"
    base = s
    n = 2
    while s in used:
        s = f"{base}-{n}"
        n += 1
    used.add(s)
    return s


def strip_md_inline(text: str) -> str:
    text = re.sub(r"\[\[([^\]|]+)\|([^\]]+)\]\]", r"\1", text)
    text = re.sub(r"\[\[([^\]]+)\]\]", r"\1", text)
    text = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text)
    text = re.sub(r"[`*_~]", "", text)
    text = re.sub(r"<[^>]+>", " ", text)
    return re.sub(r"\s+", " ", text).strip()


def resolve_doc_href(target: str, known_pages: set[str], root: pathlib.Path | None = None) -> str:
    t = target.strip()
    if t.startswith(("http://", "https://", "#", "mailto:")):
        if "github.com/bradwestness/terrane/wiki/" in t:
            tail = t.split("/wiki/", 1)[1]
            page, *frag = tail.split("#", 1)
            if page in known_pages:
                return f"{page}.html" + (f"#{frag[0]}" if frag else "")
        return t
    if t.startswith("../"):
        rel = t[3:]
        path_part, *frag = rel.split("#", 1)
        kind = "tree" if (root is not None and (root / path_part).is_dir()) else "blob"
        return f"https://github.com/bradwestness/terrane/{kind}/main/{path_part}" + (f"#{frag[0]}" if frag else "")
    if t.endswith(".md") or ".md#" in t:
        page_part, *frag = t.split("#", 1)
        stem = pathlib.Path(page_part).stem
        if stem in known_pages:
            return f"{stem}.html" + (f"#{frag[0]}" if frag else "")
    page, *frag = t.split("#", 1)
    if page in known_pages:
        return f"{page}.html" + (f"#{frag[0]}" if frag else "")
    return t


def render_inline(text: str, known_pages: set[str]) -> str:
    code_slots: list[str] = []

    def stash_code(m: re.Match[str]) -> str:
        idx = len(code_slots)
        code_slots.append(f"<code>{html.escape(m.group(1))}</code>")
        return f"\x00CODE{idx}\x00"

    s = re.sub(r"`([^`]+)`", stash_code, text)

    # Protect safe inline HTML tags (<kbd>, <br>, <sub>, <sup>) before escaping
    s = html.escape(s, quote=False)
    s = s.replace("&lt;br&gt;", "<br />").replace("&lt;br/&gt;", "<br />").replace("&lt;br /&gt;", "<br />")

    # Wikilinks: [[Label|Page]] or [[Label\|Page]] or [[Page]]
    def repl_wiki(m: re.Match[str]) -> str:
        raw = m.group(1).replace("\\|", "|")
        if "|" in raw:
            label, target = raw.split("|", 1)
        else:
            label, target = raw, raw
        href = resolve_doc_href(target, known_pages)
        return f'<a href="{html.escape(href, quote=True)}">{label}</a>'

    s = re.sub(r"\[\[([^\]]+)\]\]", repl_wiki, s)

    # Markdown links: [label](url)
    def repl_link(m: re.Match[str]) -> str:
        label, url = m.group(1), m.group(2)
        href = resolve_doc_href(url, known_pages)
        ext = href.startswith(("http://", "https://"))
        rel = ' target="_blank" rel="noopener"' if ext else ""
        return f'<a href="{html.escape(href, quote=True)}"{rel}>{label}</a>'

    s = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", repl_link, s)

    # Bold & italic
    s = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", s)
    s = re.sub(r"(?<!\*)\*([^*]+)\*(?!\*)", r"<em>\1</em>", s)

    for idx, code_html in enumerate(code_slots):
        s = s.replace(f"\x00CODE{idx}\x00", code_html)
    return s


def is_table_sep(line: str) -> bool:
    s = line.strip()
    if "|" not in s:
        return False
    cells = [c.strip() for c in s.strip("|").split("|")]
    return bool(cells) and all(re.fullmatch(r":?-{2,}:?", c) for c in cells)


def split_table_row(line: str) -> list[str]:
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|"):
        s = s[:-1]
    parts: list[str] = []
    buf: list[str] = []
    i = 0
    in_code = False
    wiki_depth = 0
    while i < len(s):
        ch = s[i]
        if ch == "`":
            in_code = not in_code
            buf.append(ch)
        elif not in_code and s[i : i + 2] == "[[":
            wiki_depth += 1
            buf.append("[[")
            i += 2
            continue
        elif not in_code and wiki_depth > 0 and s[i : i + 2] == "]]":
            wiki_depth -= 1
            buf.append("]]")
            i += 2
            continue
        elif ch == "\\" and i + 1 < len(s) and s[i + 1] == "|":
            buf.append("|")
            i += 1
        elif ch == "|" and not in_code and wiki_depth == 0:
            parts.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
        i += 1
    parts.append("".join(buf).strip())
    return parts


def render_markdown(md_text: str, known_pages: set[str]) -> tuple[str, str, list[tuple[int, str, str]], str]:
    """Returns (title, html_body, headings[(level, id, text)], plain_text)."""
    lines = md_text.replace("\r\n", "\n").split("\n")
    out: list[str] = []
    headings: list[tuple[int, str, str]] = []
    used_ids: set[str] = set()
    title = ""
    i = 0
    n = len(lines)

    while i < n:
        line = lines[i]
        stripped = line.strip()

        if not stripped:
            i += 1
            continue

        # Horizontal rule
        if re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", stripped):
            out.append("<hr />")
            i += 1
            continue

        # Fenced code block (3+ backticks)
        m_fence = re.match(r"^(`{3,})(.*)$", stripped)
        if m_fence:
            fence = m_fence.group(1)
            lang = m_fence.group(2).strip()
            i += 1
            code_lines: list[str] = []
            while i < n and not lines[i].strip().startswith(fence):
                code_lines.append(lines[i])
                i += 1
            if i < n:
                i += 1
            code_body = highlight_code("\n".join(code_lines), lang)
            lang_label = html.escape(lang) if lang else "text"
            cls = f" language-{html.escape(lang, quote=True)}" if lang else ""
            out.append(
                f'<div class="docs-code-block">'
                f'<div class="docs-code-head"><span class="docs-code-lang">{lang_label}</span>'
                f'<button type="button" class="docs-copy-btn" aria-label="Copy code">{LUCIDE_COPY}<span>Copy</span></button></div>'
                f'<pre class="code-plate{cls}"><code>{code_body}</code></pre></div>'
            )
            continue

        # Pass-through <details> / <summary> / </details>
        if stripped.startswith("<details") or stripped.startswith("</details") or stripped.startswith("<summary"):
            if stripped.startswith("<details"):
                out.append('<details class="docs-details">')
            elif stripped.startswith("</details"):
                out.append("</details>")
            else:
                out.append(stripped)
            i += 1
            continue

        # Headings
        m_head = re.match(r"^(#{1,4})\s+(.+)$", stripped)
        if m_head:
            lvl = len(m_head.group(1))
            raw_h = m_head.group(2).strip()
            plain_h = strip_md_inline(raw_h)
            if lvl == 1 and not title:
                title = plain_h
                i += 1
                continue
            hid = slugify(plain_h, used_ids)
            if lvl in (2, 3):
                headings.append((lvl, hid, plain_h))
            out.append(f'<h{lvl} id="{hid}">{render_inline(raw_h, known_pages)}<a class="docs-anchor" href="#{hid}" aria-label="Link to section">#</a></h{lvl}>')
            i += 1
            continue

        # Blockquote / callout
        if stripped.startswith(">"):
            q_lines: list[str] = []
            while i < n and lines[i].strip().startswith(">"):
                q_lines.append(re.sub(r"^>\s?", "", lines[i].strip()))
                i += 1
            inner_html = "<br />".join(render_inline(ql, known_pages) if ql else "" for ql in q_lines)
            inner_html = re.sub(r"(<br />){2,}", "</p><p>", inner_html)
            out.append(f'<aside class="docs-callout"><p>{inner_html}</p></aside>')
            continue

        # Table
        if "|" in stripped and i + 1 < n and is_table_sep(lines[i + 1]):
            headers = split_table_row(line)
            i += 2
            rows: list[list[str]] = []
            while i < n and lines[i].strip() and "|" in lines[i]:
                rows.append(split_table_row(lines[i]))
                i += 1
            ths = "".join(f'<th scope="col">{render_inline(c, known_pages)}</th>' for c in headers)
            trs = []
            for row in rows:
                tds = "".join(f"<td>{render_inline(c, known_pages)}</td>" for c in row)
                trs.append(f"<tr>{tds}</tr>")
            out.append(
                f'<div class="table-scroll"><table class="booktabs"><thead><tr>{ths}</tr></thead>'
                f'<tbody>{"".join(trs)}</tbody></table></div>'
            )
            continue

        # Unordered list
        if re.match(r"^[-*]\s+", stripped):
            items: list[str] = []
            while i < n and re.match(r"^\s*[-*]\s+", lines[i]):
                item_txt = re.sub(r"^\s*[-*]\s+", "", lines[i])
                i += 1
                while i < n and lines[i].startswith("  ") and not re.match(r"^\s*[-*]\s+", lines[i]):
                    item_txt += " " + lines[i].strip()
                    i += 1
                items.append(f"<li>{render_inline(item_txt, known_pages)}</li>")
            out.append(f'<ul>{"".join(items)}</ul>')
            continue

        # Ordered list
        if re.match(r"^\d+\.\s+", stripped):
            items = []
            while i < n and re.match(r"^\s*\d+\.\s+", lines[i]):
                item_txt = re.sub(r"^\s*\d+\.\s+", "", lines[i])
                i += 1
                while i < n and lines[i].startswith("   ") and not re.match(r"^\s*\d+\.\s+", lines[i]):
                    item_txt += " " + lines[i].strip()
                    i += 1
                items.append(f"<li>{render_inline(item_txt, known_pages)}</li>")
            out.append(f'<ol>{"".join(items)}</ol>')
            continue

        # Paragraph
        p_lines: list[str] = [stripped]
        i += 1
        while i < n:
            nxt = lines[i].strip()
            if (
                not nxt
                or nxt.startswith(("#", ">", "```", "<details", "</details", "<summary"))
                or re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", nxt)
                or re.match(r"^[-*]\s+", nxt)
                or re.match(r"^\d+\.\s+", nxt)
                or ("|" in nxt and i + 1 < n and is_table_sep(lines[i + 1]))
            ):
                break
            p_lines.append(nxt)
            i += 1
        out.append(f'<p>{render_inline(" ".join(p_lines), known_pages)}</p>')

    plain = strip_md_inline(re.sub(r"```[\s\S]*?```", " ", md_text))
    return title, "\n".join(out), headings, plain


def parse_sidebar(sidebar_md: str, known_pages: set[str]) -> list[tuple[str, list[NavItem]]]:
    sections: list[tuple[str, list[NavItem]]] = []
    cur_sec = "Documentation"
    cur_items: list[NavItem] = []

    for raw in sidebar_md.splitlines():
        line = raw.strip()
        if line.startswith("### "):
            if cur_items:
                sections.append((cur_sec, cur_items))
                cur_items = []
            cur_sec = strip_md_inline(line[4:].strip())
        elif line == "---":
            if cur_items:
                sections.append((cur_sec, cur_items))
                cur_items = []
            cur_sec = "Ecosystem"
        elif line.startswith("- "):
            rest = line[2:].strip()
            m_wiki = re.search(r"\[\[([^\]]+)\]\]", rest)
            m_md = re.search(r"\[([^\]]+)\]\(([^)]+)\)", rest)
            if m_wiki:
                inner = m_wiki.group(1)
                if "|" in inner:
                    label, target = inner.split("|", 1)
                else:
                    label, target = inner, inner
                slug = target.strip()
                href = f"{slug}.html" if slug in known_pages else resolve_doc_href(slug, known_pages)
                cur_items.append(NavItem(label=strip_md_inline(label), href=href, page_slug=slug if slug in known_pages else None, section=cur_sec))
            elif m_md:
                label, url = m_md.group(1), m_md.group(2)
                if url == "https://terrane.westness.cc/api/":
                    url = "../api/index.html"
                elif url == "https://terrane.westness.cc":
                    url = "../"
                cur_items.append(NavItem(label=strip_md_inline(label), href=url, page_slug=None, section=cur_sec))

    if cur_items:
        sections.append((cur_sec, cur_items))
    return sections


def render_page(
    slug: str,
    title: str,
    section: str,
    body_html: str,
    headings: list[tuple[int, str, str]],
    sections: list[tuple[str, list[NavItem]]],
    prev_item: NavItem | None,
    next_item: NavItem | None,
    description: str,
) -> str:
    sidebar_parts: list[str] = []
    for sec_idx, (sec_name, items) in enumerate(sections):
        has_active = any(it.page_slug == slug for it in items)
        lis = []
        for it in items:
            active = ' aria-current="page" class="active"' if it.page_slug == slug else ""
            ext = it.href.startswith(("http://", "https://"))
            rel = ' target="_blank" rel="noopener"' if ext else ""
            icon = f" {LUCIDE_EXT}" if ext else ""
            lis.append(f'<li><a href="{html.escape(it.href, quote=True)}"{active}{rel}>{html.escape(it.label)}{icon}</a></li>')
        if sec_idx == 0:
            sidebar_parts.append(
                f'<div class="docs-nav-group docs-nav-static"><div class="docs-nav-title">{html.escape(sec_name)}</div>'
                f'<ul>{"".join(lis)}</ul></div>'
            )
        else:
            open_attr = " open" if (has_active or (slug == "Home" and sec_name == "Guides")) else ""
            sidebar_parts.append(
                f'<details class="docs-nav-group"{open_attr}>'
                f'<summary class="docs-nav-summary">'
                f'<span class="docs-nav-summary-label">{html.escape(sec_name)}</span>'
                f'<span class="docs-nav-summary-meta"><span class="docs-nav-count">{len(items)}</span>{LUCIDE_CHEVRON_DOWN}</span>'
                f'</summary>'
                f'<ul>{"".join(lis)}</ul></details>'
            )
    sidebar_html = "\n".join(sidebar_parts)

    toc_items = []
    for lvl, hid, htxt in headings:
        cls = ' class="toc-sub"' if lvl == 3 else ""
        toc_items.append(f'<li{cls}><a href="#{hid}">{html.escape(htxt)}</a></li>')
    toc_html = (
        f'<aside class="docs-onpage" aria-label="On this page"><div class="docs-onpage-sticky">'
        f'<div class="toc-heading">On This Page</div><ul class="docs-onpage-list">{"".join(toc_items)}</ul>'
        f'</div></aside>'
        if toc_items
        else ""
    )

    pager_left = (
        f'<a class="docs-pager-link docs-pager-prev" href="{html.escape(prev_item.href, quote=True)}">'
        f'<span class="docs-pager-dir">{LUCIDE_CHEVRON_LEFT} Previous</span>'
        f'<span class="docs-pager-label">{html.escape(prev_item.label)}</span></a>'
        if prev_item
        else "<span></span>"
    )
    pager_right = (
        f'<a class="docs-pager-link docs-pager-next" href="{html.escape(next_item.href, quote=True)}">'
        f'<span class="docs-pager-dir">Next {LUCIDE_CHEVRON_RIGHT}</span>'
        f'<span class="docs-pager-label">{html.escape(next_item.label)}</span></a>'
        if next_item
        else "<span></span>"
    )

    canonical = "https://terrane.westness.cc/docs/" if slug == "Home" else f"https://terrane.westness.cc/docs/{slug}.html"
    edit_url = f"https://github.com/bradwestness/terrane/blob/main/docs/{slug}.md"

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="color-scheme" content="light dark" />
  <title>{html.escape(title)} — Terrane Docs</title>
  <meta name="description" content="{html.escape(description, quote=True)}" />
  <link rel="canonical" href="{canonical}" />
  <meta name="theme-color" content="#f9f6ee" media="(prefers-color-scheme: light)" />
  <meta name="theme-color" content="#1b1814" media="(prefers-color-scheme: dark)" />
  <link rel="icon" href="../assets/icon.png" type="image/png" />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:ital,wght@0,400;0,500;1,400&family=Newsreader:ital,opsz,wght@0,6..72,400;0,6..72,500;0,6..72,600;1,6..72,400&display=swap" rel="stylesheet" />
  <link rel="stylesheet" href="../styles.css" />
  <link rel="stylesheet" href="../docs.css" />
  <script>
    (function () {{
      try {{
        var saved = localStorage.getItem("theme");
        if (saved === "light" || saved === "dark") {{
          document.documentElement.setAttribute("data-theme", saved);
        }}
      }} catch (e) {{}}
    }})();
  </script>
</head>
<body class="docs-body">
  <header class="topbar">
    <div class="topbar-inner">
      <button id="docs-menu-toggle" class="docs-menu-btn" type="button" aria-label="Toggle documentation menu" aria-expanded="false">{LUCIDE_MENU}</button>
      <a class="brand" href="../">
        <img src="../assets/icon.png" alt="Terrane" width="24" height="24" />
        <span class="brand-wordmark">Terrane</span>
        <span class="brand-edition">Documentation</span>
      </a>
      <nav class="nav" aria-label="Primary">
        <a href="../">Overview</a>
        <a href="../pave.html">Pave</a>
        <a href="../weir.html">Weir</a>
        <a href="./" aria-current="page">Docs</a>
        <a href="../videos.html">Videos</a>
        <a href="../#playground">Workbench</a>
        <a href="../api/index.html">API</a>
        <a href="https://github.com/bradwestness/terrane">GitHub</a>
      </nav>
      <button id="theme-toggle" class="theme-toggle" type="button" aria-label="Switch reading lamp theme" title="Switch reading lamp theme">
        {LUCIDE_MOON}{LUCIDE_SUN}
      </button>
    </div>
  </header>

  <div class="docs-shell">
    <aside id="docs-sidebar" class="docs-sidebar" aria-label="Documentation navigation">
      <div class="docs-sidebar-sticky">
        <div class="docs-search-wrap">
          <label class="docs-search-box" for="docs-search-input">
            {LUCIDE_SEARCH}
            <input id="docs-search-input" type="search" placeholder="Search docs…" autocomplete="off" aria-label="Search documentation" />
            <kbd class="docs-kbd">Ctrl K</kbd>
          </label>
          <div id="docs-search-results" class="docs-search-results" hidden></div>
        </div>
        <nav class="docs-nav">
          {sidebar_html}
        </nav>
      </div>
    </aside>

    <main class="docs-main">
      <article class="docs-article">
        <header class="docs-header">
          <p class="article-kicker">{html.escape(section)}</p>
          <h1>{html.escape(title)}</h1>
        </header>
        <div class="docs-prose">
          {body_html}
        </div>
        <nav class="docs-pager" aria-label="Page navigation">
          {pager_left}
          {pager_right}
        </nav>
        <footer class="docs-footer">
          <a href="{edit_url}" target="_blank" rel="noopener">Edit this page on GitHub {LUCIDE_EXT}</a>
          <span>·</span>
          <a href="https://github.com/bradwestness/terrane/discussions" target="_blank" rel="noopener">Discussions {LUCIDE_EXT}</a>
          <span>·</span>
          <a href="../api/index.html">API Reference</a>
          <span>·</span>
          <a href="../pave.html">Pave</a>
          <span>·</span>
          <a href="../weir.html">Weir</a>
        </footer>
      </article>
    </main>

    {toc_html}
  </div>

  <script src="../site-theme.js"></script>
  <script src="../docs-search.js"></script>
</body>
</html>
"""


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: build-docs.py <repo-root> <out-dir>", file=sys.stderr)
        return 2
    root = pathlib.Path(sys.argv[1]).resolve()
    out_dir = pathlib.Path(sys.argv[2]).resolve()
    docs_src = root / "docs"
    docs_out = out_dir / "docs"
    docs_out.mkdir(parents=True, exist_ok=True)

    md_files = sorted(p for p in docs_src.glob("*.md") if not p.name.startswith("_"))
    known_pages = {p.stem for p in md_files}
    sidebar_sections = parse_sidebar((docs_src / "_Sidebar.md").read_text(encoding="utf-8"), known_pages)

    ordered_items: list[NavItem] = []
    slug_to_section: dict[str, str] = {}
    for sec_name, items in sidebar_sections:
        for it in items:
            if it.page_slug:
                if it.page_slug not in slug_to_section:
                    slug_to_section[it.page_slug] = sec_name
                    ordered_items.append(it)
    slug_pos = {it.page_slug: idx for idx, it in enumerate(ordered_items) if it.page_slug}

    search_index: list[dict[str, object]] = []
    for p in md_files:
        slug = p.stem
        raw = p.read_text(encoding="utf-8")
        title, body_html, headings, plain = render_markdown(raw, known_pages)
        if not title:
            title = slug.replace("-", " ")
        sec = slug_to_section.get(slug, "Documentation")
        desc = plain[:180].rstrip() + ("…" if len(plain) > 180 else "")

        idx = slug_pos.get(slug)
        prev_it = ordered_items[idx - 1] if idx is not None and idx > 0 else None
        next_it = ordered_items[idx + 1] if idx is not None and idx + 1 < len(ordered_items) else None

        page_html = render_page(slug, title, sec, body_html, headings, sidebar_sections, prev_it, next_it, desc)
        (docs_out / f"{slug}.html").write_text(page_html, encoding="utf-8")
        if slug == "Home":
            (docs_out / "index.html").write_text(page_html, encoding="utf-8")

        search_index.append(
            {
                "slug": slug,
                "href": "./" if slug == "Home" else f"{slug}.html",
                "title": title,
                "section": sec,
                "headings": [h[2] for h in headings[:24]],
                "text": plain[:2400],
            }
        )

    (docs_out / "search-index.json").write_text(
        json.dumps(search_index, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )

    # Append docs URLs to site-dist/sitemap.xml if present (deduplicated per URL)
    sm_path = out_dir / "sitemap.xml"
    if sm_path.exists():
        sm = sm_path.read_text(encoding="utf-8")
        candidates = ["https://terrane.westness.cc/docs/"] + [
            f"https://terrane.westness.cc/docs/{p.stem}.html"
            for p in md_files
            if p.stem != "Home"
        ]
        extra = [
            f"  <url>\n    <loc>{loc}</loc>\n  </url>"
            for loc in candidates
            if f"<loc>{loc}</loc>" not in sm
        ]
        if "</urlset>" in sm and extra:
            sm = sm.replace("</urlset>", "\n".join(extra) + "\n</urlset>")
            sm_path.write_text(sm, encoding="utf-8")

    print(f"docs portal ok: rendered {len(md_files)} guides to {docs_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
