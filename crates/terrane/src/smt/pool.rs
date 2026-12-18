//! Bounded process-wide parallel Z3 worker pool.
//!
//! Coordinates up to `N` warm [`Z3Worker`] subprocesses per solver binary across concurrent
//! callers (`terrane prove`, parallel `terrane verify plates`, and MCP oracle requests) with
//! BLAKE3 `Proved` caching and deterministic result ordering.

use crate::smt::cache;
use crate::smt::solver::{SmtQuery, SolverOutcome, Z3Config};
use crate::smt::worker::{WorkerErr, Z3Worker};
use crate::smt::{ObligationStatus, SmtError};
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

const MAX_DEFAULT_WORKERS: usize = 12;

pub(crate) fn max_z3_workers() -> usize {
    if let Ok(raw) = std::env::var("TERRANE_Z3_JOBS")
        && let Ok(parsed) = raw.trim().parse::<usize>()
        && parsed > 0
    {
        return parsed.min(32);
    }
    std::thread::available_parallelism()
        .map_or(4, NonZeroUsize::get)
        .clamp(1, MAX_DEFAULT_WORKERS)
}

struct PoolState {
    active_slots: usize,
    idle: HashMap<String, Vec<Z3Worker>>,
}

struct GlobalZ3Pool {
    state: Mutex<PoolState>,
    cvar: Condvar,
}

static Z3_POOL: OnceLock<GlobalZ3Pool> = OnceLock::new();

fn global_pool() -> &'static GlobalZ3Pool {
    Z3_POOL.get_or_init(|| GlobalZ3Pool {
        state: Mutex::new(PoolState {
            active_slots: 0,
            idle: HashMap::new(),
        }),
        cvar: Condvar::new(),
    })
}

struct WorkerLease {
    binary: String,
    worker: Option<Z3Worker>,
    from_idle: bool,
}

impl WorkerLease {
    fn acquire(binary: &str) -> Result<Self, SmtError> {
        let pool = global_pool();
        let cap = max_z3_workers();
        let idle_worker = {
            let mut st = pool
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while st.active_slots >= cap {
                st = pool
                    .cvar
                    .wait(st)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            st.active_slots += 1;
            st.idle.get_mut(binary).and_then(Vec::pop)
        };

        let (worker, from_idle) = if let Some(w) = idle_worker {
            (w, true)
        } else {
            match Z3Worker::spawn(binary) {
                Ok(w) => (w, false),
                Err(e) => {
                    release_slot(binary, None);
                    return Err(e);
                }
            }
        };

        Ok(Self {
            binary: binary.to_owned(),
            worker: Some(worker),
            from_idle,
        })
    }

    fn execute(&mut self, query: &SmtQuery, timeout_ms: u32) -> Result<SolverOutcome, SmtError> {
        let t0 = std::time::Instant::now();
        for attempt in 0..2 {
            let worker = if let Some(w) = self.worker.as_mut() {
                w
            } else {
                self.worker = Some(Z3Worker::spawn(&self.binary)?);
                self.from_idle = false;
                self.worker.as_mut().ok_or_else(|| {
                    SmtError::SolverProtocol("failed to initialize Z3 worker".to_owned())
                })?
            };

            match worker.run_query(query, timeout_ms) {
                Ok(mut outcome) => {
                    self.from_idle = false;
                    outcome.elapsed_ms =
                        u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
                    return Ok(outcome);
                }
                Err(WorkerErr::HardTimeout) => {
                    self.worker = None;
                    return Ok(SolverOutcome {
                        status: ObligationStatus::Unknown,
                        counterexample: None,
                        elapsed_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX),
                    });
                }
                Err(WorkerErr::Protocol(msg)) => {
                    self.worker = None;
                    return Err(SmtError::SolverProtocol(msg));
                }
                Err(WorkerErr::Broken(io_err)) => {
                    let was_reused = self.from_idle && attempt == 0;
                    self.worker = None;
                    self.from_idle = false;
                    if !was_reused {
                        return Err(SmtError::SpawnFailed {
                            binary: self.binary.clone(),
                            source: io_err,
                        });
                    }
                }
            }
        }
        Err(SmtError::SolverProtocol(
            "Z3 worker failed after retry".to_owned(),
        ))
    }
}

impl Drop for WorkerLease {
    fn drop(&mut self) {
        let healthy = self.worker.take().filter(|w| !w.tainted);
        release_slot(&self.binary, healthy);
    }
}

fn release_slot(binary: &str, healthy_worker: Option<Z3Worker>) {
    let pool = global_pool();
    let cap = max_z3_workers();
    let mut st = pool
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    st.active_slots = st.active_slots.saturating_sub(1);
    if let Some(worker) = healthy_worker {
        let list = st.idle.entry(binary.to_owned()).or_default();
        if list.len() < cap {
            list.push(worker);
        }
    }
    pool.cvar.notify_one();
}

/// Executes a single [`SmtQuery`] via the persistent Z3 worker pool with BLAKE3 caching
/// and hard wall-clock timeout protection.
pub(crate) fn run_pooled_query(
    query: &SmtQuery,
    config: &Z3Config,
) -> Result<SolverOutcome, SmtError> {
    let cache_key = check_cache_key(query, config)?;
    if let Some(key) = cache_key
        && cache::is_proved_cached(key)
    {
        return Ok(SolverOutcome {
            status: ObligationStatus::Proved,
            counterexample: None,
            elapsed_ms: 0,
        });
    }

    let mut lease = WorkerLease::acquire(&config.binary)?;
    let outcome = lease.execute(query, config.timeout_ms)?;
    if outcome.status == ObligationStatus::Proved
        && let Some(key) = cache_key
    {
        cache::record_proved_cached(key);
    }
    Ok(outcome)
}

