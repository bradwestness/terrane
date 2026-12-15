//! Embedded Wasmtime deterministic sandbox, instruction fuel profiler, virtualized host
//! capabilities (`io`, `clock`, `rng`), and Cranelift AOT precompilation.

use crate::async_rt::{AsyncHostState, register_async_host_fns};
use crate::fs_rt::{FsHostState, register_fs_host_fns};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;
use wasmtime::{Caller, Config, Engine, Linker, Module, Store, Val};

/// Runtime errors returned by the embedded Wasmtime host.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Wasmtime engine, compilation, instantiation, or trap error.
    #[error("wasm runtime error: {0}")]
    Wasmtime(String),
    /// Requested export function was not found.
    #[error("exported function '{0}' not found in Wasm module")]
    MissingExport(String),
    /// Argument count mismatch when invoking an export.
    #[error("function '{name}' expects {expected} arg(s), got {actual}")]
    ArityMismatch {
        /// Exported function name.
        name: String,
        /// Expected parameter count.
        expected: usize,
        /// Supplied argument count.
        actual: usize,
    },
}

/// Configuration for deterministic Wasm execution and capability sandboxing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunConfig {
    /// Deterministic PRNG seed for `rng.next_i64`.
    pub seed: u64,
    /// Starting virtual clock timestamp for `clock.now`.
    pub start_clock: i64,
    /// Virtual clock tick increment per `clock.now` call.
    pub clock_step: i64,
    /// Maximum Wasm instruction fuel budget before trapping.
    pub fuel_limit: u64,
    /// Pre-populated virtual filesystem files (`path -> bytes`) for `Effect::Fs`.
    #[serde(default)]
    pub fs_files: BTreeMap<String, Vec<u8>>,
    /// When `true`, `fs.write_bytes` and `fs.delete` deterministically return `false`.
    #[serde(default)]
    pub fs_read_only: bool,
    /// Maximum byte size permitted for any single `fs.write_bytes` file.
    #[serde(default = "default_fs_max_file_bytes")]
    pub fs_max_file_bytes: usize,
}

const fn default_fs_max_file_bytes() -> usize {
    1_048_576
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            seed: 0x5EED_CAFE_1234_5678,
            start_clock: 1_000,
            clock_step: 10,
            fuel_limit: 1_000_000,
            fs_files: BTreeMap::new(),
            fs_read_only: false,
            fs_max_file_bytes: default_fs_max_file_bytes(),
        }
    }
}

/// Deterministic execution result and resource profile from running a Terrane Wasm module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunResult {
    /// Executed export function name.
    pub function: String,
    /// Return value formatted as a string (`None` for `unit`).
    pub return_value: Option<String>,
    /// Exact Wasm instructions (fuel) consumed.
    pub fuel_consumed: u64,
    /// Captured `io.write_i64` outputs in deterministic order.
    pub io_log: Vec<i64>,
    /// Captured UTF-8 text output from `io.write_bytes`.
    pub stdout: String,
    /// Number of `clock.now` calls made.
    pub clock_reads: u64,
    /// Number of `rng.next_i64` calls made.
    pub rng_draws: u64,
    /// Bytes bump-allocated in linear memory arena (0 if no arena used).
    pub arena_bytes_used: u32,
    /// Number of losing `(race ...)` branches deterministically cancelled.
    #[serde(default)]
    pub async_cancellations: u64,
    /// Number of `fs.read_bytes` calls executed.
    #[serde(default)]
    pub fs_reads: u64,
    /// Number of successful `fs.write_bytes` / `fs.delete` calls executed.
    #[serde(default)]
    pub fs_writes: u64,
    /// Final deterministic virtual filesystem snapshot after execution.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fs_files: BTreeMap<String, Vec<u8>>,
}

pub(crate) struct VirtualHost {
    pub(crate) io_log: Vec<i64>,
    pub(crate) stdout: String,
    pub(crate) clock: i64,
    clock_step: i64,
    clock_reads: u64,
    rng_state: u64,
    rng_draws: u64,
    pub(crate) async_state: AsyncHostState,
    pub(crate) fs_state: FsHostState,
}

