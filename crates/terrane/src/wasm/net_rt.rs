//! Deterministic virtualized TCP/UDP socket networking (`SimNet`) for `Effect::Net`.
//!
//! Provides zero-ambient-network mock socket endpoints with strict `host:port` sanitization,
//! address allowlist confinement (`net_allowed_addrs`), virtual latency injection, deterministic
//! packet-drop fault injection, echo/scripted peer replies, and DST offline mode.

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError, SimNetPeer};
use crate::wasm::runtime::{VirtualHost, wrap_env};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use wasmtime::{Caller, Linker};

/// Maximum allowed virtual network address length (`host:port`) in bytes.
const MAX_ADDR_BYTES: usize = 256;
/// Maximum number of virtual sockets openable per sandbox execution.
const MAX_SOCKETS: usize = 256;

#[derive(Debug, Clone)]
struct VirtualSocket {
    addr: String,
    closed: bool,
    send_attempts: u64,
    reply_cursor: usize,
    inbox: VecDeque<Vec<u8>>,
}

/// Deterministic in-memory virtual network socket state attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct NetHostState {
    peers: BTreeMap<String, SimNetPeer>,
    allowed_addrs: BTreeSet<String>,
    pub(crate) offline: bool,
    max_frame_bytes: usize,
    sockets: Vec<VirtualSocket>,
    pub(crate) connects: u64,
    pub(crate) sends: u64,
    pub(crate) recvs: u64,
    pub(crate) drops: u64,
    pub(crate) blocked: u64,
}

impl NetHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        let peers = cfg
            .net_peers
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
            .collect();
        let allowed_addrs = cfg
            .net_allowed_addrs
            .iter()
            .map(|a| a.to_ascii_lowercase())
            .collect();
        Self {
            peers,
            allowed_addrs,
            offline: cfg.net_offline,
            max_frame_bytes: cfg.net_max_frame_bytes,
            sockets: Vec::new(),
            connects: 0,
            sends: 0,
            recvs: 0,
            drops: 0,
            blocked: 0,
        }
    }

    fn is_addr_allowed(&self, host: &str, normalized_addr: &str) -> bool {
        self.allowed_addrs.is_empty()
            || self.allowed_addrs.contains(normalized_addr)
            || self.allowed_addrs.contains(host)
    }

    fn get_sock_mut(&mut self, handle: i64) -> Option<&mut VirtualSocket> {
        let idx = usize::try_from(handle).ok()?;
        self.sockets.get_mut(idx)
    }
}

/// Validates a `host:port` or `[ipv6]:port` socket address.
///
/// Rejects empty or oversized (`> 256` bytes) addresses, control/whitespace bytes, invalid hosts,
/// missing/zero/out-of-range ports (`1..=65535`), and path/scheme characters.
#[must_use]
pub fn sanitize_net_addr(raw: &str) -> Option<(String, u16, String)> {
    if raw.is_empty() || raw.len() > MAX_ADDR_BYTES || raw.bytes().any(|b| b <= 0x20 || b == 0x7F) {
        return None;
    }
    let (host_lc, Some(port), is_ipv6) = crate::wasm::http_rt::parse_host_port(raw, true)? else {
        return None;
    };
    let normalized = if is_ipv6 {
        format!("[{host_lc}]:{port}")
    } else {
        format!("{host_lc}:{port}")
    };
    Some((host_lc, port, normalized))
}

fn handle_net_connect(
    caller: &mut Caller<'_, VirtualHost>,
    addr_handle: i64,
) -> wasmtime::Result<i64> {
    let raw = read_guest_bytes(caller, addr_handle, "net.connect")?;
    let Ok(addr_str) = std::str::from_utf8(&raw) else {
        caller.data_mut().net_state.blocked += 1;
        return Ok(-1);
    };
    let Some((host, _port, clean_addr)) = sanitize_net_addr(addr_str) else {
        caller.data_mut().net_state.blocked += 1;
        return Ok(-1);
    };
    let (handle, latency_ms) = {
        let net = &mut caller.data_mut().net_state;
        if net.offline
            || !net.is_addr_allowed(&host, &clean_addr)
            || net.sockets.len() >= MAX_SOCKETS
        {
            net.blocked += 1;
            return Ok(-1);
        }
        let latency = net
            .peers
            .get(&clean_addr)
            .map_or(0, |p| p.latency_ms.max(0));
        let id = i64::try_from(net.sockets.len()).unwrap_or(-1);
        net.sockets.push(VirtualSocket {
            addr: clean_addr,
            closed: false,
            send_attempts: 0,
            reply_cursor: 0,
            inbox: VecDeque::new(),
        });
        net.connects += 1;
        (id, latency)
    };
    if latency_ms > 0 {
        let host_data = caller.data_mut();
        host_data.clock = host_data.clock.saturating_add(latency_ms);
    }
    Ok(handle)
}

