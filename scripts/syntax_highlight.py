#!/usr/bin/env python3
"""Zero-dependency build-time syntax highlighter for Terrane docs and project site.

Matches the token taxonomy in `editors/tree-sitter-terrane/queries/highlights.scm`
and `editors/terrane-vscode/` so `.trn`, `.trn.v.md` (VerifiedMark), SMT-LIB2,
shell, JSON, HTML/XML, SQL, GraphQL, HTTP, and TOML/YAML code blocks render with
consistent semantic `<span class="tok-*">` classes and zero runtime JavaScript.
"""
from __future__ import annotations

import html
import pathlib
import re
import sys

TRN_KEYWORDS = frozenset({
    "module", "use", "as", "const", "struct", "field", "enum", "variant",
    "fn", "ghost_fn", "fn_type", "params", "eff", "ret", "body",
    "let", "let_mut", "set", "set_field", "host",
    "if", "then", "elif", "else", "while", "for", "switch", "match",
    "case", "default", "break", "continue", "do", "arena_scope",
    "scope", "spawn", "join", "race", "select", "lambda", "closure",
    "fn_ref", "cap", "call", "call_fn",
})

TRN_CONTRACTS_AND_CAPS = frozenset({
    "req", "ens", "inv", "decreases", "assert", "lemma", "old",
    "val", "mv", "ref", "mut",
    "pure", "alloc", "io", "fs", "net", "http", "db", "clock",
    "rand", "rng", "proc", "async", "smt", "dom", "ffi", "wasm",
})

TRN_TYPES = frozenset({
    "i64", "i32", "f64", "bool", "bytes", "buf", "unit", "int", "string",
})

TRN_OPERATORS = frozenset({
    "add", "sub", "mul", "div", "div_u", "rem", "rem_u", "neg",
    "band", "bor", "bxor", "shl", "shr", "shr_u",
    "eq", "ne", "lt", "lt_u", "le", "le_u", "gt", "gt_u", "ge", "ge_u",
    "and", "or", "not", "implies", "forall", "exists",
    "fadd", "fsub", "fmul", "fdiv", "fmin", "fmax", "fabs", "fneg",
    "fsqrt", "ffloor", "fceil", "ftrunc", "fnearest",
    "feq", "fne", "flt", "fle", "fgt", "fge",
    "i64_to_f64", "f64_to_i64", "f64_to_bits", "f64_from_bits",
    "alloc_bytes", "len", "load", "store", "load_u8", "store_u8",
    "copy_bytes", "subslice_bytes", "subslice_buf", "new", "get", "make", "tag",
})

SMT_KEYWORDS = frozenset({
    "declare-const", "declare-fun", "define-fun", "assert", "check-sat",
    "get-model", "set-logic", "push", "pop", "forall", "exists", "let",
    "ite", "and", "or", "not", "=>", "Int", "Bool", "Array", "BitVec",
})

SHELL_COMMANDS = frozenset({
    "terrane", "brew", "curl", "irm", "iex", "sh", "cd", "docker", "podman",
    "gradle", "xcodebuild", "gh", "git", "python3", "deno", "sha256sum",
})

SQL_KEYWORDS = frozenset({
    "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET",
    "DELETE", "RETURNING", "ORDER", "BY", "LIMIT", "OFFSET", "JOIN", "LEFT",
    "INNER", "ON", "AND", "OR", "NOT", "IN", "AS", "CREATE", "TABLE", "INDEX",
    "PRIMARY", "KEY", "NULL", "COUNT", "FOR", "SKIP", "LOCKED", "BEGIN", "COMMIT",
})

GQL_KEYWORDS = frozenset({
    "type", "input", "enum", "interface", "union", "scalar", "schema",
    "query", "mutation", "subscription", "fragment", "on", "implements", "directive",
})

HTTP_METHODS = frozenset({"GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"})


def _span(cls: str, text: str) -> str:
    return f'<span class="tok-{cls}">{html.escape(text)}</span>'