impl VirtualHost {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        let seed = if cfg.seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            cfg.seed
        };
        Self {
            io_log: Vec::new(),
            stdout: String::new(),
            clock: cfg.start_clock,
            clock_step: cfg.clock_step,
            clock_reads: 0,
            rng_state: seed,
            rng_draws: 0,
            async_state: AsyncHostState::new(seed),
            fs_state: FsHostState::new(cfg),
        }
    }

    pub(crate) fn tick_clock(&mut self) -> i64 {
        let now = self.clock;
        self.clock = self.clock.wrapping_add(self.clock_step);
        self.clock_reads += 1;
        now
    }

    pub(crate) fn next_rng(&mut self) -> i64 {
        // Deterministic xorshift64*
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        self.rng_draws += 1;
        i64::from_ne_bytes(x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_ne_bytes())
    }
}

/// Precompiles a `.wasm` binary to native Cranelift AOT machine code (`.cwasm`).
pub fn precompile_aot(wasm_bytes: &[u8]) -> Result<Vec<u8>, RuntimeError> {
    let mut cfg = Config::new();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg).map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    engine
        .precompile_module(wasm_bytes)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))
}

/// Executes an exported function in `wasm_bytes` inside a deterministic Wasmtime sandbox.
pub fn run_wasm(
    wasm_bytes: &[u8],
    fn_name: &str,
    raw_args: &[i64],
    run_cfg: &RunConfig,
) -> Result<RunResult, RuntimeError> {
    let mut cfg = Config::new();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg).map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    let module =
        Module::new(&engine, wasm_bytes).map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let linker = build_host_linker(&engine)?;

    let mut store = Store::new(&engine, VirtualHost::new(run_cfg));
    store
        .set_fuel(run_cfg.fuel_limit)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let func = instance
        .get_func(&mut store, fn_name)
        .ok_or_else(|| RuntimeError::MissingExport(fn_name.to_owned()))?;

    let ty = func.ty(&store);
    let param_types: Vec<_> = ty.params().collect();
    if param_types.len() != raw_args.len() {
        return Err(RuntimeError::ArityMismatch {
            name: fn_name.to_owned(),
            expected: param_types.len(),
            actual: raw_args.len(),
        });
    }

    let wasm_args: Vec<Val> = param_types
        .iter()
        .zip(raw_args.iter())
        .map(|(pt, &v)| match pt {
            wasmtime::ValType::I32 => Val::I32(i32::try_from(v).unwrap_or(0)),
            wasmtime::ValType::F64 => Val::F64(int_arg_to_f64_bits(v)),
            _ => Val::I64(v),
        })
        .collect();

    let mut results = vec![Val::I64(0); ty.results().len()];
    func.call(&mut store, &wasm_args, &mut results)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let fuel_remaining = store
        .get_fuel()
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    let fuel_consumed = run_cfg.fuel_limit.saturating_sub(fuel_remaining);

    let arena_bytes_used = instance
        .get_global(&mut store, "__terrane_heap_ptr")
        .and_then(|g| g.get(&mut store).i32())
        .and_then(|ptr| u32::try_from(ptr.saturating_sub(16)).ok())
        .unwrap_or(0);

    let return_value = results.first().map(|val| match val {
        Val::I32(v) => v.to_string(),
        Val::I64(v) => v.to_string(),
        Val::F64(bits) => f64::from_bits(*bits).to_string(),
        other => format!("{other:?}"),
    });

    let host = store.data();
    Ok(RunResult {
        function: fn_name.to_owned(),
        return_value,
        fuel_consumed,
        io_log: host.io_log.clone(),
        stdout: host.stdout.clone(),
        clock_reads: host.clock_reads,
        rng_draws: host.rng_draws,
        arena_bytes_used,
        async_cancellations: host.async_state.cancellations,
        fs_reads: host.fs_state.reads,
        fs_writes: host.fs_state.writes,
        fs_files: host.fs_state.files.clone(),
    })
}

