"use strict";
// Zero-dependency Content-Length JSON-RPC 2.0 stdio client for `terrane lsp`.

const { spawn } = require("node:child_process");

/**
 * Frames a JSON-RPC 2.0 object with an LSP `Content-Length` header.
 * @param {object} msg
 * @returns {Buffer}
 */
function encodeLspMessage(msg) {
  const body = Buffer.from(JSON.stringify(msg), "utf8");
  const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, "ascii");
  return Buffer.concat([header, body]);
}

/**
 * Stateful incremental `Content-Length` parser for LSP stdout streams.
 */
class LspFrameParser {
  constructor(onMessage) {
    this._onMessage = onMessage;
    this._buf = Buffer.alloc(0);
  }

  push(chunk) {
    this._buf = Buffer.concat([this._buf, chunk]);
    while (true) {
      const sep = this._buf.indexOf("\r\n\r\n");
      if (sep < 0) return;
      const head = this._buf.subarray(0, sep).toString("ascii");
      const m = /Content-Length:\s*(\d+)/i.exec(head);
      if (!m) {
        this._buf = this._buf.subarray(sep + 4);
        continue;
      }
      const contentLen = Number.parseInt(m[1], 10);
      const frameEnd = sep + 4 + contentLen;
      if (this._buf.length < frameEnd) return;
      const bodyStr = this._buf.subarray(sep + 4, frameEnd).toString("utf8");
      this._buf = this._buf.subarray(frameEnd);
      try {
        this._onMessage(JSON.parse(bodyStr));
      } catch {
        // Ignore malformed JSON frames cleanly.
      }
    }
  }
}

class TerraneLspClient {
  /**
   * @param {{
   *   command?: string,
   *   args?: string[],
   *   cwd?: string,
   *   env?: NodeJS.ProcessEnv,
   *   onNotification?: (method: string, params: any) => void,
   *   onError?: (msg: string) => void,
   * }} [opts]
   */
  constructor(opts = {}) {
    this._command = opts.command || "terrane";
    this._args = opts.args || ["lsp"];
    this._cwd = opts.cwd || process.cwd();
    this._env = opts.env || process.env;
    this._onNotification = opts.onNotification || (() => {});
    this._onError = opts.onError || (() => {});
    this._proc = null;
    this._nextId = 1;
    this._pending = new Map();
    this._parser = new LspFrameParser((msg) => this._handleMessage(msg));
    this.capabilities = null;
  }

  async start(rootUri) {
    if (this._proc) return;
    this._proc = spawn(this._command, this._args, {
      cwd: this._cwd,
      env: this._env,
      stdio: ["pipe", "pipe", "pipe"],
    });
    this._proc.stdout.on("data", (chunk) => this._parser.push(chunk));
    this._proc.stderr.on("data", (chunk) => {
      const text = chunk.toString("utf8").trim();
      if (text) this._onError(text);
    });
    this._proc.on("error", (err) => {
      this._onError(`Failed to launch ${this._command}: ${err.message}`);
      this._rejectAll(err);
    });
    this._proc.on("exit", (code) => {
      this._proc = null;
      this._rejectAll(new Error(`terrane lsp exited (${code})`));
    });

    const initResult = await this.request("initialize", {
      processId: process.pid,
      rootUri: rootUri || null,
      capabilities: {
        textDocument: {
          publishDiagnostics: {},
          hover: { contentFormat: ["markdown", "plaintext"] },
          definition: {},
          documentSymbol: {},
          completion: { completionItem: { snippetSupport: false } },
        },
      },
    });
    this.capabilities = initResult?.capabilities || {};
    this.notify("initialized", {});
    return initResult;
  }

  request(method, params, timeoutMs = 15000) {
    if (!this._proc || !this._proc.stdin.writable) {
      return Promise.reject(new Error("terrane lsp is not running"));
    }
    const id = this._nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this._pending.delete(id);
        reject(new Error(`LSP request '${method}' timed out`));
      }, timeoutMs);
      this._pending.set(id, { resolve, reject, timer });
      this._proc.stdin.write(
        encodeLspMessage({ jsonrpc: "2.0", id, method, params }),
      );
    });
  }

  notify(method, params) {
    if (!this._proc || !this._proc.stdin.writable) return;
    this._proc.stdin.write(encodeLspMessage({ jsonrpc: "2.0", method, params }));
  }

  async stop() {
    if (!this._proc) return;
    const proc = this._proc;
    try {
      await this.request("shutdown", null, 3000);
      this.notify("exit", null);
    } catch {
      // Fall through to process termination.
    }
    try {
      proc.kill();
    } catch {
      // Already exited.
    }
    this._proc = null;
  }

  _handleMessage(msg) {
    if (Object.prototype.hasOwnProperty.call(msg, "id") && this._pending.has(msg.id)) {
      const entry = this._pending.get(msg.id);
      this._pending.delete(msg.id);
      clearTimeout(entry.timer);
      if (msg.error) {
        entry.reject(new Error(msg.error.message || JSON.stringify(msg.error)));
      } else {
        entry.resolve(msg.result);
      }
      return;
    }
    if (msg.method) {
      this._onNotification(msg.method, msg.params);
    }
  }

  _rejectAll(err) {
    for (const [id, entry] of this._pending.entries()) {
      clearTimeout(entry.timer);
      entry.reject(err);
      this._pending.delete(id);
    }
  }
}

module.exports = {
  LspFrameParser,
  TerraneLspClient,
  encodeLspMessage,
};
