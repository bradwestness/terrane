//! Deterministic virtual async runtime for structured concurrency (`async.sleep_ms`,
//! `async.yield`, `join`, and `race`) inside Wasmtime.

use crate::wasm::runtime::{RuntimeError, VirtualHost};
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

    fn next_bit(&mut self) -> i32 {
        let mut x = self.sched_rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.sched_rng = x;
        let out = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        i32::from((out >> 63) != 0)
    }
}

impl VirtualHost {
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
            self.async_state.forks.last_mut().ok_or_else(|| {
                wasmtime::Error::msg("async.fork_branch called without active fork")
            })?;
        let dt = self.clock.saturating_sub(frame.base_clock);
        let io = self.io_log.split_off(frame.base_io_len);
        let stdout = self.stdout.split_off(frame.base_stdout_len);
        let http_status = self.http_state.last_status;
        frame.branch1 = Some(BranchSnap {
            dt,
            io,
            stdout,
            http_status,
        });
        self.clock = frame.base_clock;
        self.http_state.last_status = frame.base_http_status;
        Ok(())
    }

    pub(crate) fn async_join_end(&mut self) -> wasmtime::Result<()> {
        let frame = self
            .async_state
            .forks
            .pop()
            .ok_or_else(|| wasmtime::Error::msg("async.join_end called without active fork"))?;
        let b2 = BranchSnap {
            dt: self.clock.saturating_sub(frame.base_clock),
            io: self.io_log.split_off(frame.base_io_len),
            stdout: self.stdout.split_off(frame.base_stdout_len),
            http_status: self.http_state.last_status,
        };
        let b1 = frame.branch1.unwrap_or_default();
        self.clock = frame.base_clock.saturating_add(b1.dt.max(b2.dt));
        if b1.dt <= b2.dt {
            self.io_log.extend(b1.io);
            self.io_log.extend(b2.io);
            self.stdout.push_str(&b1.stdout);
            self.stdout.push_str(&b2.stdout);
            self.http_state.last_status = b2.http_status;
        } else {
            self.io_log.extend(b2.io);
            self.io_log.extend(b1.io);
            self.stdout.push_str(&b2.stdout);
            self.stdout.push_str(&b1.stdout);
            self.http_state.last_status = b1.http_status;
        }
        Ok(())
    }

    pub(crate) fn async_race_end(&mut self, order: i32) -> wasmtime::Result<i32> {
        let frame = self
            .async_state
            .forks
            .pop()
            .ok_or_else(|| wasmtime::Error::msg("async.race_end called without active fork"))?;
        let b2 = BranchSnap {
            dt: self.clock.saturating_sub(frame.base_clock),
            io: self.io_log.split_off(frame.base_io_len),
            stdout: self.stdout.split_off(frame.base_stdout_len),
            http_status: self.http_state.last_status,
        };
        let b1 = frame.branch1.unwrap_or_default();
        let (lhs, rhs) = if order == 0 { (b1, b2) } else { (b2, b1) };
        let lhs_wins = match lhs.dt.cmp(&rhs.dt) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => self.async_state.next_bit() == 0,
        };
        let winner = if lhs_wins { lhs } else { rhs };
        self.clock = frame.base_clock.saturating_add(winner.dt);
        self.io_log.extend(winner.io);
        self.stdout.push_str(&winner.stdout);
        self.http_state.last_status = winner.http_status;
        self.async_state.cancellations += 1;
        Ok(i32::from(!lhs_wins))
    }
}

pub(crate) fn register_async_host_fns(
    linker: &mut Linker<VirtualHost>,
) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "async.sleep_ms",
            |mut caller: Caller<'_, VirtualHost>, ms: i64| caller.data_mut().async_sleep_ms(ms),
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "async.yield",
            |mut caller: Caller<'_, VirtualHost>| {
                caller.data_mut().async_yield();
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "async.fork_begin",
            |mut caller: Caller<'_, VirtualHost>| caller.data_mut().async_fork_begin(),
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "async.fork_branch",
            |mut caller: Caller<'_, VirtualHost>| caller.data_mut().async_fork_branch(),
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "async.join_end",
            |mut caller: Caller<'_, VirtualHost>| caller.data_mut().async_join_end(),
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "async.race_end",
            |mut caller: Caller<'_, VirtualHost>, order: i32| {
                caller.data_mut().async_race_end(order)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}