pub(crate) fn build_host_linker(engine: &Engine) -> Result<Linker<VirtualHost>, RuntimeError> {
    let mut linker: Linker<VirtualHost> = Linker::new(engine);
    linker
        .func_wrap(
            "env",
            "io.write_i64",
            |mut caller: Caller<'_, VirtualHost>, v: i64| {
                caller.data_mut().io_log.push(v);
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "io.write_bytes",
            |mut caller: Caller<'_, VirtualHost>, handle: i64| -> wasmtime::Result<()> {
                let bits = u64::from_ne_bytes(handle.to_ne_bytes());
                let ptr = usize::try_from(bits >> 32).unwrap_or(usize::MAX);
                let len = usize::try_from(bits & 0xFFFF_FFFF).unwrap_or(usize::MAX);
                let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
                    return Err(wasmtime::Error::msg(
                        "io.write_bytes called on module without exported linear memory",
                    ));
                };
                let end = ptr
                    .checked_add(len)
                    .ok_or_else(|| wasmtime::Error::msg("io.write_bytes handle overflow"))?;
                let slice = mem.data(&caller).get(ptr..end).ok_or_else(|| {
                    wasmtime::Error::msg(format!(
                        "io.write_bytes handle ({ptr}..{end}) out of linear memory bounds"
                    ))
                })?;
                let text = String::from_utf8_lossy(slice).into_owned();
                caller.data_mut().stdout.push_str(&text);
                Ok(())
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap("env", "clock.now", |mut caller: Caller<'_, VirtualHost>| {
            caller.data_mut().tick_clock()
        })
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    linker
        .func_wrap(
            "env",
            "rng.next_i64",
            |mut caller: Caller<'_, VirtualHost>| caller.data_mut().next_rng(),
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    register_async_host_fns(&mut linker)?;
    register_fs_host_fns(&mut linker)?;
    Ok(linker)
}

