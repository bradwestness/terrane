# tree-sitter-terrane

Tree-sitter grammar and editor queries (`highlights.scm`, `locals.scm`, `indents.scm`, `folds.scm`)
for **Terrane** (`.trn` canonical SSA/ANF S-expression IR).

## Generate & Test Locally

```bash
cd editors/tree-sitter-terrane
tree-sitter generate
tree-sitter test
```

## Neovim (`nvim-treesitter` + `terrane lsp`)

```lua
-- Register the Terrane parser from this repository (or a standalone mirror)
local parser_config = require("nvim-treesitter.parsers").get_parser_configs()
parser_config.terrane = {
  install_info = {
    url = "https://github.com/bradwestness/terrane",
    location = "editors/tree-sitter-terrane",
    files = { "src/parser.c" },
    branch = "main",
  },
  filetype = "terrane",
}

vim.filetype.add({
  extension = { trn = "terrane" },
  pattern = { [".*%.trn%.v%.md"] = "markdown" },
})

-- Attach Terrane's built-in stdio LSP server
vim.api.nvim_create_autocmd("FileType", {
  pattern = { "terrane", "markdown" },
  callback = function(ev)
    if ev.match == "markdown" and not ev.file:match("%.trn%.v%.md$") then return end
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
[language-server.terrane-lsp]
command = "terrane"
args = ["lsp"]

[[language]]
name = "terrane"
scope = "source.terrane"
injection-regex = "terrane|trn"
file-types = ["trn"]
comment-token = ";"
indent = { tab-width = 2, unit = "  " }
language-servers = ["terrane-lsp"]

[[grammar]]
name = "terrane"
source = { git = "https://github.com/bradwestness/terrane", rev = "main", subpath = "editors/tree-sitter-terrane" }
```

Then run `hx --grammar fetch && hx --grammar build`.

## Zed

Point a local Zed dev extension at `editors/tree-sitter-terrane` for `.trn` syntax highlighting
and register `terrane lsp` as the language server for `Terrane` and `Markdown` (`.trn.v.md`).
See [docs/Editor-Setup.md](../../docs/Editor-Setup.md) for the complete editor setup guide.