def highlight_sexpr(code: str, *, smt: bool = False) -> str:
    """Highlight Terrane `.trn` or SMT-LIB2 S-expression source."""
    out: list[str] = []
    i = 0
    n = len(code)
    prev_word = ""
    while i < n:
        ch = code[i]
        if ch == ";":
            j = code.find("\n", i)
            if j == -1:
                j = n
            out.append(_span("cm", code[i:j]))
            i = j
            continue
        if ch in "()":
            out.append(_span("pun", ch))
            prev_word = "" if ch == ")" else prev_word
            i += 1
            continue
        if ch == '"' or (ch == "b" and i + 1 < n and code[i + 1] == '"'):
            start = i
            i += 2 if ch == "b" else 1
            while i < n and code[i] != '"':
                if code[i] == "\\" and i + 1 < n:
                    i += 2
                else:
                    i += 1
            if i < n:
                i += 1
            out.append(_span("str", code[start:i]))
            prev_word = ""
            continue
        if ch.isspace():
            j = i + 1
            while j < n and code[j].isspace():
                j += 1
            out.append(code[i:j])
            i = j
            continue
        j = i
        while j < n and not code[j].isspace() and code[j] not in '();"':
            j += 1
        tok = code[i:j]
        i = j
        if smt:
            if tok in SMT_KEYWORDS:
                cls = "ty" if tok in ("Int", "Bool", "Array", "BitVec") else "kw"
                out.append(_span(cls, tok))
            elif re.fullmatch(r"-?\d+(?:\.\d+)?", tok) or tok in ("true", "false"):
                out.append(_span("num", tok))
            else:
                out.append(html.escape(tok))
            continue

        if tok == "hole" or tok.startswith("?"):
            out.append(_span("err", tok))
        elif tok in ("true", "false") or re.fullmatch(r"-?(?:0x[0-9a-fA-F]+|\d+(?:\.\d+)?)", tok):
            out.append(_span("num", tok))
        elif prev_word in ("fn", "ghost_fn"):
            out.append(_span("fn", tok))
        elif prev_word == "host" or ("." in tok and not tok[0].isdigit()):
            out.append(_span("fn", tok))
        elif "::" in tok:
            out.append(_span("fn", tok))
        elif tok in TRN_KEYWORDS:
            out.append(_span("kw", tok))
        elif tok in TRN_CONTRACTS_AND_CAPS:
            out.append(_span("ct", tok))
        elif tok in TRN_TYPES or (tok[0].isupper() and re.fullmatch(r"[A-Z][A-Za-z0-9_]*", tok)):
            out.append(_span("ty", tok))
        elif tok in TRN_OPERATORS:
            out.append(_span("op", tok))
        else:
            out.append(html.escape(tok))
        prev_word = tok
    return "".join(out)


def _highlight_backticks(raw: str, cls: str = "str") -> str:
    """Highlight inline `` `...` `` spans on raw text without double-escaping HTML."""
    out: list[str] = []
    pos = 0
    for m in re.finditer(r"`[^`\n]+`", raw):
        if m.start() > pos:
            out.append(html.escape(raw[pos : m.start()]))
        out.append(_span(cls, m.group(0)))
        pos = m.end()
    if pos < len(raw):
        out.append(html.escape(raw[pos:]))
    return "".join(out)


def highlight_markdown(code: str) -> str:
    """Highlight VerifiedMark (`.trn.v.md`) and Markdown snippets."""
    lines_out: list[str] = []
    for line in code.split("\n"):
        if re.match(r"^\s*#{1,4}\s+", line):
            m = re.match(r"^(\s*#{1,4}\s+)(.*)$", line)
            assert m is not None
            prefix, rest = m.group(1), m.group(2)
            rest_h = _highlight_backticks(rest, "fn")
            lines_out.append(f'<span class="tok-kw">{html.escape(prefix)}</span><span class="tok-ty">{rest_h}</span>')
            continue
        if line.lstrip().startswith("|"):
            parts = line.split("|")
            rendered = _span("pun", "|").join(
                _span("num", p) if re.fullmatch(r"\s*-?\d+\s*", p)
                else _span("str", p) if '"' in p
                else html.escape(p)
                for p in parts
            )
            lines_out.append(rendered)
            continue

        # Directives and contracts inside list items
        m_dir = re.match(
            r"^(\s*-\s+)(Only|Allow|Deny|Profile|Overflow|Wasm size|Memory|Fuel|Max fn params|Max fn branches|Max loop depth|Max fn lines|Max file lines|Given|When|Then|Returns|Unchecked|Id|Name|Mode|Theme|Window|Icon|TrayIcon|Categories|SingleInstance|Args|Device|AndroidShell|IosShell)(:|\s+)(.*)$",
            line,
        )
        if m_dir:
            lead, kw, sep, rest = m_dir.groups()
            lines_out.append(
                f'{_span("pun", lead)}{_span("ct", kw)}{html.escape(sep)}{_highlight_backticks(rest, "str")}'
            )
            continue

        # General inline backticks
        lines_out.append(_highlight_backticks(line, "str"))
    return "\n".join(lines_out)


