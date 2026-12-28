// Zero-dependency DEFLATE-raw + base64url URL permalink codec (`#code=...`)
// for sharing reproducible Terrane Playground states (preset, mode, edited
// `.trn.v.md` spec, edited `.trn` source, and runner inputs) with zero backend.

const HASH_PREFIX = "#code=";
const MAX_ENCODED_CHARS = 32768;
const MAX_DECOMPRESSED_BYTES = 65536;
const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder("utf-8", { fatal: true });

/**
 * Encodes raw bytes to unpadded URL-safe base64 (`-` and `_`).
 * @param {Uint8Array} bytes
 */
function toBase64Url(bytes) {
  let bin = "";
  for (let i = 0; i < bytes.length; i += 1) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

/**
 * Decodes unpadded URL-safe base64 into raw bytes.
 * @param {string} b64url
 */
function fromBase64Url(b64url) {
  if (!/^[A-Za-z0-9_-]+$/.test(b64url)) {
    throw new Error("invalid base64url characters");
  }
  const pad = (4 - (b64url.length % 4)) % 4;
  const std = b64url.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat(pad);
  const bin = atob(std);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i += 1) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

/**
 * Reads all chunks from a ReadableStream while enforcing a hard byte ceiling.
 * @param {ReadableStream<Uint8Array>} readable
 * @param {number} maxBytes
 */
async function readBoundedStream(readable, maxBytes) {
  const reader = readable.getReader();
  const chunks = [];
  let total = 0;
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      if (value) {
        total += value.byteLength;
        if (total > maxBytes) {
          throw new Error(`payload exceeds ${maxBytes} bytes`);
        }
        chunks.push(value);
      }
    }
  } finally {
    reader.releaseLock();
  }
  const merged = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) {
    merged.set(c, off);
    off += c.byteLength;
  }
  return merged;
}

/**
 * Compresses bytes with raw DEFLATE using standard Web Streams CompressionStream.
 * @param {Uint8Array} input
 */
async function deflateRaw(input) {
  const cs = new CompressionStream("deflate-raw");
  const writer = cs.writable.getWriter();
  const writeDone = writer.write(input).then(() => writer.close());
  const [compressed] = await Promise.all([
    readBoundedStream(cs.readable, MAX_DECOMPRESSED_BYTES),
    writeDone,
  ]);
  return compressed;
}

/**
 * Decompresses raw DEFLATE bytes with a strict output cap to resist zip bombs.
 * @param {Uint8Array} compressed
 */
async function inflateRaw(compressed) {
  const ds = new DecompressionStream("deflate-raw");
  const writer = ds.writable.getWriter();
  const writeDone = writer.write(compressed).then(() => writer.close());
  const [raw] = await Promise.all([
    readBoundedStream(ds.readable, MAX_DECOMPRESSED_BYTES),
    writeDone,
  ]);
  return raw;
}

/**
 * Encodes a playground state into a compact `#code=<deflate-raw-base64url>` hash.
 * Omits `spec`/`source` when they match the selected preset defaults to keep URLs short.
 *
 * @param {{
 *   preset: string,
 *   mode?: "verified" | "buggy",
 *   split?: boolean,
 *   spec?: string,
 *   source?: string,
 *   args?: string,
 *   text?: string,
 *   fn?: string,
 * }} state
 * @param {{ spec?: string, source?: string, buggySource?: string, defaultArgs?: string, defaultText?: string, defaultFn?: string } | null} [basePreset]
 */
export async function encodePlaygroundHash(state, basePreset = null) {
  const mode = state.mode === "buggy" ? "buggy" : "verified";
  /** @type {Record<string, unknown>} */
  const payload = {
    v: 1,
    p: String(state.preset || ""),
  };
  if (mode !== "verified") payload.m = mode;
  if (state.split) payload.sp = 1;

  const expectedSpec = basePreset?.spec ?? null;
  if (typeof state.spec === "string" && state.spec !== expectedSpec) {
    payload.s = state.spec;
  }
  const expectedSource = mode === "buggy" && basePreset?.buggySource
    ? basePreset.buggySource
    : (basePreset?.source ?? null);
  if (typeof state.source === "string" && state.source !== expectedSource) {
    payload.c = state.source;
  }
  if (
    typeof state.args === "string" &&
    state.args !== (basePreset?.defaultArgs ?? "")
  ) {
    payload.a = state.args;
  }
  if (
    typeof state.text === "string" &&
    state.text !== (basePreset?.defaultText ?? "")
  ) {
    payload.t = state.text;
  }
  if (
    typeof state.fn === "string" &&
    state.fn !== (basePreset?.defaultFn ?? "")
  ) {
    payload.f = state.fn;
  }

  const rawBytes = UTF8_ENC.encode(JSON.stringify(payload));
  if (rawBytes.byteLength > MAX_DECOMPRESSED_BYTES) {
    throw new Error("Playground state too large to encode in URL");
  }
  const compressed = await deflateRaw(rawBytes);
  return `${HASH_PREFIX}${toBase64Url(compressed)}`;
}

/**
 * Decodes a `#code=...` URL hash into a validated playground state object,
 * or returns `null` if the hash is absent or invalid.
 *
 * @param {string} hash
 */
export async function decodePlaygroundHash(hash) {
  if (typeof hash !== "string" || !hash.startsWith(HASH_PREFIX)) return null;
  const encoded = hash.slice(HASH_PREFIX.length).trim();
  if (!encoded || encoded.length > MAX_ENCODED_CHARS) return null;

  try {
    const compressed = fromBase64Url(encoded);
    const rawBytes = await inflateRaw(compressed);
    const obj = JSON.parse(UTF8_DEC.decode(rawBytes));
    if (!obj || typeof obj !== "object" || obj.v !== 1) return null;
    if (typeof obj.p !== "string" || !obj.p) return null;

    return {
      preset: obj.p,
      mode: obj.m === "buggy" ? "buggy" : "verified",
      split: obj.sp === 1,
      spec: typeof obj.s === "string" ? obj.s : null,
      source: typeof obj.c === "string" ? obj.c : null,
      args: typeof obj.a === "string" ? obj.a : null,
      text: typeof obj.t === "string" ? obj.t : null,
      fn: typeof obj.f === "string" ? obj.f : null,
    };
  } catch {
    return null;
  }
}