/// Executes a batch of [`SmtQuery`] items in parallel across persistent pooled Z3 workers,
/// preserving exact input ordering and deterministic BLAKE3 caching.
pub(crate) fn prove_queries_parallel(
    queries: &[SmtQuery],
    config: &Z3Config,
) -> Result<Vec<SolverOutcome>, SmtError> {
    if queries.is_empty() {
        return Ok(Vec::new());
    }

    let use_cache = config.use_cache && !cache::disabled_by_env();
    let z3_ver = if use_cache {
        Some(cache::probe_z3_version(&config.binary)?)
    } else {
        None
    };

    let mut outcomes: Vec<Option<SolverOutcome>> = vec![None; queries.len()];
    let mut pending: Vec<(usize, Option<[u8; 32]>)> = Vec::new();
    partition_cached(queries, z3_ver.as_deref(), &mut outcomes, &mut pending);

    if pending.is_empty() {
        return Ok(outcomes.into_iter().flatten().collect());
    }

    if pending.len() == 1 {
        let (idx, key) = pending[0];
        let mut lease = WorkerLease::acquire(&config.binary)?;
        let outcome = lease.execute(&queries[idx], config.timeout_ms)?;
        record_if_proved(&outcome, key);
        outcomes[idx] = Some(outcome);
        return Ok(outcomes.into_iter().flatten().collect());
    }

    solve_pending_in_parallel(queries, &pending, config, &mut outcomes)?;
    Ok(outcomes.into_iter().flatten().collect())
}

fn partition_cached(
    queries: &[SmtQuery],
    z3_ver: Option<&str>,
    outcomes: &mut [Option<SolverOutcome>],
    pending: &mut Vec<(usize, Option<[u8; 32]>)>,
) {
    for (idx, query) in queries.iter().enumerate() {
        if let Some(ver) = z3_ver {
            let key = cache::proof_cache_key(ver, &query.script);
            if cache::is_proved_cached(key) {
                outcomes[idx] = Some(SolverOutcome {
                    status: ObligationStatus::Proved,
                    counterexample: None,
                    elapsed_ms: 0,
                });
                continue;
            }
            pending.push((idx, Some(key)));
        } else {
            pending.push((idx, None));
        }
    }
}

fn record_if_proved(outcome: &SolverOutcome, key: Option<[u8; 32]>) {
    if outcome.status == ObligationStatus::Proved
        && let Some(k) = key
    {
        cache::record_proved_cached(k);
    }
}

fn solve_pending_in_parallel(
    queries: &[SmtQuery],
    pending: &[(usize, Option<[u8; 32]>)],
    config: &Z3Config,
    outcomes: &mut [Option<SolverOutcome>],
) -> Result<(), SmtError> {
    let worker_count = pending.len().min(max_z3_workers());
    let next = AtomicUsize::new(0);
    let results_mutex: Mutex<Vec<Option<Result<SolverOutcome, SmtError>>>> =
        Mutex::new((0..pending.len()).map(|_| None).collect());

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let next_ref = &next;
            let results_ref = &results_mutex;
            scope.spawn(move || {
                let mut lease = match WorkerLease::acquire(&config.binary) {
                    Ok(l) => l,
                    Err(e) => {
                        let pos = next_ref.fetch_add(1, Ordering::Relaxed);
                        if pos < pending.len() {
                            let mut guard = results_ref
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            guard[pos] = Some(Err(e));
                        }
                        return;
                    }
                };
                loop {
                    let pos = next_ref.fetch_add(1, Ordering::Relaxed);
                    if pos >= pending.len() {
                        break;
                    }
                    let (q_idx, cache_key) = pending[pos];
                    let res = lease.execute(&queries[q_idx], config.timeout_ms);
                    if let Ok(ref out) = res {
                        record_if_proved(out, cache_key);
                    }
                    let mut guard = results_ref
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    guard[pos] = Some(res);
                }
            });
        }
    });

    let solved = results_mutex
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for res in solved.iter().flatten() {
        if let Err(e) = res {
            return Err(clone_smt_error(e));
        }
    }
    for (&(q_idx, _), maybe_res) in pending.iter().zip(solved) {
        let outcome = maybe_res.ok_or_else(|| {
            SmtError::SolverProtocol("parallel Z3 worker exited before completing batch".to_owned())
        })??;
        outcomes[q_idx] = Some(outcome);
    }
    Ok(())
}

fn clone_smt_error(err: &SmtError) -> SmtError {
    match err {
        SmtError::SpawnFailed { binary, source } => SmtError::SpawnFailed {
            binary: binary.clone(),
            source: std::io::Error::new(source.kind(), source.to_string()),
        },
        SmtError::SolverProtocol(msg) => SmtError::SolverProtocol(msg.clone()),
    }
}

fn check_cache_key(query: &SmtQuery, config: &Z3Config) -> Result<Option<[u8; 32]>, SmtError> {
    if config.use_cache && !cache::disabled_by_env() {
        let ver = cache::probe_z3_version(&config.binary)?;
        Ok(Some(cache::proof_cache_key(&ver, &query.script)))
    } else {
        Ok(None)
    }
}
