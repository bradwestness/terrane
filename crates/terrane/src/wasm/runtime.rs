//! Embedded Wasmtime deterministic sandbox, capability-confined linker, fuel profiler,
//! and Cranelift AOT precompilation.

use crate::wasm::async_rt::{AsyncHostState, register_async_host_fns};
use crate::wasm::bridge::read_guest_bytes;
use crate::wasm::chan_rt::{ChanHostState, register_chan_host_fns};
use crate::wasm::db_rt::{DbHostState, register_db_host_fns};
use crate::wasm::engine::{EngineMode, instantiate_cached, read_fuel_consumed, shared_runtime};
use crate::wasm::fs_rt::{FsHostState, register_fs_host_fns};
pub use crate::wasm::host_config::{RunConfig, RunResult, RuntimeError};
use crate::wasm::http_rt::{HttpHostState, register_http_host_fns};
use crate::wasm::net_rt::{NetHostState, register_net_host_fns};
use crate::wasm::smt_rt::{SmtHostState, register_smt_host_fns};
use crate::wasm::wasm_exec_rt::{WasmExecHostState, register_wasm_exec_host_fns};
use wasmtime::{Caller, Engine, Linker, Module, Val};

pub(crate) struct VirtualHost {
    pub(crate) io_log: Vec<i64>,
    pub(crate) stdout: String,
    pub(crate) clock: i64,
    clock_step: i64,
    clock_reads: u64,
    rng_state: u64,
    rng_draws: u64,
    pub(crate) async_state: AsyncHostState,
    pub(crate) chan_state: ChanHostState,
    pub(crate) fs_state: FsHostState,
    pub(crate) http_state: HttpHostState,
    pub(crate) db_state: DbHostState,
    pub(crate) net_state: NetHostState,
    pub(crate) smt_state: SmtHostState,
    pub(crate) wasm_exec_state: WasmExecHostState,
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
            chan_state: ChanHostState::new(cfg),
            fs_state: FsHostState::new(cfg),
            http_state: HttpHostState::new(cfg),
            db_state: DbHostState::new(cfg),
            net_state: NetHostState::new(cfg),
            smt_state: SmtHostState::new(cfg),
            wasm_exec_state: WasmExecHostState::new(cfg),
        }
    }

    pub(crate) fn tick_clock(&mut self) -> i64 {
        let now = self.clock;
        self.clock = self.clock.wrapping_add(self.clock_step);
        self.clock_reads += 1;
        now
    }

    pub(crate) fn next_rng(&mut self) -> i64 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        self.rng_draws += 1;
        i64::from_ne_bytes(x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_ne_bytes())
    }
}

pub(crate) fn import_capability(module: &str, name: &str) -> Option<(u16, &'static str)> {
    const PREFIXES: [(&str, u16, &str); 11] = [
        ("io.", 2, "io"),
        ("clock.", 4, "clock"),
        ("rng.", 8, "rng"),
        ("async.", 16, "async"),
        ("chan.", 16, "async"),
        ("fs.", 32, "fs"),
        ("http.", 64, "http"),
        ("db.", 128, "db"),
        ("net.", 256, "net"),
        ("smt.", 512, "smt"),
        ("wasm.", 1024, "wasm"),
    ];
    if module != "env" {
        return None;
    }
    PREFIXES
        .iter()
        .find(|(p, _, _)| name.starts_with(p))
        .map(|&(_, b, c)| (b, c))
}

pub(crate) fn verify_module_imports(
    module: &Module,
    allowed_mask: u16,
) -> Result<(), RuntimeError> {
    for imp in module.imports() {
        match import_capability(imp.module(), imp.name()) {
            Some((bit, cap)) if (allowed_mask & bit) == 0 => {
                return Err(RuntimeError::CapabilityDenied {
                    capability: cap.to_owned(),
                    import: format!("{}::{}", imp.module(), imp.name()),
                });
            }
            None => {
                return Err(RuntimeError::CapabilityDenied {
                    capability: "unknown".to_owned(),
                    import: format!("{}::{}", imp.module(), imp.name()),
                });
            }
            Some(_) => {}
        }
    }
    Ok(())
}

