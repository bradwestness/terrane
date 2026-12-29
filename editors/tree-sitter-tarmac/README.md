# tree-sitter-tarmac

Tree-sitter grammar and editor queries (`highlights.scm`, `injections.scm`, `indents.scm`,
`folds.scm`) for **Tarmac** — Terrane's compile-time verified view & template engine
(`.tmc.html`, `.tmc.xml`, `.tmc.rss`, `.tmc.atom`, `.tmc.svg`, `.tmc.txt`, `.tmc.md`, `.tmc.json`)
shared across **Pave**, **Slipform**, and **Bitumen**.

Host markup (`content`) is injected as HTML via `queries/injections.scm` with `#set! injection.combined`
so tag highlighting and closing-tag balance work cleanly across `@if`, `@each`, `@slot`, and `{{ expr }}`.

## Generate & Test Locally

```bash
cd editors/tree-sitter-tarmac
tree-sitter generate
tree-sitter test
```

## Neovim (`nvim-treesitter` + `terrane lsp`)

```lua
local parser_config = require("nvim-treesitter.parsers").get_parser_configs()
parser_config.tarmac = {
  install_info = {
    url = "https://github.com/bradwestness/terrane",
    location = "editors/tree-sitter-tarmac",
    files = { "src/parser.c" },
    branch = "main",
  },
  filetype = "tarmac",
}

vim.filetype.add({
  pattern = {
    [".*%.tmc%.html$"] = "tarmac",
    [".*%.tmc%.xml$"] = "tarmac",
    [".*%.tmc%.rss$"] = "tarmac",
    [".*%.tmc%.atom$"] = "tarmac",
    [".*%.tmc%.svg$"] = "tarmac",
    [".*%.tmc%.txt$"] = "tarmac",
    [".*%.tmc%.md$"] = "tarmac",
    [".*%.tmc%.json$"] = "tarmac",
  },
})

vim.api.nvim_create_autocmd("FileType", {
  pattern = { "tarmac" },
  callback = function(ev)
    vim.lsp.start({
      name = "terrane-lsp",
      cmd = { "terrane", "lsp" },
      root_dir = vim.fs.root(ev.buf, { "_plate.trn.v.md", "plates", ".git" }),
    })
  end,
})
```

## Helix (`~/.config/helix/languages.toml`)

```toml
[[language]]
name = "tarmac"
scope = "text.html.tarmac"
injection-regex = "tarmac|tmc"
file-types = [
  { glob = "*.tmc.html" },
  { glob = "*.tmc.xml" },
  { glob = "*.tmc.rss" },
  { glob = "*.tmc.atom" },
  { glob = "*.tmc.svg" },
  { glob = "*.tmc.txt" },
  { glob = "*.tmc.md" },
  { glob = "*.tmc.json" },
]
indent = { tab-width = 2, unit = "  " }
language-servers = ["terrane-lsp"]

[[grammar]]
name = "tarmac"
source = { git = "https://github.com/bradwestness/terrane", rev = "main", subpath = "editors/tree-sitter-tarmac" }
```

Then run `hx --grammar fetch && hx --grammar build`.

## Zed

Point a local Zed dev extension at `editors/tree-sitter-tarmac` for `.tmc.*` syntax highlighting
with HTML injection, and attach `terrane lsp` for live Tarmac template diagnostics, parameter/asset/layout
hover, go-to-definition (`@extends`, `@include`, `@asset`, `@svg`, `{{ param }}`), and document symbols.
See [docs/Editor-Setup.md](../../docs/Editor-Setup.md) for the complete editor setup guide.