fn handle_net_send(
    caller: &mut Caller<'_, VirtualHost>,
    sock: i64,
    data_handle: i64,
) -> wasmtime::Result<i32> {
    let data = read_guest_bytes(caller, data_handle, "net.send")?;
    let (ok, latency_ms) = {
        let net = &mut caller.data_mut().net_state;
        if net.offline || data.len() > net.max_frame_bytes {
            net.blocked += 1;
            return Ok(0);
        }
        let Some(s) = net.get_sock_mut(sock) else {
            net.blocked += 1;
            return Ok(0);
        };
        if s.closed {
            net.blocked += 1;
            return Ok(0);
        }
        s.send_attempts += 1;
        let attempt = s.send_attempts;
        let addr = s.addr.clone();
        let peer = net.peers.get(&addr).cloned();
        if let Some(ref p) = peer
            && p.drop_every > 0
            && attempt.is_multiple_of(p.drop_every)
        {
            net.drops += 1;
            return Ok(0);
        }
        let latency = peer.as_ref().map_or(0, |p| p.latency_ms.max(0));
        if let Some(s_mut) = net.get_sock_mut(sock)
            && let Some(ref p) = peer
        {
            if s_mut.reply_cursor < p.replies.len() {
                s_mut.inbox.push_back(p.replies[s_mut.reply_cursor].clone());
                s_mut.reply_cursor += 1;
            } else if p.echo {
                s_mut.inbox.push_back(data);
            }
        }
        net.sends += 1;
        (1, latency)
    };
    if latency_ms > 0 {
        let host_data = caller.data_mut();
        host_data.clock = host_data.clock.saturating_add(latency_ms);
    }
    Ok(ok)
}

/// Registers `env.net.{connect, send, recv, close}` on the Wasmtime linker.
pub(crate) fn register_net_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "net.connect",
        |mut c: Caller<'_, VirtualHost>, a: i64| handle_net_connect(&mut c, a),
    )?;
    wrap_env(
        linker,
        "net.send",
        |mut c: Caller<'_, VirtualHost>, s: i64, d: i64| handle_net_send(&mut c, s, d),
    )?;
    wrap_env(
        linker,
        "net.recv",
        |mut c: Caller<'_, VirtualHost>, s: i64| -> wasmtime::Result<i64> {
            let data = {
                let net = &mut c.data_mut().net_state;
                if net.offline {
                    net.blocked += 1;
                    Vec::new()
                } else if let Some(frame) = net
                    .get_sock_mut(s)
                    .filter(|sk| !sk.closed)
                    .and_then(|sk| sk.inbox.pop_front())
                {
                    net.recvs += 1;
                    frame
                } else {
                    Vec::new()
                }
            };
            alloc_guest_bytes(&mut c, &data, "net.recv")
        },
    )?;
    wrap_env(
        linker,
        "net.close",
        |mut c: Caller<'_, VirtualHost>, s: i64| {
            if let Some(sk) = c.data_mut().net_state.get_sock_mut(s) {
                sk.closed = true;
            }
        },
    )
}

const MAX_KEY_BYTES: usize = 256;

#[derive(Debug, Clone)]
pub(crate) struct DbHostState {
    pub(crate) entries: BTreeMap<String, Vec<u8>>,
    pub(crate) allowed_prefixes: BTreeSet<String>,
    pub(crate) read_only: bool,
    pub(crate) offline: bool,
    pub(crate) max_value_bytes: usize,
    pub(crate) reads: u64,
    pub(crate) writes: u64,
    pub(crate) blocked: u64,
}