pub(crate) fn wrap_env<Params, Results>(
    linker: &mut Linker<VirtualHost>,
    name: &str,
    func: impl wasmtime::IntoFunc<VirtualHost, Params, Results>,
) -> Result<(), RuntimeError> {
    linker
        .func_wrap("env", name, func)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}

pub(crate) fn build_host_linker_for_mask(
    engine: &Engine,
    allowed_mask: Option<u16>,
) -> Result<Linker<VirtualHost>, RuntimeError> {
    let allow = |bit: u16| allowed_mask.is_none_or(|m| (m & bit) != 0);
    let mut linker: Linker<VirtualHost> = Linker::new(engine);
    if allow(2) {
        wrap_env(
            &mut linker,
            "io.write_i64",
            |mut c: Caller<'_, VirtualHost>, v: i64| {
                c.data_mut().io_log.push(v);
            },
        )?;
        wrap_env(
            &mut linker,
            "io.write_bytes",
            |mut c: Caller<'_, VirtualHost>, h: i64| -> wasmtime::Result<()> {
                let bytes = read_guest_bytes(&mut c, h, "io.write_bytes")?;
                c.data_mut()
                    .stdout
                    .push_str(&String::from_utf8_lossy(&bytes));
                Ok(())
            },
        )?;
    }
    if allow(4) {
        wrap_env(
            &mut linker,
            "clock.now",
            |mut c: Caller<'_, VirtualHost>| c.data_mut().tick_clock(),
        )?;
    }
    if allow(8) {
        wrap_env(
            &mut linker,
            "rng.next_i64",
            |mut c: Caller<'_, VirtualHost>| c.data_mut().next_rng(),
        )?;
    }
    if allow(16) {
        register_async_host_fns(&mut linker)?;
        register_chan_host_fns(&mut linker)?;
    }
    if allow(32) {
        register_fs_host_fns(&mut linker)?;
    }
    if allow(64) {
        register_http_host_fns(&mut linker)?;
    }
    if allow(128) {
        register_db_host_fns(&mut linker)?;
    }
    if allow(256) {
        register_net_host_fns(&mut linker)?;
    }
    if allow(512) {
        register_smt_host_fns(&mut linker)?;
    }
    if allow(1024) {
        register_wasm_exec_host_fns(&mut linker)?;
    }
    Ok(linker)
}

/// Precompiles a `.wasm` binary to native Cranelift AOT machine code (`.cwasm`) with fuel metering.
pub fn precompile_aot(wasm_bytes: &[u8]) -> Result<Vec<u8>, RuntimeError> {
    shared_runtime(EngineMode::DebugFuel)?
        .engine
        .precompile_module(wasm_bytes)
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))
}

/// Precompiles a `.wasm` binary to speed-optimized Cranelift AOT machine code (`.cwasm`).
pub fn precompile_aot_release(wasm_bytes: &[u8]) -> Result<Vec<u8>, RuntimeError> {
    shared_runtime(EngineMode::ReleaseFast)?
        .engine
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
    let (mut store, instance) = instantiate_cached(wasm_bytes, run_cfg)?;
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
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
    let fuel_consumed = read_fuel_consumed(&store, run_cfg)?;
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
        http_requests: host.http_state.requests,
        http_blocked: host.http_state.blocked,
        db_reads: host.db_state.reads,
        db_writes: host.db_state.writes,
        db_blocked: host.db_state.blocked,
        db_entries: host.db_state.entries.clone(),
        chan_sends: host.chan_state.sends,
        chan_recvs: host.chan_state.recvs,
        chan_backpressure: host.chan_state.backpressure_events,
        net_connects: host.net_state.connects,
        net_sends: host.net_state.sends,
        net_recvs: host.net_state.recvs,
        net_drops: host.net_state.drops,
        net_blocked: host.net_state.blocked,
    })
}

#[allow(clippy::cast_precision_loss)]
const fn int_arg_to_f64_bits(v: i64) -> u64 {
    (v as f64).to_bits()
}
