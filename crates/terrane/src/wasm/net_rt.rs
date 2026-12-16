//! Deterministic virtualized TCP/UDP socket networking (`SimNet`) for `Effect::Net`.
//!
//! Provides zero-ambient-network mock socket endpoints with strict `host:port` sanitization,
//! address allowlist confinement (`net_allowed_addrs`), virtual latency injection, deterministic
//! packet-drop fault injection, echo/scripted peer replies, and DST offline mode.

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError, SimNetPeer};
use crate::wasm::runtime::VirtualHost;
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
    let (host_part, port_str, is_ipv6) = if let Some(after_open) = raw.strip_prefix('[') {
        let close = after_open.find(']')?;
        let port = after_open[close + 1..].strip_prefix(':')?;
        (&after_open[..close], port, true)
    } else {
        let (h, p) = raw.split_once(':')?;
        (h, p, false)
    };
    if port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let port: u16 = port_str.parse().ok()?;
    if port == 0 {
        return None;
    }
    let valid_host = !host_part.is_empty()
        && if is_ipv6 {
            host_part
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.'))
        } else {
            host_part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        };
    if !valid_host {
        return None;
    }
    let host_lc = host_part.to_ascii_lowercase();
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
    linker
        .func_wrap(
            "env",
            "net.connect",
            |mut caller: Caller<'_, VirtualHost>, addr_handle: i64| {
                handle_net_connect(&mut caller, addr_handle)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "net.send",
            |mut caller: Caller<'_, VirtualHost>, sock: i64, data_handle: i64| {
                handle_net_send(&mut caller, sock, data_handle)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "net.recv",
            |mut caller: Caller<'_, VirtualHost>, sock: i64| -> wasmtime::Result<i64> {
                let data = {
                    let net = &mut caller.data_mut().net_state;
                    if net.offline {
                        net.blocked += 1;
                        Vec::new()
                    } else if let Some(s) = net.get_sock_mut(sock) {
                        if s.closed {
                            Vec::new()
                        } else if let Some(frame) = s.inbox.pop_front() {
                            net.recvs += 1;
                            frame
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    }
                };
                alloc_guest_bytes(&mut caller, &data, "net.recv")
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "net.close",
            |mut caller: Caller<'_, VirtualHost>, sock: i64| {
                if let Some(s) = caller.data_mut().net_state.get_sock_mut(sock) {
                    s.closed = true;
                }
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::sanitize_net_addr;

    #[test]
    fn sanitize_net_addr_validates_host_ipv6_and_ports() {
        assert_eq!(
            sanitize_net_addr("SVC.Internal:5432"),
            Some((
                "svc.internal".to_owned(),
                5432,
                "svc.internal:5432".to_owned()
            ))
        );
        assert_eq!(
            sanitize_net_addr("[::1]:9000"),
            Some(("::1".to_owned(), 9000, "[::1]:9000".to_owned()))
        );
        assert_eq!(sanitize_net_addr("svc.internal"), None);
        assert_eq!(sanitize_net_addr("svc.internal:0"), None);
        assert_eq!(sanitize_net_addr("svc.internal:70000"), None);
        assert_eq!(sanitize_net_addr("https://svc.internal:80"), None);
        assert_eq!(sanitize_net_addr("bad host:80"), None);
    }
}