impl DbHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        let entries = cfg
            .db_entries
            .iter()
            .filter_map(|(k, v)| sanitize_db_key(k).map(|c| (c, v.clone())))
            .collect();
        Self {
            entries,
            allowed_prefixes: cfg.db_allowed_prefixes.clone(),
            read_only: cfg.db_read_only,
            offline: cfg.db_offline,
            max_value_bytes: cfg.db_max_value_bytes,
            reads: 0,
            writes: 0,
            blocked: 0,
        }
    }
    fn clean_allowed(&mut self, raw: &[u8]) -> Option<String> {
        let clean = std::str::from_utf8(raw).ok().and_then(sanitize_db_key);
        let ok = clean.as_deref().is_some_and(|k| {
            !self.offline
                && (self.allowed_prefixes.is_empty()
                    || self.allowed_prefixes.iter().any(|p| k.starts_with(p)))
        });
        if ok {
            clean
        } else {
            self.blocked += 1;
            None
        }
    }
    pub(crate) fn has(&mut self, raw: &[u8]) -> bool {
        self.clean_allowed(raw)
            .is_some_and(|k| self.entries.contains_key(&k))
    }
    pub(crate) fn get(&mut self, raw: &[u8]) -> Vec<u8> {
        let Some(k) = self.clean_allowed(raw) else {
            return Vec::new();
        };
        self.reads += 1;
        self.entries.get(&k).cloned().unwrap_or_default()
    }
    pub(crate) fn put(&mut self, raw: &[u8], val: Vec<u8>) -> bool {
        let Some(k) = self.clean_allowed(raw) else {
            return false;
        };
        if self.read_only || val.len() > self.max_value_bytes {
            self.blocked += 1;
            return false;
        }
        self.writes += 1;
        self.entries.insert(k, val);
        true
    }
    pub(crate) fn delete(&mut self, raw: &[u8]) -> bool {
        let Some(k) = self.clean_allowed(raw) else {
            return false;
        };
        if self.read_only {
            self.blocked += 1;
            return false;
        }
        let ok = self.entries.remove(&k).is_some();
        if ok {
            self.writes += 1;
        }
        ok
    }
}

/// Validates a namespaced virtual database key (e.g. `"users:42"`, `"orders/2026/inv-1"`).
#[must_use]
pub fn sanitize_db_key(raw: &str) -> Option<String> {
    if raw.is_empty()
        || raw.len() > MAX_KEY_BYTES
        || raw.starts_with(':')
        || raw.ends_with(':')
        || raw.starts_with('/')
        || raw.ends_with('/')
        || raw.contains('\\')
        || raw.contains("..")
        || raw.bytes().any(|b| b <= 0x20 || b == 0x7F)
    {
        return None;
    }
    Some(raw.to_owned())
}

pub(crate) fn register_db_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "db.has",
        |mut c: Caller<'_, VirtualHost>, kh: i64| -> wasmtime::Result<i32> {
            let raw = read_guest_bytes(&mut c, kh, "db.has")?;
            Ok(i32::from(c.data_mut().db_state.has(&raw)))
        },
    )?;
    wrap_env(
        linker,
        "db.get",
        |mut c: Caller<'_, VirtualHost>, kh: i64| -> wasmtime::Result<i64> {
            let raw = read_guest_bytes(&mut c, kh, "db.get")?;
            let data = c.data_mut().db_state.get(&raw);
            alloc_guest_bytes(&mut c, &data, "db.get")
        },
    )?;
    wrap_env(
        linker,
        "db.put",
        |mut c: Caller<'_, VirtualHost>, kh: i64, vh: i64| -> wasmtime::Result<i32> {
            let (raw, val) = (
                read_guest_bytes(&mut c, kh, "db.put")?,
                read_guest_bytes(&mut c, vh, "db.put")?,
            );
            Ok(i32::from(c.data_mut().db_state.put(&raw, val)))
        },
    )?;
    wrap_env(
        linker,
        "db.delete",
        |mut c: Caller<'_, VirtualHost>, kh: i64| -> wasmtime::Result<i32> {
            let raw = read_guest_bytes(&mut c, kh, "db.delete")?;
            Ok(i32::from(c.data_mut().db_state.delete(&raw)))
        },
    )
}