#[allow(clippy::cast_precision_loss)]
const fn int_arg_to_f64_bits(v: i64) -> u64 {
    (v as f64).to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{emit_wasm, parse_module};

    #[test]
    fn emits_valid_wasm_and_runs_with_fuel_and_arena() {
        let m = parse_module(
            "(module arena_demo
               (fn sum_three
                 (params (val a i64) (val b i64) (val c i64))
                 (eff alloc io)
                 (ret i64)
                 (body
                   (let buf (alloc 3))
                   (store buf 0 a)
                   (store buf 1 b)
                   (store buf 2 c)
                   (let total (add (add (load buf 0) (load buf 1)) (load buf 2)))
                   (do (host io.write_i64 total))
                   (ret total))))",
        )
        .expect("parse");

        let wasm = emit_wasm(&m).expect("emit wasm");
        let aot = precompile_aot(&wasm).expect("precompile aot");
        assert!(aot.len() > 16);

        let res = run_wasm(&wasm, "sum_three", &[10, 20, 12], &RunConfig::default()).expect("run");
        assert_eq!(res.return_value.as_deref(), Some("42"));
        assert_eq!(res.io_log, vec![42]);
        assert_eq!(res.arena_bytes_used, 24);
        assert!(res.fuel_consumed > 0);
    }

    #[test]
    fn emits_and_executes_unit_and_payload_enums_with_match_and_break() {
        // 1. Unit-only enum: zero memory pages, 0 arena bytes
        let unit_mod = parse_module(
            "(module unit_enum_demo
               (enum Phase (variant Init) (variant Run) (variant Done))
               (fn step_until_done
                 (params (val start Phase))
                 (eff)
                 (ret i64)
                 (body
                   (let_mut cur start)
                   (let_mut steps 0)
                   (while (not (is cur Done))
                     (match cur
                       (case (Init) (set cur (make Phase Run)))
                       (case (Run) (set cur (make Phase Done)))
                       (case (Done) (break)))
                     (set steps (add steps 1)))
                   (ret (add (mul steps 10) (tag cur))))))",
        )
        .expect("parse unit_enum_demo");
        let unit_wasm = emit_wasm(&unit_mod).expect("emit unit enum wasm");
        let r0 = run_wasm(&unit_wasm, "step_until_done", &[0], &RunConfig::default()).expect("run");
        assert_eq!(r0.return_value.as_deref(), Some("22"));
        assert_eq!(r0.arena_bytes_used, 0);

        // 2. Multi-field payload enum
        let pay_mod = parse_module(
            "(module shape_demo
               (enum Shape
                 (variant Circle i64)
                 (variant Rect i64 i64)
                 (variant Empty))
               (fn area_score
                 (params (val kind i64) (val a i64) (val b i64))
                 (eff alloc)
                 (ret i64)
                 (body
                   (let_mut s (make Shape Empty))
                   (if (eq kind 1) (then (set s (make Shape Circle a))))
                   (if (eq kind 2) (then (set s (make Shape Rect a b))))
                   (match s
                     (case (Circle r) (ret (mul 3 (mul r r))))
                     (case (Rect w h) (ret (mul w h)))
                     (case (Empty) (ret 0))))))",
        )
        .expect("parse shape_demo");
        let pay_wasm = emit_wasm(&pay_mod).expect("emit shape wasm");
        let rc = run_wasm(&pay_wasm, "area_score", &[1, 4, 0], &RunConfig::default()).expect("c");
        assert_eq!(rc.return_value.as_deref(), Some("48"));
        let rr = run_wasm(&pay_wasm, "area_score", &[2, 6, 7], &RunConfig::default()).expect("r");
        assert_eq!(rr.return_value.as_deref(), Some("42"));
        let re = run_wasm(&pay_wasm, "area_score", &[0, 9, 9], &RunConfig::default()).expect("e");
        assert_eq!(re.return_value.as_deref(), Some("0"));
    }

    #[test]
    fn structured_async_join_max_time_and_race_min_time_with_cancellation() {
        let m = parse_module(
            "(module async_rt_demo
               (fn work
                 (params (val id i64) (val ms i64))
                 (eff async io)
                 (ret i64)
                 (body
                   (do (host async.sleep_ms ms))
                   (do (host async.yield))
                   (do (host io.write_i64 id))
                   (ret id)))
               (fn run_join
                 (params (val t1 i64) (val t2 i64))
                 (eff async io clock)
                 (ret i64)
                 (body
                   (let start (host clock.now))
                   (scope
                     (join
                       (let a (call work 101 t1))
                       (let b (call work 202 t2)))
                     (let end (host clock.now))
                     (do (host io.write_i64 (add a b)))
                     (ret (sub end start)))))
               (fn run_race
                 (params (val t1 i64) (val t2 i64))
                 (eff async io clock)
                 (ret i64)
                 (body
                   (let start (host clock.now))
                   (let winner (race (call work 11 t1) (call work 22 t2)))
                   (let end (host clock.now))
                   (do (host io.write_i64 (sub end start)))
                   (ret winner))))",
        )
        .expect("parse async_rt_demo");

        let wasm = emit_wasm(&m).expect("emit async_rt_demo");
        let cfg = RunConfig {
            seed: 42,
            start_clock: 1_000,
            clock_step: 0,
            fuel_limit: 1_000_000,
            ..RunConfig::default()
        };

        // Join advances virtual clock by max(30, 80) == 80, logs completion order [101, 202, 303]
        let j = run_wasm(&wasm, "run_join", &[30, 80], &cfg).expect("run_join");
        assert_eq!(j.return_value.as_deref(), Some("80"));
        assert_eq!(j.io_log, vec![101, 202, 303]);
        assert_eq!(j.async_cancellations, 0);

        // Race picks faster branch (22 at 15ms vs 11 at 90ms), cancels 11's io_log!
        let r = run_wasm(&wasm, "run_race", &[90, 15], &cfg).expect("run_race");
        assert_eq!(r.return_value.as_deref(), Some("22"));
        assert_eq!(r.io_log, vec![22, 15]);
        assert_eq!(r.async_cancellations, 1);

        // Bit-exact deterministic tie-breaking for equal latencies on the same seed
        let t_a = run_wasm(&wasm, "run_race", &[25, 25], &cfg).expect("tie a");
        let t_b = run_wasm(&wasm, "run_race", &[25, 25], &cfg).expect("tie b");
        assert_eq!(t_a, t_b);
        assert_eq!(t_a.async_cancellations, 1);

        // Lexical shadowing inside `(scope ...)` must not clobber outer local of same name/type
        let shadow_mod = parse_module(
            "(module scope_shadow_rt
               (fn keep_outer
                 (params)
                 (eff async)
                 (ret i64)
                 (body
                   (let x 10)
                   (scope
                     (let x 99)
                     (do (host async.yield)))
                   (ret x))))",
        )
        .expect("parse scope_shadow_rt");
        let shadow_wasm = emit_wasm(&shadow_mod).expect("emit scope_shadow_rt");
        let sh = run_wasm(&shadow_wasm, "keep_outer", &[], &cfg).expect("run keep_outer");
        assert_eq!(sh.return_value.as_deref(), Some("10"));
    }
}
