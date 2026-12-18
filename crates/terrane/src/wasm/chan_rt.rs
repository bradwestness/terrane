//! Deterministic bounded backpressured async channels/streams (`SimChan`) for `Effect::Async`.
//!
//! Provides WASI Preview 3 `stream<list<u8>>`-compatible bounded FIFO channels with explicit
//! capacity ceilings, backpressure rejection (`chan.send` returning `false` when full),
//! half-close draining semantics (`chan.close`), and telemetry counters.

use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::{VirtualHost, wrap_env};
use std::collections::VecDeque;
use wasmtime::{Caller, Linker};

/// Maximum number of channels openable per sandbox execution.
const MAX_CHANNELS: usize = 256;
/// Maximum capacity allowed for any single bounded channel.
const MAX_CHAN_CAPACITY: usize = 1024;

#[derive(Debug, Clone)]
struct BoundedChan {
    cap: usize,
    closed: bool,
    queue: VecDeque<Vec<u8>>,
}

/// Deterministic in-memory bounded channel table attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct ChanHostState {
    channels: Vec<BoundedChan>,
    max_chunk_bytes: usize,
    pub(crate) sends: u64,
    pub(crate) recvs: u64,
    pub(crate) backpressure_events: u64,
}

impl ChanHostState {
    pub(crate) const fn new(cfg: &RunConfig) -> Self {
        Self {
            channels: Vec::new(),
            max_chunk_bytes: cfg.chan_max_chunk_bytes,
            sends: 0,
            recvs: 0,
            backpressure_events: 0,
        }
    }

    fn get_chan(&self, handle: i64) -> Option<&BoundedChan> {
        let idx = usize::try_from(handle).ok()?;
        self.channels.get(idx)
    }

    fn get_chan_mut(&mut self, handle: i64) -> Option<&mut BoundedChan> {
        let idx = usize::try_from(handle).ok()?;
        self.channels.get_mut(idx)
    }
}

fn handle_chan_new(caller: &mut Caller<'_, VirtualHost>, cap: i64) -> wasmtime::Result<i64> {
    let cap_usize = usize::try_from(cap)
        .map_err(|_| wasmtime::Error::msg(format!("chan.new capacity must be >= 1, got {cap}")))?;
    if cap_usize == 0 || cap_usize > MAX_CHAN_CAPACITY {
        return Err(wasmtime::Error::msg(format!(
            "chan.new capacity must be in 1..={MAX_CHAN_CAPACITY}, got {cap}"
        )));
    }
    let state = &mut caller.data_mut().chan_state;
    if state.channels.len() >= MAX_CHANNELS {
        return Err(wasmtime::Error::msg(format!(
            "chan.new exceeded maximum channel limit ({MAX_CHANNELS})"
        )));
    }
    let id = i64::try_from(state.channels.len())
        .map_err(|_| wasmtime::Error::msg("chan.new handle overflow"))?;
    state.channels.push(BoundedChan {
        cap: cap_usize,
        closed: false,
        queue: VecDeque::with_capacity(cap_usize.min(64)),
    });
    Ok(id)
}

fn handle_chan_send(
    caller: &mut Caller<'_, VirtualHost>,
    ch: i64,
    data_handle: i64,
) -> wasmtime::Result<i32> {
    let data = read_guest_bytes(caller, data_handle, "chan.send")?;
    let state = &mut caller.data_mut().chan_state;
    let max_chunk = state.max_chunk_bytes;
    if data.len() > max_chunk {
        state.backpressure_events += 1;
        return Ok(0);
    }
    let Some(chan) = state.get_chan_mut(ch) else {
        return Ok(0);
    };
    if chan.closed || chan.queue.len() >= chan.cap {
        state.backpressure_events += 1;
        return Ok(0);
    }
    chan.queue.push_back(data);
    state.sends += 1;
    Ok(1)
}

/// Registers `env.chan.{new, send, recv, close, len, is_closed}` on the Wasmtime linker.
pub(crate) fn register_chan_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "chan.new",
        |mut c: Caller<'_, VirtualHost>, cap: i64| handle_chan_new(&mut c, cap),
    )?;
    wrap_env(
        linker,
        "chan.send",
        |mut c: Caller<'_, VirtualHost>, ch: i64, d: i64| handle_chan_send(&mut c, ch, d),
    )?;
    wrap_env(
        linker,
        "chan.recv",
        |mut c: Caller<'_, VirtualHost>, ch: i64| -> wasmtime::Result<i64> {
            let state = &mut c.data_mut().chan_state;
            let data = state
                .get_chan_mut(ch)
                .and_then(|q| q.queue.pop_front())
                .map_or_else(Vec::new, |chunk| {
                    state.recvs += 1;
                    chunk
                });
            alloc_guest_bytes(&mut c, &data, "chan.recv")
        },
    )?;
    wrap_env(
        linker,
        "chan.close",
        |mut c: Caller<'_, VirtualHost>, ch: i64| {
            if let Some(q) = c.data_mut().chan_state.get_chan_mut(ch) {
                q.closed = true;
            }
        },
    )?;
    wrap_env(
        linker,
        "chan.len",
        |c: Caller<'_, VirtualHost>, ch: i64| -> i64 {
            c.data()
                .chan_state
                .get_chan(ch)
                .and_then(|q| i64::try_from(q.queue.len()).ok())
                .unwrap_or(0)
        },
    )?;
    wrap_env(
        linker,
        "chan.is_closed",
        |c: Caller<'_, VirtualHost>, ch: i64| -> i32 {
            i32::from(c.data().chan_state.get_chan(ch).is_none_or(|q| q.closed))
        },
    )
}
