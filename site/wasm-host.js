// Terrane Browser / V8 WebAssembly Virtual Host & Self-Hosted Compiler Bridge.
// Bit-for-bit compatible with Terrane's native runtime ABI (xorshift64*, linear-memory
// arena bump allocator, packed `(ptr << 32) | len` handles, and flat AST decoder).

const MASK_64 = 0xFFFF_FFFF_FFFF_FFFFn;
const MASK_32 = 0xFFFF_FFFFn;
const MASK_28 = 0x0FFF_FFFFn;
const DEFAULT_SEED = 0x5EED_CAFE_1234_5678n;
const ZERO_SEED_FALLBACK = 0x9E37_79B9_7F4A_7C15n;
const XORSHIFT_MULT = 0x2545_F491_4F6C_DD1Dn;
const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder("utf-8", { fatal: true });
const UTF8_LOSSY_DEC = new TextDecoder("utf-8");

/**
 * Creates deterministic virtual host capability imports matching Terrane's host ABI.
 * @param {{ seed?: bigint | number, startClock?: bigint | number, clockStep?: bigint | number }} [opts]
 */
export function createVirtualHost(opts = {}) {
  const rawSeed = BigInt.asUintN(64, BigInt(opts.seed ?? DEFAULT_SEED));
  let rngState = rawSeed === 0n ? ZERO_SEED_FALLBACK : rawSeed;
  const mixedSched = (rawSeed ^ 0xA51C_F02C_5EED_0001n) & MASK_64;
  let schedRng = mixedSched === 0n ? 0xD1B5_4A32_D192_ED03n : mixedSched;
  const startClock = BigInt.asIntN(64, BigInt(opts.startClock ?? 1000n));
  let clock = startClock;
  const clockStep = BigInt.asIntN(64, BigInt(opts.clockStep ?? 10n));
  /** @type {bigint[]} */
  const ioLog = [];
  let stdout = "";
  let clockReads = 0;
  let rngDraws = 0;
  let asyncYields = 0;
  let asyncCancellations = 0;
  /** @type {Array<{ baseClock: bigint, baseIoLen: number, baseStdoutLen: number, branch1: { dt: bigint, io: bigint[], stdout: string } | null }>} */
  const forks = [];
  /** @type {WebAssembly.Memory | null} */
  let attachedMemory = null;
  /** @type {WebAssembly.Global | null} */
  let attachedHeap = null;
  /** @type {Map<string, Uint8Array>} */
  const fsFiles = new Map();
  if (opts.fsFiles) {
    for (const [k, v] of Object.entries(opts.fsFiles)) {
      const clean = sanitizeVfsPath(k);
      if (clean) {
        fsFiles.set(
          clean,
          v instanceof Uint8Array ? v.slice() : UTF8_ENC.encode(String(v)),
        );
      }
    }
  }
  const fsReadOnly = Boolean(opts.fsReadOnly);
  const fsMaxFileBytes = opts.fsMaxFileBytes ?? 1_048_576;
  let fsReads = 0;
  let fsWrites = 0;

  /** @type {Map<string, { status: number, body: Uint8Array, latencyMs: bigint }>} */
  const httpRoutes = new Map();
  if (opts.httpRoutes) {
    for (const [k, v] of Object.entries(opts.httpRoutes)) {
      const status = typeof v === "object" && v !== null && "status" in v
        ? Number(v.status)
        : 200;
      const rawBody = typeof v === "object" && v !== null && "body" in v
        ? v.body
        : v;
      const body = rawBody instanceof Uint8Array
        ? rawBody.slice()
        : UTF8_ENC.encode(String(rawBody ?? ""));
      const latencyMs = typeof v === "object" && v !== null && "latencyMs" in v
        ? BigInt.asIntN(64, BigInt(v.latencyMs ?? 0))
        : 0n;
      httpRoutes.set(k, { status, body, latencyMs });
    }
  }
  const httpAllowedHosts = new Set(
    (opts.httpAllowedHosts ?? []).map((h) => String(h).toLowerCase()),
  );
  const httpReadOnly = Boolean(opts.httpReadOnly);
  const httpOffline = Boolean(opts.httpOffline);
  const httpMaxResponseBytes = opts.httpMaxResponseBytes ?? 1_048_576;
  let httpLastStatus = 0n;
  let httpRequests = 0;
  let httpBlocked = 0;

  /** @type {Map<string, Uint8Array>} */
  const dbEntries = new Map();
  if (opts.dbEntries) {
    for (const [k, v] of Object.entries(opts.dbEntries)) {
      const clean = sanitizeDbKey(k);
      if (clean) {
        dbEntries.set(
          clean,
          v instanceof Uint8Array ? v.slice() : UTF8_ENC.encode(String(v)),
        );
      }
    }
  }
  const dbAllowedPrefixes = (opts.dbAllowedPrefixes ?? []).map((p) =>
    String(p)
  );
  const dbReadOnly = Boolean(opts.dbReadOnly);
  const dbOffline = Boolean(opts.dbOffline);
  const dbMaxValueBytes = opts.dbMaxValueBytes ?? 1_048_576;
  let dbReads = 0;
  let dbWrites = 0;
  let dbBlocked = 0;

  /** @type {Array<{ cap: number, closed: boolean, queue: Uint8Array[] }>} */
  const channels = [];
  const chanMaxChunkBytes = opts.chanMaxChunkBytes ?? 1_048_576;
  let chanSends = 0;
  let chanRecvs = 0;
  let chanBackpressure = 0;

  /** @type {Map<string, { replies: Uint8Array[], latencyMs: bigint, echo: boolean, dropEvery: number }>} */
  const netPeers = new Map();
  if (opts.netPeers) {
    for (const [k, v] of Object.entries(opts.netPeers)) {
      const replies = (v.replies ?? []).map((r) =>
        r instanceof Uint8Array ? r.slice() : UTF8_ENC.encode(String(r))
      );
      const latencyMs = BigInt.asIntN(64, BigInt(v.latencyMs ?? 0));
      netPeers.set(k.toLowerCase(), {
        replies,
        latencyMs,
        echo: Boolean(v.echo),
        dropEvery: Number(v.dropEvery ?? 0),
      });
    }
  }
  const netAllowedAddrs = new Set(
    (opts.netAllowedAddrs ?? []).map((a) => String(a).toLowerCase()),
  );
  const netOffline = Boolean(opts.netOffline);
  const netMaxFrameBytes = opts.netMaxFrameBytes ?? 1_048_576;
  /** @type {Array<{ addr: string, closed: boolean, sendAttempts: number, replyCursor: number, inbox: Uint8Array[] }>} */
  const sockets = [];
  let netConnects = 0;
  let netSends = 0;
  let netRecvs = 0;
  let netDrops = 0;
  let netBlocked = 0;

  function decodeStrictUtf8(bytes) {
    try {
      return UTF8_DEC.decode(bytes);
    } catch {
      return null;
    }
  }

  function isDbPrefixAllowed(key) {
    return dbAllowedPrefixes.length === 0 ||
      dbAllowedPrefixes.some((p) => key.startsWith(p));
  }

  function dispatchHttp(method, urlHandle, opName) {
    if (!attachedMemory || !attachedHeap) {
      throw new Error(
        `${opName} requires exported memory and __terrane_heap_ptr`,
      );
    }
    const urlStr = decodeStrictUtf8(
      readPackedBytes(attachedMemory, BigInt(urlHandle)),
    );
    httpRequests += 1;
    const parsed = urlStr === null ? null : sanitizeHttpUrl(urlStr);
    if (!parsed) {
      httpBlocked += 1;
      httpLastStatus = 400n;
      return writeInputBuf(attachedMemory, attachedHeap, new Uint8Array(0), 0);
    }
    const [host, cleanUrl] = parsed;
    if (httpOffline) {
      httpBlocked += 1;
      httpLastStatus = 503n;
      return writeInputBuf(attachedMemory, attachedHeap, new Uint8Array(0), 0);
    }
    if (httpAllowedHosts.size > 0 && !httpAllowedHosts.has(host)) {
      httpBlocked += 1;
      httpLastStatus = 403n;
      return writeInputBuf(attachedMemory, attachedHeap, new Uint8Array(0), 0);
    }
    if (method === "POST" && httpReadOnly) {
      httpBlocked += 1;
      httpLastStatus = 405n;
      return writeInputBuf(attachedMemory, attachedHeap, new Uint8Array(0), 0);
    }
    const resp = httpRoutes.get(`${method} ${cleanUrl}`) ??
      httpRoutes.get(cleanUrl);
    if (!resp) {
      httpLastStatus = 404n;
      return writeInputBuf(attachedMemory, attachedHeap, new Uint8Array(0), 0);
    }
    if (resp.body.length > httpMaxResponseBytes) {
      httpBlocked += 1;
      httpLastStatus = 502n;
      return writeInputBuf(attachedMemory, attachedHeap, new Uint8Array(0), 0);
    }
    httpLastStatus = BigInt(resp.status);
    if (resp.latencyMs > 0n) {
      clock = BigInt.asIntN(64, clock + resp.latencyMs);
    }
    return writeInputBuf(
      attachedMemory,
      attachedHeap,
      resp.body,
      resp.body.length,
    );
  }

  function nextSchedBit() {
    let x = schedRng;
    x = (x ^ (x >> 12n)) & MASK_64;
    x = (x ^ ((x << 25n) & MASK_64)) & MASK_64;
    x = (x ^ (x >> 27n)) & MASK_64;
    schedRng = x;
    const out = (x * XORSHIFT_MULT) & MASK_64;
    return (out >> 63n) !== 0n ? 1 : 0;
  }

  const imports = {
    env: {
      "io.write_i64"(v) {
        ioLog.push(BigInt.asIntN(64, BigInt(v)));
      },
      "io.write_bytes"(handle) {
        if (!attachedMemory) {
          throw new Error(
            "io.write_bytes called on module without exported linear memory",
          );
        }
        const raw = readPackedBytes(attachedMemory, BigInt(handle));
        stdout += UTF8_LOSSY_DEC.decode(raw);
      },
      "clock.now"() {
        const now = clock;
        clock = BigInt.asIntN(64, clock + clockStep);
        clockReads += 1;
        return now;
      },
      "rng.next_i64"() {
        let x = rngState;
        x = (x ^ (x >> 12n)) & MASK_64;
        x = (x ^ ((x << 25n) & MASK_64)) & MASK_64;
        x = (x ^ (x >> 27n)) & MASK_64;
        rngState = x;
        rngDraws += 1;
        return BigInt.asIntN(64, (x * XORSHIFT_MULT) & MASK_64);
      },
      "async.sleep_ms"(ms) {
        const d = BigInt.asIntN(64, BigInt(ms));
        if (d < 0n) {
          throw new Error(`async.sleep_ms duration must be >= 0, got ${d}`);
        }
        clock = BigInt.asIntN(64, clock + d);
      },
      "async.yield"() {
        asyncYields += 1;
      },
      "async.fork_begin"() {
        if (forks.length >= 1024) {
          throw new Error("structured async fork nesting depth exceeded 1024");
        }
        forks.push({
          baseClock: clock,
          baseIoLen: ioLog.length,
          baseStdoutLen: stdout.length,
          baseHttpStatus: httpLastStatus,
          branch1: null,
        });
        return nextSchedBit();
      },
      "async.fork_branch"() {
        const frame = forks[forks.length - 1];
        if (!frame) {
          throw new Error("async.fork_branch called without active fork");
        }
        const dt = clock - frame.baseClock;
        const io = ioLog.splice(frame.baseIoLen);
        const branchStdout = stdout.slice(frame.baseStdoutLen);
        stdout = stdout.slice(0, frame.baseStdoutLen);
        frame.branch1 = {
          dt,
          io,
          stdout: branchStdout,
          httpStatus: httpLastStatus,
        };
        clock = frame.baseClock;
        httpLastStatus = frame.baseHttpStatus;
      },
      "async.join_end"() {
        const frame = forks.pop();
        if (!frame) {
          throw new Error("async.join_end called without active fork");
        }
        const b2 = {
          dt: clock - frame.baseClock,
          io: ioLog.splice(frame.baseIoLen),
          stdout: stdout.slice(frame.baseStdoutLen),
          httpStatus: httpLastStatus,
        };
        stdout = stdout.slice(0, frame.baseStdoutLen);
        const b1 = frame.branch1 ??
          { dt: 0n, io: [], stdout: "", httpStatus: frame.baseHttpStatus };
        clock = frame.baseClock + (b1.dt >= b2.dt ? b1.dt : b2.dt);
        if (b1.dt <= b2.dt) {
          ioLog.push(...b1.io, ...b2.io);
          stdout += b1.stdout + b2.stdout;
          httpLastStatus = b2.httpStatus;
        } else {
          ioLog.push(...b2.io, ...b1.io);
          stdout += b2.stdout + b1.stdout;
          httpLastStatus = b1.httpStatus;
        }
      },
      "async.race_end"(order) {
        const frame = forks.pop();
        if (!frame) {
          throw new Error("async.race_end called without active fork");
        }
        const b2 = {
          dt: clock - frame.baseClock,
          io: ioLog.splice(frame.baseIoLen),
          stdout: stdout.slice(frame.baseStdoutLen),
          httpStatus: httpLastStatus,
        };
        stdout = stdout.slice(0, frame.baseStdoutLen);
        const b1 = frame.branch1 ??
          { dt: 0n, io: [], stdout: "", httpStatus: frame.baseHttpStatus };
        const lhs = order === 0 ? b1 : b2;
        const rhs = order === 0 ? b2 : b1;
        let lhsWins;
        if (lhs.dt < rhs.dt) lhsWins = true;
        else if (lhs.dt > rhs.dt) lhsWins = false;
        else lhsWins = nextSchedBit() === 0;
        const winner = lhsWins ? lhs : rhs;
        clock = frame.baseClock + winner.dt;
        ioLog.push(...winner.io);
        stdout += winner.stdout;
        httpLastStatus = winner.httpStatus;
        asyncCancellations += 1;
        return lhsWins ? 0 : 1;
      },
      "fs.exists"(pathHandle) {
        if (!attachedMemory) return 0;
        const clean = sanitizeVfsPath(
          UTF8_LOSSY_DEC.decode(
            readPackedBytes(attachedMemory, BigInt(pathHandle)),
          ),
        );
        return clean && fsFiles.has(clean) ? 1 : 0;
      },
      "fs.read_bytes"(pathHandle) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "fs.read_bytes requires exported memory and __terrane_heap_ptr",
          );
        }
        const clean = sanitizeVfsPath(
          UTF8_LOSSY_DEC.decode(
            readPackedBytes(attachedMemory, BigInt(pathHandle)),
          ),
        );
        fsReads += 1;
        const data = clean
          ? (fsFiles.get(clean) ?? new Uint8Array(0))
          : new Uint8Array(0);
        return writeInputBuf(attachedMemory, attachedHeap, data, data.length);
      },
      "fs.write_bytes"(pathHandle, dataHandle) {
        if (!attachedMemory || fsReadOnly) return 0;
        const clean = sanitizeVfsPath(
          UTF8_LOSSY_DEC.decode(
            readPackedBytes(attachedMemory, BigInt(pathHandle)),
          ),
        );
        if (!clean) return 0;
        const data = readPackedBytes(attachedMemory, BigInt(dataHandle));
        if (data.length > fsMaxFileBytes) return 0;
        fsWrites += 1;
        fsFiles.set(clean, data);
        return 1;
      },
      "fs.delete"(pathHandle) {
        if (!attachedMemory || fsReadOnly) return 0;
        const clean = sanitizeVfsPath(
          UTF8_LOSSY_DEC.decode(
            readPackedBytes(attachedMemory, BigInt(pathHandle)),
          ),
        );
        if (!clean || !fsFiles.delete(clean)) return 0;
        fsWrites += 1;
        return 1;
      },
      "fs.list"(prefixHandle) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "fs.list requires exported memory and __terrane_heap_ptr",
          );
        }
        const rawPrefix = UTF8_LOSSY_DEC.decode(
          readPackedBytes(attachedMemory, BigInt(prefixHandle)),
        );
        fsReads += 1;
        let cleanPrefix = "";
        if (rawPrefix.length > 0) {
          const clean = sanitizeVfsPath(rawPrefix);
          if (!clean) {
            return writeInputBuf(
              attachedMemory,
              attachedHeap,
              new Uint8Array(0),
              0,
            );
          }
          cleanPrefix = clean;
        }
        const matched = [...fsFiles.keys()]
          .filter((k) =>
            cleanPrefix === "" || k === cleanPrefix ||
            k.startsWith(`${cleanPrefix}/`)
          )
          .sort();
        const out = UTF8_ENC.encode(matched.join("\n"));
        return writeInputBuf(attachedMemory, attachedHeap, out, out.length);
      },
      "http.get"(urlHandle) {
        return dispatchHttp("GET", urlHandle, "http.get");
      },
      "http.post"(urlHandle, bodyHandle) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "http.post requires exported memory and __terrane_heap_ptr",
          );
        }
        readPackedBytes(attachedMemory, BigInt(urlHandle));
        readPackedBytes(attachedMemory, BigInt(bodyHandle));
        return dispatchHttp("POST", urlHandle, "http.post");
      },
      "http.last_status"() {
        return httpLastStatus;
      },
      "db.has"(keyHandle) {
        if (!attachedMemory) return 0;
        const keyStr = decodeStrictUtf8(
          readPackedBytes(attachedMemory, BigInt(keyHandle)),
        );
        const clean = keyStr === null ? null : sanitizeDbKey(keyStr);
        if (!clean || dbOffline || !isDbPrefixAllowed(clean)) {
          dbBlocked += 1;
          return 0;
        }
        return dbEntries.has(clean) ? 1 : 0;
      },
      "db.get"(keyHandle) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "db.get requires exported memory and __terrane_heap_ptr",
          );
        }
        const keyStr = decodeStrictUtf8(
          readPackedBytes(attachedMemory, BigInt(keyHandle)),
        );
        const clean = keyStr === null ? null : sanitizeDbKey(keyStr);
        if (!clean || dbOffline || !isDbPrefixAllowed(clean)) {
          dbBlocked += 1;
          return writeInputBuf(
            attachedMemory,
            attachedHeap,
            new Uint8Array(0),
            0,
          );
        }
        dbReads += 1;
        const val = dbEntries.get(clean) ?? new Uint8Array(0);
        return writeInputBuf(attachedMemory, attachedHeap, val, val.length);
      },
      "db.put"(keyHandle, valHandle) {
        if (!attachedMemory) return 0;
        const keyStr = decodeStrictUtf8(
          readPackedBytes(attachedMemory, BigInt(keyHandle)),
        );
        const val = readPackedBytes(attachedMemory, BigInt(valHandle));
        const clean = keyStr === null ? null : sanitizeDbKey(keyStr);
        if (
          !clean || dbOffline || dbReadOnly || !isDbPrefixAllowed(clean) ||
          val.length > dbMaxValueBytes
        ) {
          dbBlocked += 1;
          return 0;
        }
        dbWrites += 1;
        dbEntries.set(clean, val);
        return 1;
      },
      "db.delete"(keyHandle) {
        if (!attachedMemory) return 0;
        const keyStr = decodeStrictUtf8(
          readPackedBytes(attachedMemory, BigInt(keyHandle)),
        );
        const clean = keyStr === null ? null : sanitizeDbKey(keyStr);
        if (!clean || dbOffline || dbReadOnly || !isDbPrefixAllowed(clean)) {
          dbBlocked += 1;
          return 0;
        }
        if (!dbEntries.delete(clean)) return 0;
        dbWrites += 1;
        return 1;
      },
      "chan.new"(cap) {
        const capNum = Number(BigInt.asIntN(64, BigInt(cap)));
        if (!Number.isInteger(capNum) || capNum < 1 || capNum > 1024) {
          throw new Error(`chan.new capacity must be in 1..=1024, got ${cap}`);
        }
        if (channels.length >= 256) {
          throw new Error("chan.new exceeded maximum channel limit (256)");
        }
        const id = BigInt(channels.length);
        channels.push({ cap: capNum, closed: false, queue: [] });
        return id;
      },
      "chan.send"(ch, dataHandle) {
        if (!attachedMemory) return 0;
        const data = readPackedBytes(attachedMemory, BigInt(dataHandle));
        if (data.length > chanMaxChunkBytes) {
          chanBackpressure += 1;
          return 0;
        }
        const idx = Number(BigInt.asIntN(64, BigInt(ch)));
        const c = idx >= 0 && idx < channels.length ? channels[idx] : null;
        if (!c) return 0;
        if (c.closed || c.queue.length >= c.cap) {
          chanBackpressure += 1;
          return 0;
        }
        c.queue.push(data);
        chanSends += 1;
        return 1;
      },
      "chan.recv"(ch) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "chan.recv requires exported memory and __terrane_heap_ptr",
          );
        }
        const idx = Number(BigInt.asIntN(64, BigInt(ch)));
        const c = idx >= 0 && idx < channels.length ? channels[idx] : null;
        const chunk = c && c.queue.length > 0 ? c.queue.shift() : null;
        if (chunk) {
          chanRecvs += 1;
          return writeInputBuf(
            attachedMemory,
            attachedHeap,
            chunk,
            chunk.length,
          );
        }
        return writeInputBuf(
          attachedMemory,
          attachedHeap,
          new Uint8Array(0),
          0,
        );
      },
      "chan.close"(ch) {
        const idx = Number(BigInt.asIntN(64, BigInt(ch)));
        if (idx >= 0 && idx < channels.length) {
          channels[idx].closed = true;
        }
      },
      "chan.len"(ch) {
        const idx = Number(BigInt.asIntN(64, BigInt(ch)));
        const c = idx >= 0 && idx < channels.length ? channels[idx] : null;
        return BigInt(c ? c.queue.length : 0);
      },
      "chan.is_closed"(ch) {
        const idx = Number(BigInt.asIntN(64, BigInt(ch)));
        const c = idx >= 0 && idx < channels.length ? channels[idx] : null;
        return !c || c.closed ? 1 : 0;
      },
      "net.connect"(addrHandle) {
        if (!attachedMemory) return -1n;
        const addrStr = decodeStrictUtf8(
          readPackedBytes(attachedMemory, BigInt(addrHandle)),
        );
        const parsed = addrStr === null ? null : sanitizeNetAddr(addrStr);
        if (!parsed) {
          netBlocked += 1;
          return -1n;
        }
        const [host, , cleanAddr] = parsed;
        const allowed = netAllowedAddrs.size === 0 ||
          netAllowedAddrs.has(cleanAddr) || netAllowedAddrs.has(host);
        if (netOffline || !allowed || sockets.length >= 256) {
          netBlocked += 1;
          return -1n;
        }
        const peer = netPeers.get(cleanAddr);
        if (peer && peer.latencyMs > 0n) {
          clock = BigInt.asIntN(64, clock + peer.latencyMs);
        }
        const id = BigInt(sockets.length);
        sockets.push({
          addr: cleanAddr,
          closed: false,
          sendAttempts: 0,
          replyCursor: 0,
          inbox: [],
        });
        netConnects += 1;
        return id;
      },
      "net.send"(sock, dataHandle) {
        if (!attachedMemory) return 0;
        const data = readPackedBytes(attachedMemory, BigInt(dataHandle));
        const idx = Number(BigInt.asIntN(64, BigInt(sock)));
        const s = idx >= 0 && idx < sockets.length ? sockets[idx] : null;
        if (
          netOffline || !s || s.closed || data.length > netMaxFrameBytes
        ) {
          netBlocked += 1;
          return 0;
        }
        s.sendAttempts += 1;
        const peer = netPeers.get(s.addr);
        if (
          peer && peer.dropEvery > 0 && s.sendAttempts % peer.dropEvery === 0
        ) {
          netDrops += 1;
          return 0;
        }
        if (peer) {
          if (peer.latencyMs > 0n) {
            clock = BigInt.asIntN(64, clock + peer.latencyMs);
          }
          if (s.replyCursor < peer.replies.length) {
            s.inbox.push(peer.replies[s.replyCursor].slice());
            s.replyCursor += 1;
          } else if (peer.echo) {
            s.inbox.push(data.slice());
          }
        }
        netSends += 1;
        return 1;
      },
      "net.recv"(sock) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "net.recv requires exported memory and __terrane_heap_ptr",
          );
        }
        if (netOffline) {
          netBlocked += 1;
          return writeInputBuf(
            attachedMemory,
            attachedHeap,
            new Uint8Array(0),
            0,
          );
        }
        const idx = Number(BigInt.asIntN(64, BigInt(sock)));
        const s = idx >= 0 && idx < sockets.length ? sockets[idx] : null;
        if (s && !s.closed && s.inbox.length > 0) {
          const frame = s.inbox.shift();
          netRecvs += 1;
          return writeInputBuf(
            attachedMemory,
            attachedHeap,
            frame,
            frame.length,
          );
        }
        return writeInputBuf(
          attachedMemory,
          attachedHeap,
          new Uint8Array(0),
          0,
        );
      },
      "net.close"(sock) {
        const idx = Number(BigInt.asIntN(64, BigInt(sock)));
        if (idx >= 0 && idx < sockets.length) {
          sockets[idx].closed = true;
        }
      },
      "smt.solve"(_reqHandle) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "smt.solve requires exported memory and __terrane_heap_ptr",
          );
        }
        const msg = new TextEncoder().encode(
          "smt.solve is unavailable in the browser sandbox",
        );
        const out = new Uint8Array(5 + msg.length);
        out[0] = 1;
        new DataView(out.buffer).setUint32(1, msg.length, true);
        out.set(msg, 5);
        return writeInputBuf(attachedMemory, attachedHeap, out, out.length);
      },
      "wasm.exec"(_wasmHandle, _reqHandle) {
        if (!attachedMemory || !attachedHeap) {
          throw new Error(
            "wasm.exec requires exported memory and __terrane_heap_ptr",
          );
        }
        const msg = new TextEncoder().encode(
          "wasm.exec is unavailable in the browser sandbox",
        );
        const out = new Uint8Array(5 + msg.length);
        out[0] = 1;
        new DataView(out.buffer).setUint32(1, msg.length, true);
        out.set(msg, 5);
        return writeInputBuf(attachedMemory, attachedHeap, out, out.length);
      },
    },
  };

  return {
    imports,
    /** @param {WebAssembly.Memory} mem */
    attachMemory(mem) {
      attachedMemory = mem;
    },
    /** @param {WebAssembly.Global} heap */
    attachHeap(heap) {
      attachedHeap = heap;
    },
    snapshot() {
      return {
        ioLog: ioLog.slice(),
        stdout,
        clockReads,
        rngDraws,
        asyncYields,
        asyncCancellations,
        virtualElapsedMs: clock - startClock,
        fsReads,
        fsWrites,
        fsFiles: Object.fromEntries(fsFiles.entries()),
        httpRequests,
        httpBlocked,
        httpLastStatus: Number(httpLastStatus),
        dbReads,
        dbWrites,
        dbBlocked,
        dbEntries: Object.fromEntries(dbEntries.entries()),
        chanSends,
        chanRecvs,
        chanBackpressure,
        netConnects,
        netSends,
        netRecvs,
        netDrops,
        netBlocked,
      };
    },
  };
}