def highlight_shell(code: str) -> str:
    """Highlight bash / sh / PowerShell snippets."""
    lines_out: list[str] = []
    for line in code.split("\n"):
        if line.lstrip().startswith("#"):
            lines_out.append(_span("cm", line))
            continue
        out: list[str] = []
        i = 0
        n = len(line)
        while i < n:
            ch = line[i]
            if ch == "#" and (i == 0 or line[i - 1].isspace()):
                out.append(_span("cm", line[i:]))
                break
            if ch in ('"', "'"):
                q = ch
                start = i
                i += 1
                while i < n and line[i] != q:
                    if line[i] == "\\" and q == '"' and i + 1 < n:
                        i += 2
                    else:
                        i += 1
                if i < n:
                    i += 1
                out.append(_span("str", line[start:i]))
                continue
            if ch == "$":
                m = re.match(r"\$(?:env:)?[A-Za-z_][A-Za-z0-9_]*|\$\{[^}]+\}", line[i:])
                if m:
                    out.append(_span("ct", m.group(0)))
                    i += len(m.group(0))
                    continue
            if ch == "-" and (i == 0 or line[i - 1].isspace()):
                m = re.match(r"--?[A-Za-z0-9][A-Za-z0-9_-]*", line[i:])
                if m:
                    out.append(_span("num", m.group(0)))
                    i += len(m.group(0))
                    continue
            if ch.isalpha() or ch == "_":
                m = re.match(r"[A-Za-z_][A-Za-z0-9_.-]*", line[i:])
                assert m is not None
                word = m.group(0)
                is_cmd_pos = i == 0 or line[i - 1] in (" ", "\t", ";", "|", "&", "(")
                after = line[i + len(word) : i + len(word) + 1]
                if is_cmd_pos and after not in ("/", ":") and word in SHELL_COMMANDS:
                    out.append(_span("kw", word))
                else:
                    out.append(html.escape(word))
                i += len(word)
                continue
            out.append(html.escape(ch))
            i += 1
        lines_out.append("".join(out))
    return "\n".join(lines_out)


def highlight_json(code: str) -> str:
    token_re = re.compile(
        r'(?P<key>"(?:\\.|[^"\\])*")(?=\s*:)|(?P<str>"(?:\\.|[^"\\])*")|'
        r'(?P<num>-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|\b(?P<bool>true|false|null)\b'
    )
    out: list[str] = []
    pos = 0
    for m in token_re.finditer(code):
        if m.start() > pos:
            out.append(html.escape(code[pos : m.start()]))
        if m.group("key"):
            out.append(_span("ty", m.group("key")))
        elif m.group("str"):
            out.append(_span("str", m.group("str")))
        elif m.group("num"):
            out.append(_span("num", m.group("num")))
        elif m.group("bool"):
            out.append(_span("kw", m.group("bool")))
        pos = m.end()
    if pos < len(code):
        out.append(html.escape(code[pos:]))
    return "".join(out)


def highlight_generic_keywords(code: str, keywords: frozenset[str], *, case_insensitive: bool = False, comment_prefix: str = "#") -> str:
    lines_out: list[str] = []
    word_re = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|\b[A-Za-z_][A-Za-z0-9_]*\b|\b-?\d+(?:\.\d+)?\b')
    for line in code.split("\n"):
        if comment_prefix and line.lstrip().startswith(comment_prefix):
            lines_out.append(_span("cm", line))
            continue
        out: list[str] = []
        pos = 0
        for m in word_re.finditer(line):
            if m.start() > pos:
                out.append(html.escape(line[pos : m.start()]))
            tok = m.group(0)
            if tok[0] in ('"', "'"):
                out.append(_span("str", tok))
            elif tok[0].isdigit() or (tok[0] == "-" and len(tok) > 1):
                out.append(_span("num", tok))
            elif (tok.upper() if case_insensitive else tok) in keywords:
                out.append(_span("kw", tok))
            else:
                out.append(html.escape(tok))
            pos = m.end()
        if pos < len(line):
            out.append(html.escape(line[pos:]))
        lines_out.append("".join(out))
    return "\n".join(lines_out)


