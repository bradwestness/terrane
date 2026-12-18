//! Deterministic virtual async runtime for structured concurrency (`async.sleep_ms`,
//! `async.yield`, `join`, and `race`) inside Wasmtime.

use crate::wasm::RunConfig;
use crate::wasm::fs_rt::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::runtime::{RuntimeError, VirtualHost, wrap_env};
use std::collections::VecDeque;
use wasmtime::{Caller, Linker};

#[derive(Default)]
struct BranchSnap {
    dt: i64,
    io: Vec<i64>,
    stdout: String,
    http_status: i64,
}

struct ForkFrame {
    base_clock: i64,
    base_io_len: usize,
    base_stdout_len: usize,
    base_http_status: i64,
    branch1: Option<BranchSnap>,
}

/// Per-instance deterministic virtual async scheduler state stored on [`VirtualHost`].
pub(crate) struct AsyncHostState {
    sched_rng: u64,
    forks: Vec<ForkFrame>,
    pub(crate) yields: u64,
    pub(crate) cancellations: u64,
}

impl AsyncHostState {
    pub(crate) fn new(seed: u64) -> Self {
        let mixed = seed ^ 0xA51C_F02C_5EED_0001;
        Self {
            sched_rng: if mixed == 0 {
                0xD1B5_4A32_D192_ED03
            } else {
                mixed
            },
            forks: Vec::new(),
            yields: 0,
            cancellations: 0,
        }
    }

    const fn next_bit(&mut self) -> i32 {
        if (crate::wasm::runtime::xorshift64star(&mut self.sched_rng) >> 63) != 0 {
            1
        } else {
            0
        }
    }
}

impl VirtualHost {
    fn take_branch_snap(&mut self, frame: &ForkFrame) -> BranchSnap {
        BranchSnap {
            dt: self.clock.saturating_sub(frame.base_clock),
            io: self.io_log.split_off(frame.base_io_len),
            stdout: self.stdout.split_off(frame.base_stdout_len),
            http_status: self.http_state.last_status,
        }
    }

    fn apply_branch_snap(&mut self, snap: BranchSnap) {
        self.io_log.extend(snap.io);
        self.stdout.push_str(&snap.stdout);
        self.http_state.last_status = snap.http_status;
    }
    pub(crate) fn async_sleep_ms(&mut self, ms: i64) -> wasmtime::Result<()> {
        if ms < 0 {
            return Err(wasmtime::Error::msg(format!(
                "async.sleep_ms duration must be >= 0, got {ms}"
            )));
        }
        self.clock = self.clock.saturating_add(ms);
        Ok(())
    }

    pub(crate) fn async_yield(&mut self) {
        self.async_state.yields += 1;
    }

    pub(crate) fn async_fork_begin(&mut self) -> wasmtime::Result<i32> {
        const MAX_FORK_DEPTH: usize = 1024;
        if self.async_state.forks.len() >= MAX_FORK_DEPTH {
            return Err(wasmtime::Error::msg(
                "structured async fork nesting depth exceeded 1024",
            ));
        }
        self.async_state.forks.push(ForkFrame {
            base_clock: self.clock,
            base_io_len: self.io_log.len(),
            base_stdout_len: self.stdout.len(),
            base_http_status: self.http_state.last_status,
            branch1: None,
        });
        Ok(self.async_state.next_bit())
    }

    pub(crate) fn async_fork_branch(&mut self) -> wasmtime::Result<()> {
        let frame =
            self.async_state.forks.pop().ok_or_else(|| {
                wasmtime::Error::msg("async.fork_branch called without active fork")
            })?;
        let snap = self.take_branch_snap(&frame);
        self.clock = frame.base_clock;
        self.http_state.last_status = frame.base_http_status;
        let mut frame = frame;
        frame.branch1 = Some(snap);
        self.async_state.forks.push(frame);
        Ok(())
    }

