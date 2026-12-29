"use strict";
// Thin zero-dependency VS Code / Open VSX extension for Terrane (.trn, .trn.v.md, and Tarmac .trn.*).
// Connects directly to `terrane lsp` over stdio JSON-RPC 2.0 and exposes `terrane mcp`.

const vscode = require("vscode");
const { TerraneLspClient } = require("./lsp-client");

const SUPPORTED_LANGS = new Set(["terrane", "terrane-spec", "tarmac"]);

const SELECTOR = [
  { language: "terrane", scheme: "file" },
  { language: "terrane-spec", scheme: "file" },
  { language: "tarmac", scheme: "file" },
];

function isSupportedDoc(doc) {
  return Boolean(doc && SUPPORTED_LANGS.has(doc.languageId));
}

function getConfig() {
  const cfg = vscode.workspace.getConfiguration("terrane");
  return {
    binaryPath: cfg.get("binaryPath", "terrane") || "terrane",
    platesDir: (cfg.get("platesDir", "") || "").trim(),
    lspEnable: cfg.get("lsp.enable", true),
    mcpEnable: cfg.get("mcp.enable", true),
  };
}

function buildToolArgs(subcommand, extra = []) {
  const { platesDir } = getConfig();
  const args = [subcommand, ...extra];
  if (platesDir) args.push("--plates-dir", platesDir);
  return args;
}

function toVscodeRange(r) {
  return new vscode.Range(
    new vscode.Position(r.start.line, r.start.character),
    new vscode.Position(r.end.line, r.end.character),
  );
}

function toVscodeSeverity(sev) {
  if (sev === 2) return vscode.DiagnosticSeverity.Warning;
  if (sev === 3) return vscode.DiagnosticSeverity.Information;
  if (sev === 4) return vscode.DiagnosticSeverity.Hint;
  return vscode.DiagnosticSeverity.Error;
}

/** @type {TerraneLspClient | null} */
let activeClient = null;
/** @type {vscode.DiagnosticCollection | null} */
let diagCollection = null;
/** @type {vscode.OutputChannel | null} */
let outputChannel = null;

async function startLsp() {
  const cfg = getConfig();
  if (!cfg.lspEnable) return;
  if (activeClient) {
    await activeClient.stop();
    activeClient = null;
  }
  const folder = vscode.workspace.workspaceFolders?.[0];
  const cwd = folder ? folder.uri.fsPath : process.cwd();
  const rootUri = folder ? folder.uri.toString() : null;

  const client = new TerraneLspClient({
    command: cfg.binaryPath,
    args: buildToolArgs("lsp"),
    cwd,
    onError: (msg) => outputChannel?.appendLine(`[terrane-lsp] ${msg}`),
    onNotification: (method, params) => {
      if (method === "textDocument/publishDiagnostics" && params?.uri && diagCollection) {
        const uri = vscode.Uri.parse(params.uri);
        const list = (params.diagnostics || []).map((d) => {
          const diag = new vscode.Diagnostic(
            toVscodeRange(d.range),
            d.message || "Terrane diagnostic",
            toVscodeSeverity(d.severity),
          );
          if (d.code !== undefined) diag.code = String(d.code);
          diag.source = d.source || "terrane";
          return diag;
        });
        diagCollection.set(uri, list);
      }
    },
  });

  try {
    await client.start(rootUri);
    activeClient = client;
    for (const doc of vscode.workspace.textDocuments) {
      if (isSupportedDoc(doc)) {
        client.notify("textDocument/didOpen", {
          textDocument: {
            uri: doc.uri.toString(),
            languageId: doc.languageId,
            version: doc.version,
            text: doc.getText(),
          },
        });
      }
    }
  } catch (err) {
    outputChannel?.appendLine(
      `[terrane-lsp] failed to start: ${err instanceof Error ? err.message : String(err)}`,
    );
  }
}

function runInTerminal(name, args) {
  const { binaryPath } = getConfig();
  const term = vscode.window.createTerminal({ name });
  term.show(true);
  const quoted = [binaryPath, ...args].map((a) =>
    /\s/.test(a) ? `"${a.replace(/"/g, '\\"')}"` : a
  );
  term.sendText(quoted.join(" "));
}

