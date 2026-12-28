# Terrane for VS Code & Open VSX

Zero-dependency Visual Studio Code / Cursor / VSCodium extension for **Terrane** (`1.0`).

## Features

- **Syntax Highlighting**
  - `.trn` canonical SSA/ANF S-expression IR (`source.terrane`)
  - `.trn.v.md` VerifiedMark human specifications (`text.md.terrane-spec`) with embedded `.trn` and Mermaid fenced blocks
  - Pave HTML views (`views/*.html` — `{{ ... }}` expressions, `pave-*` attributes, and `<pave-copy>`, `<pave-dialog>`, `<pave-toast>`, `<pave-tabs>`, `<pave-hotkey>` Light-DOM Web Components)
- **Built-in Language Server (`terrane lsp`)**
  - Live diagnostics, hover documentation, go-to-definition, and completions over stdio JSON-RPC 2.0 with zero npm dependencies
- **Built-in MCP Compiler Oracle (`terrane mcp`)**
  - Registers `terrane mcp` via VS Code's `mcpServerDefinitionProviders` API plus a one-click `Terrane: Copy MCP Config` command
- **Verification Commands**
  - `Terrane: Verify Active Spec / Plate`
  - `Terrane: Verify Workspace`
  - `Terrane: Run Plate Tests`
  - `Terrane: Restart Language Server`

## Packaging Locally

```bash
cd editors/terrane-vscode
npx @vscode/vsce package --no-dependencies
```

Install the generated `.vsix` via `code --install-extension terrane-1.0.0.vsix` (or upload to Open VSX via `npx ovsx publish`).