function sanitizeVfsPath(raw) {
  if (
    !raw || raw.length > 256 || raw.startsWith("/") || raw.endsWith("/") ||
    raw.includes("\\") || raw.includes("\0")
  ) {
    return null;
  }
  for (const seg of raw.split("/")) {
    if (!seg || seg === "." || seg === "..") return null;
  }
  return raw;
}

function sanitizeHttpUrl(raw) {
  if (!raw || raw.length > 512) return null;
  for (let i = 0; i < raw.length; i += 1) {
    const c = raw.charCodeAt(i);
    if (c <= 0x20 || c === 0x7f) return null;
  }
  let rest = null;
  if (raw.startsWith("https://")) rest = raw.slice(8);
  else if (raw.startsWith("http://")) rest = raw.slice(7);
  else return null;
  const authEnd = rest.search(/[/?#]/);
  const authority = authEnd === -1 ? rest : rest.slice(0, authEnd);
  if (!authority || authority.includes("@") || authority.includes("\\")) {
    return null;
  }
  let hostPart = authority;
  let portPart = null;
  let isIpv6 = false;
  if (authority.startsWith("[")) {
    isIpv6 = true;
    const closeIdx = authority.indexOf("]");
    if (closeIdx === -1) return null;
    hostPart = authority.slice(1, closeIdx);
    const tail = authority.slice(closeIdx + 1);
    if (tail.length > 0) {
      if (!tail.startsWith(":")) return null;
      portPart = tail.slice(1);
    }
  } else {
    const colonIdx = authority.indexOf(":");
    if (colonIdx !== -1) {
      hostPart = authority.slice(0, colonIdx);
      portPart = authority.slice(colonIdx + 1);
    }
  }
  if (portPart !== null) {
    if (!/^[0-9]{1,5}$/.test(portPart)) return null;
    const portNum = Number(portPart);
    if (portNum < 1 || portNum > 65535) return null;
  }
  const hostRe = isIpv6 ? /^[0-9A-Fa-f:.]+$/ : /^[A-Za-z0-9.-]+$/;
  if (!hostPart || !hostRe.test(hostPart)) return null;
  return [hostPart.toLowerCase(), raw];
}

function sanitizeDbKey(raw) {
  if (
    !raw || raw.length > 256 || raw.startsWith(":") || raw.endsWith(":") ||
    raw.startsWith("/") || raw.endsWith("/") || raw.includes("\\") ||
    raw.includes("..")
  ) {
    return null;
  }
  for (let i = 0; i < raw.length; i += 1) {
    const c = raw.charCodeAt(i);
    if (c <= 0x20 || c === 0x7f) return null;
  }
  return raw;
}

function sanitizeNetAddr(raw) {
  if (!raw || raw.length > 256) return null;
  for (let i = 0; i < raw.length; i += 1) {
    const c = raw.charCodeAt(i);
    if (c <= 0x20 || c === 0x7f) return null;
  }
  let hostPart = "";
  let portStr = "";
  let isIpv6 = false;
  if (raw.startsWith("[")) {
    isIpv6 = true;
    const closeIdx = raw.indexOf("]");
    if (closeIdx === -1 || raw[closeIdx + 1] !== ":") return null;
    hostPart = raw.slice(1, closeIdx);
    portStr = raw.slice(closeIdx + 2);
  } else {
    const colonIdx = raw.indexOf(":");
    if (colonIdx === -1 || raw.indexOf(":", colonIdx + 1) !== -1) return null;
    hostPart = raw.slice(0, colonIdx);
    portStr = raw.slice(colonIdx + 1);
  }
  if (!/^[0-9]{1,5}$/.test(portStr)) return null;
  const port = Number(portStr);
  if (port < 1 || port > 65535) return null;
  const hostRe = isIpv6 ? /^[0-9A-Fa-f:.]+$/ : /^[A-Za-z0-9.-]+$/;
  if (!hostPart || !hostRe.test(hostPart)) return null;
  const hostLc = hostPart.toLowerCase();
  const normalized = isIpv6 ? `[${hostLc}]:${port}` : `${hostLc}:${port}`;
  return [hostLc, port, normalized];
}

/**
 * Compiles a `.wasm` byte buffer into a reusable `WebAssembly.Module`.
 * @param {BufferSource} wasmBytes
 */
export async function compileWasm(wasmBytes) {
  return await WebAssembly.compile(wasmBytes);
}

/**
 * Runs a scalar-argument exported function in a fresh deterministic sandbox.
 * @param {WebAssembly.Module} mod
 * @param {string} fnName
 * @param {(bigint | number)[]} args
 * @param {{ seed?: bigint | number, startClock?: bigint | number, clockStep?: bigint | number }} [hostOpts]
 */
export async function runScalarWasm(mod, fnName, args = [], hostOpts = {}) {
  const host = createVirtualHost(hostOpts);
  const instance = await WebAssembly.instantiate(mod, host.imports);
  if (instance.exports.memory instanceof WebAssembly.Memory) {
    host.attachMemory(instance.exports.memory);
  }
  if (instance.exports.__terrane_heap_ptr instanceof WebAssembly.Global) {
    host.attachHeap(instance.exports.__terrane_heap_ptr);
  }
  const fn = instance.exports[fnName];
  if (typeof fn !== "function") {
    throw new Error(`Exported function '${fnName}' not found`);
  }
  const t0 = performance.now();
  const raw = fn(...args.map((a) => BigInt.asIntN(64, BigInt(a))));
  const elapsedMs = performance.now() - t0;
  const returnValue = raw === undefined ? null : BigInt.asIntN(64, BigInt(raw));
  const outputBytes = hostOpts.outputKind === "bytes" &&
      returnValue !== null &&
      instance.exports.memory instanceof WebAssembly.Memory
    ? readPackedBytes(instance.exports.memory, returnValue)
    : null;
  const arenaBytesUsed = readArenaUsed(instance.exports);
  return {
    returnValue,
    outputBytes,
    arenaBytesUsed,
    elapsedMs,
    ...host.snapshot(),
  };
}

/**
 * Copies `inputBytes` into the module's linear memory arena and calls `fnName(handle, ...extraArgs)`.
 * @param {WebAssembly.Module} mod
 * @param {string} fnName
 * @param {Uint8Array} inputBytes
 * @param {{ extraArgs?: (bigint | number)[], outputKind?: "scalar" | "bytes" | "i64buf", hostOpts?: object }} [opts]
 */
export async function runBytesWasm(mod, fnName, inputBytes, opts = {}) {
  return await runRawBufsWasm(
    mod,
    fnName,
    [[inputBytes, inputBytes.length]],
    opts,
  );
}

/**
 * Copies two `bytes` slices into linear memory and calls `fnName(aHandle, bHandle, ...extraArgs)`.
 * @param {WebAssembly.Module} mod
 * @param {string} fnName
 * @param {Uint8Array} aBytes
 * @param {Uint8Array} bBytes
 * @param {{ extraArgs?: (bigint | number)[], outputKind?: "scalar" | "bytes" | "i64buf", hostOpts?: object }} [opts]
 */
export async function runTwoBytesWasm(mod, fnName, aBytes, bBytes, opts = {}) {
  return await runRawBufsWasm(
    mod,
    fnName,
    [
      [aBytes, aBytes.length],
      [bBytes, bBytes.length],
    ],
    opts,
  );
}

/**
 * Copies `inputI64s` into the module's linear memory arena and calls `fnName(handle, ...extraArgs)`.
 * @param {WebAssembly.Module} mod
 * @param {string} fnName
 * @param {BigInt64Array | bigint[]} inputI64s
 * @param {{ extraArgs?: (bigint | number)[], outputKind?: "scalar" | "bytes" | "i64buf", hostOpts?: object }} [opts]
 */
export async function runI64sWasm(mod, fnName, inputI64s, opts = {}) {
  return await runRawBufsWasm(
    mod,
    fnName,
    [[encodeI64Slice(inputI64s), inputI64s.length]],
    opts,
  );
}

/**
 * Copies both `inputBytes` (`bytes`) and `inputI64s` (`buf`) into linear memory and calls
 * `fnName(bytesHandle, bufHandle, ...extraArgs)`.
 */
export async function runBytesAndI64sWasm(
  mod,
  fnName,
  inputBytes,
  inputI64s,
  opts = {},
) {
  return await runRawBufsWasm(
    mod,
    fnName,
    [
      [inputBytes, inputBytes.length],
      [encodeI64Slice(inputI64s), inputI64s.length],
    ],
    opts,
  );
}

export function encodeI64Slice(inputI64s) {
  const buf = new ArrayBuffer(inputI64s.length * 8);
  const view = new DataView(buf);
  for (let i = 0; i < inputI64s.length; i += 1) {
    view.setBigInt64(i * 8, BigInt.asIntN(64, BigInt(inputI64s[i])), true);
  }
  return new Uint8Array(buf);
}

export async function runRawBufsWasm(mod, fnName, bufs, opts = {}) {
  const host = createVirtualHost(opts.hostOpts);
  const instance = await WebAssembly.instantiate(mod, host.imports);
  const memory = instance.exports.memory;
  if (memory instanceof WebAssembly.Memory) {
    host.attachMemory(memory);
  }
  const heapGlobal = instance.exports.__terrane_heap_ptr;
  if (!(memory instanceof WebAssembly.Memory)) {
    throw new Error("Wasm module does not export linear memory");
  }
  if (!(heapGlobal instanceof WebAssembly.Global)) {
    throw new Error("Wasm module does not export '__terrane_heap_ptr'");
  }
  host.attachHeap(heapGlobal);
  const fn = instance.exports[fnName];
  if (typeof fn !== "function") {
    throw new Error(`Exported function '${fnName}' not found`);
  }

  const handles = bufs.map(([rawBytes, handleLen]) =>
    writeInputBuf(memory, heapGlobal, rawBytes, handleLen)
  );
  const extra = (opts.extraArgs ?? []).map((a) => BigInt.asIntN(64, BigInt(a)));

  const t0 = performance.now();
  const returnI64 = BigInt.asIntN(64, BigInt(fn(...handles, ...extra)));
  const elapsedMs = performance.now() - t0;

  const outputKind = opts.outputKind ?? "scalar";
  let outputBytes = null;
  let outputI64s = null;
  if (outputKind === "bytes") {
    outputBytes = readPackedBytes(memory, returnI64);
  } else if (outputKind === "i64buf") {
    outputI64s = readPackedI64s(memory, returnI64);
  }

  return {
    returnI64,
    outputBytes,
    outputI64s,
    arenaBytesUsed: readArenaUsed(instance.exports),
    elapsedMs,
    ...host.snapshot(),
  };
}

function readArenaUsed(exportsObj) {
  const heapGlobal = exportsObj.__terrane_heap_ptr;
  if (!(heapGlobal instanceof WebAssembly.Global)) {
    return 0;
  }
  const ptr = Number(heapGlobal.value);
  return ptr > 16 ? ptr - 16 : 0;
}

function writeInputBuf(memory, heapGlobal, rawBytes, handleLen) {
  const ptr = Number(heapGlobal.value) >>> 0;
  const alignedLen = (rawBytes.length + 7) & ~7;
  const nextPtr = ptr + alignedLen;
  if (nextPtr > memory.buffer.byteLength) {
    const extraBytes = nextPtr - memory.buffer.byteLength;
    const extraPages = Math.ceil(extraBytes / 65536);
    memory.grow(extraPages);
  }
  new Uint8Array(memory.buffer, ptr, rawBytes.length).set(rawBytes);
  heapGlobal.value = nextPtr | 0;
  return BigInt.asIntN(64, (BigInt(ptr) << 32n) | BigInt(handleLen >>> 0));
}

function unpackHandle(handle) {
  const bits = BigInt.asUintN(64, handle);
  const ptr = Number(bits >> 32n);
  const len = Number(bits & MASK_32);
  return [ptr, len];
}

function readPackedBytes(memory, handle) {
  const [ptr, len] = unpackHandle(handle);
  if (ptr + len > memory.buffer.byteLength) {
    throw new Error(
      `Returned bytes handle (${ptr}..${ptr + len}) out of bounds`,
    );
  }
  return new Uint8Array(memory.buffer, ptr, len).slice();
}

function readPackedI64s(memory, handle) {
  const [ptr, len] = unpackHandle(handle);
  const byteLen = len * 8;
  if (ptr + byteLen > memory.buffer.byteLength) {
    throw new Error(
      `Returned i64 buf (${ptr}..${ptr + byteLen}) out of bounds`,
    );
  }
  const view = new DataView(memory.buffer, ptr, byteLen);
  const out = new BigInt64Array(len);
  for (let i = 0; i < len; i += 1) {
    out[i] = view.getBigInt64(i * 8, true);
  }
  return out;
}

export function decodeSpan(metaWord) {
  const bits = BigInt.asUintN(64, metaWord);
  return {
    line: Number((bits >> 28n) & MASK_28),
    col: Number(bits & MASK_28),
  };
}

/**
 * Runs Terrane's self-hosted `sexpr_lexer.wasm` directly in the browser/V8.
 * @param {WebAssembly.Module} lexerMod
 * @param {string} source
 */
export async function lexWithWasm(lexerMod, source) {
  const srcBytes = UTF8_ENC.encode(source);
  const res = await runBytesWasm(lexerMod, "tokenize", srcBytes, {
    outputKind: "i64buf",
  });
  const words = res.outputI64s;
  if (!words || words.length < 1) {
    throw new Error("sexpr_lexer.wasm returned empty token buffer");
  }
  const count = Number(words[0]);
  if (count < 0 || words.length < 1 + count * 2) {
    throw new Error(
      `sexpr_lexer.wasm returned truncated token buffer (count=${count})`,
    );
  }

  const tokens = [];
  for (let k = 0; k < count; k += 1) {
    const meta = BigInt.asUintN(64, words[1 + k * 2]);
    const spanWord = BigInt.asUintN(64, words[2 + k * 2]);
    const kindTag = Number(meta >> 56n);
    const kind = kindTag === 1
      ? "lparen"
      : kindTag === 2
      ? "rparen"
      : kindTag === 3
      ? "atom"
      : `unknown(${kindTag})`;
    const span = decodeSpan(words[1 + k * 2]);
    const start = Number(spanWord >> 32n);
    const len = Number(spanWord & MASK_32);
    const text = UTF8_DEC.decode(srcBytes.subarray(start, start + len));
    tokens.push({ kind, text, start, len, line: span.line, col: span.col });
  }

  return {
    tokens,
    rawWords: words,
    arenaBytesUsed: res.arenaBytesUsed,
    elapsedMs: res.elapsedMs,
  };
}

/**
 * Chains `sexpr_lexer.wasm` -> `sexpr_parser.wasm` directly in the browser/V8.
 * @param {WebAssembly.Module} lexerMod
 * @param {WebAssembly.Module} parserMod
 * @param {string} source
 */
export async function parseSexprsWithWasm(lexerMod, parserMod, source) {
  const srcBytes = UTF8_ENC.encode(source);
  const lex = await lexWithWasm(lexerMod, source);
  const parse = await runI64sWasm(parserMod, "parse_tokens", lex.rawWords, {
    outputKind: "i64buf",
  });
  const words = parse.outputI64s;
  if (!words || words.length < 4) {
    throw new Error("sexpr_parser.wasm returned truncated AST header");
  }

  const status = Number(words[0]);
  if (status === 1) {
    const span = decodeSpan(words[1]);
    return {
      ok: false,
      error: `unexpected ')' at ${span.line}:${span.col}`,
      line: span.line,
      col: span.col,
      lex,
      parseArenaBytes: parse.arenaBytesUsed,
      parseElapsedMs: parse.elapsedMs,
    };
  }
  if (status === 2) {
    const span = decodeSpan(words[1]);
    return {
      ok: false,
      error: `unclosed '(' starting at ${span.line}:${span.col}`,
      line: span.line,
      col: span.col,
      lex,
      parseArenaBytes: parse.arenaBytesUsed,
      parseElapsedMs: parse.elapsedMs,
    };
  }
  if (status !== 0) {
    throw new Error(`sexpr_parser.wasm returned error status ${status}`);
  }

  const nodeCount = Number(words[1]);
  if (nodeCount < 0 || words.length < 4 + nodeCount * 4) {
    throw new Error(`AST buffer truncated (nodeCount=${nodeCount})`);
  }

  const visited = new Uint8Array(nodeCount);
  const exprs = decodeSiblingChain(
    Number(words[2]),
    words,
    nodeCount,
    srcBytes,
    visited,
  );

  return {
    ok: true,
    exprs,
    nodeCount,
    rawAstWords: words,
    lex,
    parseArenaBytes: parse.arenaBytesUsed,
    parseElapsedMs: parse.elapsedMs,
    totalArenaBytes: lex.arenaBytesUsed + parse.arenaBytesUsed,
    totalElapsedMs: lex.elapsedMs + parse.elapsedMs,
  };
}

function decodeSiblingChain(
  head,
  words,
  nodeCount,
  srcBytes,
  visited,
  depth = 0,
) {
  if (depth > 256) {
    throw new Error("AST nesting depth exceeded browser display limit (256)");
  }
  const out = [];
  let cur = head;
  while (cur >= 0) {
    if (cur >= nodeCount) {
      throw new Error(`AST node id ${cur} out of bounds (${nodeCount})`);
    }
    if (visited[cur]) {
      throw new Error(`cycle detected in flat AST at node ${cur}`);
    }
    visited[cur] = 1;

    const base = 4 + cur * 4;
    const meta = BigInt.asUintN(64, words[base]);
    const spanWord = BigInt.asUintN(64, words[base + 1]);
    const firstChild = Number(words[base + 2]);
    const nextSibling = Number(words[base + 3]);
    const span = decodeSpan(words[base]);
    const kindTag = Number(meta >> 56n);

    if (kindTag === 1) {
      const items = decodeSiblingChain(
        firstChild,
        words,
        nodeCount,
        srcBytes,
        visited,
        depth + 1,
      );
      out.push({ kind: "list", items, line: span.line, col: span.col });
    } else if (kindTag === 3) {
      const start = Number(spanWord >> 32n);
      const len = Number(spanWord & MASK_32);
      const text = UTF8_DEC.decode(srcBytes.subarray(start, start + len));
      out.push({ kind: "atom", text, line: span.line, col: span.col });
    } else {
      throw new Error(`unknown AST node kind ${kindTag} at node ${cur}`);
    }
    cur = nextSibling;
  }
  return out;
}

/**
 * Formats decoded S-expression AST nodes into a readable indented outline.
 * @param {Array<{ kind: string, text?: string, items?: any[], line: number, col: number }>} exprs
 */
export function formatAstTree(exprs, indent = 0) {
  const pad = "  ".repeat(indent);
  const lines = [];
  for (const node of exprs) {
    if (node.kind === "atom") {
      lines.push(`${pad}Atom("${node.text}") @ ${node.line}:${node.col}`);
    } else if (node.items.length === 0) {
      lines.push(`${pad}List() @ ${node.line}:${node.col}`);
    } else if (
      node.items.every((c) => c.kind === "atom") &&
      node.items.length <= 5
    ) {
      const inline = node.items.map((c) => c.text).join(" ");
      lines.push(`${pad}(${inline}) @ ${node.line}:${node.col}`);
    } else {
      const head = node.items[0].kind === "atom"
        ? ` ${node.items[0].text}`
        : "";
      lines.push(
        `${pad}List(${node.items.length})${head} @ ${node.line}:${node.col}`,
      );
      const rest = node.items[0].kind === "atom"
        ? node.items.slice(1)
        : node.items;
      lines.push(formatAstTree(rest, indent + 1));
    }
  }
  return lines.join("\n");
}