def highlight_http(code: str) -> str:
    lines_out: list[str] = []
    for line in code.split("\n"):
        if line.lstrip().startswith(("#", "###")):
            lines_out.append(_span("cm", line))
            continue
        m_req = re.match(r"^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)(\s+)(\S+)(.*)$", line)
        if m_req:
            meth, sp, url, tail = m_req.groups()
            lines_out.append(f'{_span("kw", meth)}{sp}{_span("str", url)}{html.escape(tail)}')
            continue
        m_hdr = re.match(r"^([A-Za-z0-9-]+)(:\s*)(.*)$", line)
        if m_hdr and not line.lstrip().startswith("{"):
            lines_out.append(f'{_span("ty", m_hdr.group(1))}{html.escape(m_hdr.group(2))}{_span("str", m_hdr.group(3))}')
            continue
        lines_out.append(highlight_json(line) if line.lstrip().startswith(("{", "[", '"')) else html.escape(line))
    return "\n".join(lines_out)


def highlight_code(code: str, lang: str) -> str:
    """Return HTML-escaped, syntax-highlighted markup for a fenced code block."""
    key = (lang or "").strip().lower()
    if key in ("trn", "terrane", "lisp", "sexpr"):
        return highlight_sexpr(code, smt=False)
    if key in ("smt", "smt2", "smtlib", "smtlib2"):
        return highlight_sexpr(code, smt=True)
    if key in ("markdown", "md", "v.md", "verifiedmark"):
        return highlight_markdown(code)
    if key in ("bash", "sh", "shell", "zsh", "powershell", "pwsh", "console"):
        return highlight_shell(code)
    if key in ("json", "jsonc"):
        return highlight_json(code)
    if key == "sql":
        return highlight_generic_keywords(code, SQL_KEYWORDS, case_insensitive=True, comment_prefix="--")
    if key in ("graphql", "gql"):
        return highlight_generic_keywords(code, GQL_KEYWORDS, case_insensitive=False, comment_prefix="#")
    if key == "http":
        return highlight_http(code)
    if key in ("toml", "yaml", "yml"):
        lines_out = []
        for line in code.split("\n"):
            if line.lstrip().startswith("#"):
                lines_out.append(_span("cm", line))
            elif re.match(r"^\s*\[[^\]]+\]\s*$", line):
                lines_out.append(_span("kw", line))
            elif m := re.match(r"^(\s*[A-Za-z0-9_.-]+)(\s*[:=]\s*)(.*)$", line):
                val = m.group(3)
                val_h = _span("str", val) if ('"' in val or "'" in val) else (
                    _span("num", val) if re.fullmatch(r"-?\d+(?:\.\d+)?|true|false", val.strip()) else html.escape(val)
                )
                lines_out.append(f'{_span("ty", m.group(1))}{html.escape(m.group(2))}{val_h}')
            else:
                lines_out.append(html.escape(line))
        return "\n".join(lines_out)
    return html.escape(code)


def highlight_html_file(path: pathlib.Path) -> int:
    """Highlight static `<pre class="code-plate language-..."><code>...</code></pre>` blocks in-place."""
    src = path.read_text(encoding="utf-8")
    count = 0

    def repl(m: re.Match[str]) -> str:
        nonlocal count
        prefix, lang, raw_inner, suffix = m.groups()
        if '<span class="tok-' in raw_inner:
            return m.group(0)
        decoded = html.unescape(raw_inner)
        count += 1
        return f"{prefix}{highlight_code(decoded, lang)}{suffix}"

    updated = re.sub(
        r'(<pre class="code-plate[^"]*language-([a-zA-Z0-9_.-]+)[^"]*"><code>)([\s\S]*?)(</code></pre>)',
        repl,
        src,
    )
    if count > 0:
        path.write_text(updated, encoding="utf-8")
    return count


if __name__ == "__main__":
    total = 0
    for arg in sys.argv[1:]:
        total += highlight_html_file(pathlib.Path(arg))
    print(f"syntax-highlight ok: highlighted {total} static code block(s)")
