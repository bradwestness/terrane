# Editor, Tree-sitter, LSP & MCP Setup

Terrane ships first-class editor support directly inside this repository under `editors/`, pairing
syntax highlighting for `.trn`, `.trn.v.md`, and **Tarmac** view templates (`.tmc.html`,
`.tmc.xml`, `.tmc.rss`, `.tmc.atom`, `.tmc.svg`, `.tmc.txt`, `.tmc.md`, `.tmc.json`, plus legacy
`views/*.html`) with Terrane's built-in stdio language server (`terrane lsp`) and MCP compiler
oracle (`terrane mcp`).

---

## VS Code, Cursor & VSCodium (`editors/terrane-vscode/`)

The zero-dependency **Terrane** extension (`bradwestness.terrane`) provides:

- **Syntax highlighting** for `.trn` (`source.terrane`), `.trn.v.md` (`text.md.terrane-spec`, with
  embedded `.trn` and Mermaid fences), and **Tarmac** templates (`.tmc.html` / `.tmc.*` via
  `text.html.tarmac` + `text.html.basic`, highlighting `@params`, `@extends`/`@slot`/`@yield`/
  `@include`, `@if`/`@each`, `@raw`/`@asset`/`@svg`/`@wasm`, `{{ ... }}`, `pave-*` attributes, and
  `<pave-copy>`, `<pave-dialog>`, `<pave-toast>`, `<pave-tabs>`, `<pave-hotkey>` Light-DOM Web
  Components).
- **Live `terrane lsp` integration** across `.trn`, `.trn.v.md`, and `.tmc.*` Tarmac templates
  (live template diagnostics, `@extends`/`@include`/`@asset`/`@svg`/`@wasm`/`{{ param }}` hover &
  go-to-definition, and Tarmac document outline symbols) over stdio JSON-RPC 2.0 with zero
  `node_modules`.
- **Automatic `terrane mcp` registration** via VS Code's `mcpServerDefinitionProviders` API plus a
  one-click `Terrane: Copy MCP Config` command.
- **Verification commands:** `Terrane: Verify Active Spec / Plate`, `Terrane: Verify Workspace`,
  and `Terrane: Run Plate Tests`.

### Install from Source (`.vsix`)

```bash
cd editors/terrane-vscode
npx @vscode/vsce package --no-dependencies
code --install-extension terrane-1.0.0.vsix
```

### Settings

```json
{
  "terrane.binaryPath": "terrane",
  "terrane.platesDir": "",
  "terrane.lsp.enable": true,
  "terrane.mcp.enable": true
}
```

---

## Neovim (`tree-sitter-terrane` + `tree-sitter-tarmac` + `terrane lsp`)

Point `nvim-treesitter` at `editors/tree-sitter-terrane` (`.trn`) and `editors/tree-sitter-tarmac`
(`.tmc.*` with combined HTML injection via `queries/injections.scm`), and attach `terrane lsp`:

```lua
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
  extension = { trn = "terrane" },
  pattern = {
    [".*%.trn%.v%.md$"] = "markdown",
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
  pattern = { "terrane", "tarmac", "markdown" },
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

---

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

---

## Zed & Other LSP Clients

Any editor supporting standard stdio LSP (`Content-Length` JSON-RPC 2.0) can launch:

```bash
terrane lsp
```

And any MCP-capable AI coding client (Claude Code, Cursor, VS Code Copilot, Windsurf) can attach
Terrane's 13-tool compiler oracle via:

```json
{
  "mcpServers": {
    "terrane": {
      "command": "terrane",
      "args": ["mcp"]
    }
  }
}
```

See [[MCP Compiler Oracle|MCP-Oracle]] for the complete tool reference and
[`editors/linguist/README.md`](https://github.com/bradwestness/terrane/blob/main/editors/linguist/README.md)
for GitHub PR diff-collapse (`.gitattributes`) and `github-linguist` grammar packaging.