function activate(context) {
  outputChannel = vscode.window.createOutputChannel("Terrane");
  diagCollection = vscode.languages.createDiagnosticCollection("terrane");
  context.subscriptions.push(outputChannel, diagCollection);

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((doc) => {
      if (!activeClient) return;
      if (!isSupportedDoc(doc)) return;
      activeClient.notify("textDocument/didOpen", {
        textDocument: {
          uri: doc.uri.toString(),
          languageId: doc.languageId,
          version: doc.version,
          text: doc.getText(),
        },
      });
    }),
    vscode.workspace.onDidChangeTextDocument((ev) => {
      if (!activeClient) return;
      const doc = ev.document;
      if (!isSupportedDoc(doc)) return;
      activeClient.notify("textDocument/didChange", {
        textDocument: { uri: doc.uri.toString(), version: doc.version },
        contentChanges: [{ text: doc.getText() }],
      });
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      if (activeClient) {
        activeClient.notify("textDocument/didClose", {
          textDocument: { uri: doc.uri.toString() },
        });
      }
      diagCollection?.delete(doc.uri);
    }),
  );

  context.subscriptions.push(
    vscode.languages.registerHoverProvider(SELECTOR, {
      async provideHover(doc, pos) {
        if (!activeClient) return null;
        try {
          const res = await activeClient.request("textDocument/hover", {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res?.contents) return null;
          const val = typeof res.contents === "string"
            ? res.contents
            : res.contents.value || "";
          return val ? new vscode.Hover(new vscode.MarkdownString(val)) : null;
        } catch {
          return null;
        }
      },
    }),
    vscode.languages.registerDefinitionProvider(SELECTOR, {
      async provideDefinition(doc, pos) {
        if (!activeClient) return null;
        try {
          const res = await activeClient.request("textDocument/definition", {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          const locs = Array.isArray(res) ? res : (res ? [res] : []);
          return locs
            .filter((l) => l?.uri && l?.range)
            .map((l) => new vscode.Location(vscode.Uri.parse(l.uri), toVscodeRange(l.range)));
        } catch {
          return null;
        }
      },
    }),
    vscode.languages.registerDocumentSymbolProvider(SELECTOR, {
      async provideDocumentSymbols(doc) {
        if (!activeClient) return [];
        try {
          const res = await activeClient.request("textDocument/documentSymbol", {
            textDocument: { uri: doc.uri.toString() },
          });
          if (!Array.isArray(res)) return [];
          return res
            .filter((s) => s?.name && (s.range || s.location?.range))
            .map((s) => {
              const range = toVscodeRange(s.range || s.location.range);
              const selRange = s.selectionRange ? toVscodeRange(s.selectionRange) : range;
              return new vscode.DocumentSymbol(
                s.name,
                s.detail || "",
                vscode.SymbolKind.Function,
                range,
                selRange,
              );
            });
        } catch {
          return [];
        }
      },
    }),
    vscode.languages.registerCompletionItemProvider(
      SELECTOR,
      {
        async provideCompletionItems(doc, pos) {
          if (!activeClient || !activeClient.capabilities?.completionProvider) return [];
          try {
            const res = await activeClient.request("textDocument/completion", {
              textDocument: { uri: doc.uri.toString() },
              position: { line: pos.line, character: pos.character },
            });
            const items = Array.isArray(res) ? res : (res?.items || []);
            return items.map((it) => {
              const ci = new vscode.CompletionItem(it.label || "");
              if (it.detail) ci.detail = it.detail;
              return ci;
            });
          } catch {
            return [];
          }
        },
      },
      "(",
      ":",
      ".",
      "@",
      "{",
    ),
  );

  // Register Terrane's built-in `terrane mcp` server when VS Code exposes the MCP API.
  if (
    getConfig().mcpEnable &&
    vscode.lm &&
    typeof vscode.lm.registerMcpServerDefinitionProvider === "function" &&
    typeof vscode.McpStdioServerDefinition === "function"
  ) {
    context.subscriptions.push(
      vscode.lm.registerMcpServerDefinitionProvider("terrane.mcpProvider", {
        provideMcpServerDefinitions() {
          const cfg = getConfig();
          return [
            new vscode.McpStdioServerDefinition(
              "Terrane Compiler Oracle",
              cfg.binaryPath,
              buildToolArgs("mcp"),
            ),
          ];
        },
      }),
    );
  }

  context.subscriptions.push(
    vscode.commands.registerCommand("terrane.verifyFile", () => {
      const target = vscode.window.activeTextEditor?.document.uri.fsPath || ".";
      runInTerminal("Terrane Verify", buildToolArgs("verify", [target]));
    }),
    vscode.commands.registerCommand("terrane.verifyWorkspace", () => {
      runInTerminal("Terrane Verify", buildToolArgs("verify", ["."]));
    }),
    vscode.commands.registerCommand("terrane.testWorkspace", () => {
      runInTerminal("Terrane Test", buildToolArgs("test", ["."]));
    }),
    vscode.commands.registerCommand("terrane.restartLsp", async () => {
      await startLsp();
      vscode.window.showInformationMessage("Terrane LSP restarted.");
    }),
    vscode.commands.registerCommand("terrane.copyMcpConfig", async () => {
      const cfg = getConfig();
      const snippet = JSON.stringify(
        {
          servers: {
            terrane: {
              type: "stdio",
              command: cfg.binaryPath,
              args: buildToolArgs("mcp"),
            },
          },
        },
        null,
        2,
      );
      await vscode.env.clipboard.writeText(snippet);
      vscode.window.showInformationMessage(
        "Copied .vscode/mcp.json config for `terrane mcp` to clipboard.",
      );
    }),
  );

  startLsp();
}

async function deactivate() {
  if (activeClient) {
    await activeClient.stop();
    activeClient = null;
  }
}

module.exports = { activate, deactivate };