    pub(crate) fn async_join_end(&mut self) -> wasmtime::Result<()> {
        let frame = self
            .async_state
            .forks
            .pop()
            .ok_or_else(|| wasmtime::Error::msg("async.join_end called without active fork"))?;
        let b2 = self.take_branch_snap(&frame);
        let b1 = frame.branch1.unwrap_or_default();
        self.clock = frame.base_clock.saturating_add(b1.dt.max(b2.dt));
        let (first, second) = if b1.dt <= b2.dt { (b1, b2) } else { (b2, b1) };
        self.apply_branch_snap(first);
        self.apply_branch_snap(second);
        Ok(())
    }

    pub(crate) fn async_race_end(&mut self, order: i32) -> wasmtime::Result<i32> {
        let frame = self
            .async_state
            .forks
            .pop()
            .ok_or_else(|| wasmtime::Error::msg("async.race_end called without active fork"))?;
        let b2 = self.take_branch_snap(&frame);
        let b1 = frame.branch1.unwrap_or_default();
        let (lhs, rhs) = if order == 0 { (b1, b2) } else { (b2, b1) };
        let lhs_wins = match lhs.dt.cmp(&rhs.dt) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => self.async_state.next_bit() == 0,
        };
        let winner = if lhs_wins { lhs } else { rhs };
        self.clock = frame.base_clock.saturating_add(winner.dt);
        self.apply_branch_snap(winner);
        self.async_state.cancellations += 1;
        Ok(i32::from(!lhs_wins))
    }
}

pub(crate) fn register_async_host_fns(
    linker: &mut Linker<VirtualHost>,
) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "async.sleep_ms",
        |mut c: Caller<'_, VirtualHost>, ms: i64| c.data_mut().async_sleep_ms(ms),
    )?;
    wrap_env(linker, "async.yield", |mut c: Caller<'_, VirtualHost>| {
        c.data_mut().async_yield();
    })?;
    wrap_env(
        linker,
        "async.fork_begin",
        |mut c: Caller<'_, VirtualHost>| c.data_mut().async_fork_begin(),
    )?;
    wrap_env(
        linker,
        "async.fork_branch",
        |mut c: Caller<'_, VirtualHost>| c.data_mut().async_fork_branch(),
    )?;
    wrap_env(
        linker,
        "async.join_end",
        |mut c: Caller<'_, VirtualHost>| c.data_mut().async_join_end(),
    )?;
    wrap_env(
        linker,
        "async.race_end",
        |mut c: Caller<'_, VirtualHost>, o: i32| c.data_mut().async_race_end(o),
    )?;
    register_chan_host_fns(linker)
}

fn register_chan_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "chan.new",
        |mut c: Caller<'_, VirtualHost>, cap: i64| {
            let cap_usize = usize::try_from(cap)
                .ok()
                .filter(|&n| (1..=MAX_CHAN_CAPACITY).contains(&n))
                .ok_or_else(|| {
                    wasmtime::Error::msg(format!(
                        "chan.new capacity must be in 1..={MAX_CHAN_CAPACITY}, got {cap}"
                    ))
                })?;
            let state = &mut c.data_mut().chan_state;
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
        },
    )?;
    wrap_env(
        linker,
        "chan.send",
        |mut c: Caller<'_, VirtualHost>, ch: i64, dh: i64| {
            let data = read_guest_bytes(&mut c, dh, "chan.send")?;
            let state = &mut c.data_mut().chan_state;
            if data.len() > state.max_chunk_bytes {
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
        },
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

const MAX_CHANNELS: usize = 256;
const MAX_CHAN_CAPACITY: usize = 1024;

#[derive(Debug, Clone)]
struct BoundedChan {
    cap: usize,
    closed: bool,
    queue: VecDeque<Vec<u8>>,
}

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
        self.channels.get(usize::try_from(handle).ok()?)
    }
    fn get_chan_mut(&mut self, handle: i64) -> Option<&mut BoundedChan> {
        self.channels.get_mut(usize::try_from(handle).ok()?)
    }
}
