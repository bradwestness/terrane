//! Process-wide cached Wasmtime engines for deterministic fuel-metered execution (default/debug),
//! zero-instrumentation release execution (`--release`: fuel OFF, Cranelift `OptLevel::Speed`),
//! and epoch-interrupted release execution (`epoch_deadline_ms: Some(..)`).

use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use crate::wasm::runtime::{build_host_linker_for_mask, verify_module_imports};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use wasmtime::{Config, Engine, Instance, Linker, Module, OptLevel, Store};

const MAX_CACHED_MODULES: usize = 256;
const EPOCH_TICK_MS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineMode {
    DebugFuel,
    ReleaseFast,
    ReleaseEpoch,
}

pub(crate) struct SharedRuntime {
    pub(crate) engine: Engine,
    linker: Linker<VirtualHost>,
    masked_linkers: Mutex<HashMap<u16, Linker<VirtualHost>>>,
    pinned_keys: HashSet<[u8; 32]>,
    pinned_modules: Mutex<HashMap<[u8; 32], Module>>,
    modules: Mutex<HashMap<[u8; 32], Module>>,
}

static DEBUG_RUNTIME: OnceLock<Result<SharedRuntime, String>> = OnceLock::new();
static RELEASE_FAST_RUNTIME: OnceLock<Result<SharedRuntime, String>> = OnceLock::new();
static RELEASE_EPOCH_RUNTIME: OnceLock<Result<SharedRuntime, String>> = OnceLock::new();
static EPOCH_TICKER_STARTED: OnceLock<()> = OnceLock::new();

fn build_runtime(mode: EngineMode) -> Result<SharedRuntime, String> {
    let mut cfg = Config::new();
    cfg.wasm_component_model(true);
    match mode {
        EngineMode::DebugFuel => {
            cfg.consume_fuel(true);
        }
        EngineMode::ReleaseFast => {
            cfg.consume_fuel(false);
            cfg.cranelift_opt_level(OptLevel::Speed);
            cfg.epoch_interruption(false);
        }
        EngineMode::ReleaseEpoch => {
            cfg.consume_fuel(false);
            cfg.cranelift_opt_level(OptLevel::Speed);
            cfg.epoch_interruption(true);
        }
    }
    let engine = Engine::new(&cfg).map_err(|e| e.to_string())?;
    let linker = build_host_linker_for_mask(&engine, None).map_err(|e| e.to_string())?;
    let pinned_keys = if mode == EngineMode::DebugFuel {
        let mut keys: HashSet<[u8; 32]> = crate::wasm::BOOTSTRAP_PASSES
            .iter()
            .map(|(_, bytes)| *blake3::hash(bytes).as_bytes())
            .collect();
        keys.insert(*blake3::hash(crate::wasm::BOOTSTRAP_CLI_WASM).as_bytes());
        keys
    } else {
        HashSet::new()
    };
    Ok(SharedRuntime {
        engine,
        linker,
        masked_linkers: Mutex::new(HashMap::new()),
        pinned_keys,
        pinned_modules: Mutex::new(HashMap::new()),
        modules: Mutex::new(HashMap::new()),
    })
}

pub(crate) fn shared_runtime(mode: EngineMode) -> Result<&'static SharedRuntime, RuntimeError> {
    let cell = match mode {
        EngineMode::DebugFuel => &DEBUG_RUNTIME,
        EngineMode::ReleaseFast => &RELEASE_FAST_RUNTIME,
        EngineMode::ReleaseEpoch => &RELEASE_EPOCH_RUNTIME,
    };
    match cell.get_or_init(|| build_runtime(mode)) {
        Ok(rt) => Ok(rt),
        Err(msg) => Err(RuntimeError::Wasmtime(msg.clone())),
    }
}

fn ensure_epoch_ticker(engine: &Engine) {
    EPOCH_TICKER_STARTED.get_or_init(|| {
        let ticker_engine = engine.clone();
        let _ = std::thread::Builder::new()
            .name("terrane-epoch-ticker".to_owned())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(EPOCH_TICK_MS));
                    ticker_engine.increment_epoch();
                }
            });
    });
}

/// Instantiates `wasm_bytes` in a fresh isolated `Store` using the process-wide compiled-module
/// cache (sharing only immutable `Engine`/`Linker`/`Module`; every run gets a fresh `Store` & `Instance`).
pub(crate) const fn engine_mode(run_cfg: &RunConfig) -> EngineMode {
    if !run_cfg.release {
        EngineMode::DebugFuel
    } else if run_cfg.epoch_deadline_ms.is_some() {
        EngineMode::ReleaseEpoch
    } else {
        EngineMode::ReleaseFast
    }
}

pub(crate) fn prepare_store(
    engine: &Engine,
    mode: EngineMode,
    run_cfg: &RunConfig,
) -> Result<Store<VirtualHost>, RuntimeError> {
    let mut store = Store::new(engine, VirtualHost::new(run_cfg));
    match mode {
        EngineMode::DebugFuel => {
            store
                .set_fuel(run_cfg.fuel_limit.max(1_000_000))
                .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
        }
        EngineMode::ReleaseFast => {}
        EngineMode::ReleaseEpoch => {
            let deadline_ms = run_cfg.epoch_deadline_ms.unwrap_or(5_000);
            ensure_epoch_ticker(engine);
            store.set_epoch_deadline(deadline_ms.div_ceil(EPOCH_TICK_MS).max(1));
        }
    }
    Ok(store)
}

pub(crate) fn instantiate_cached(
    wasm_bytes: &[u8],
    run_cfg: &RunConfig,
) -> Result<(Store<VirtualHost>, Instance), RuntimeError> {
    let mode = engine_mode(run_cfg);
    let rt = shared_runtime(mode)?;
    let key = *blake3::hash(wasm_bytes).as_bytes();
    let is_pinned = rt.pinned_keys.contains(&key);
    let cache_map = if is_pinned {
        &rt.pinned_modules
    } else {
        &rt.modules
    };
    let module = {
        let guard = cache_map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(&key).cloned()
    };
    let module = if let Some(m) = module {
        m
    } else {
        let compiled = Module::new(&rt.engine, wasm_bytes)
            .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
        let mut guard = cache_map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !is_pinned && guard.len() >= MAX_CACHED_MODULES {
            guard.clear();
        }
        guard.insert(key, compiled.clone());
        compiled
    };

    let mut store = prepare_store(&rt.engine, mode, run_cfg)?;

    let instance = if let Some(mask) = run_cfg.allowed_effects_mask {
        verify_module_imports(&module, mask)?;
        let cached_linker = {
            let guard = rt
                .masked_linkers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.get(&mask).cloned()
        };
        let linker = if let Some(l) = cached_linker {
            l
        } else {
            let built = build_host_linker_for_mask(&rt.engine, Some(mask))?;
            let mut guard = rt
                .masked_linkers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.insert(mask, built.clone());
            built
        };
        linker
            .instantiate(&mut store, &module)
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?
    } else {
        rt.linker
            .instantiate(&mut store, &module)
            .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?
    };
    // Reset fuel after instantiation so host-page-dependent `memory.init` (e.g. 16 KB pages on
    // macOS arm64 vs 4 KB CoW pages on Linux x86_64) never skews function execution fuel.
    if mode == EngineMode::DebugFuel {
        store
            .set_fuel(run_cfg.fuel_limit)
            .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
    }
    Ok((store, instance))
}

/// Returns consumed instruction fuel (`0` in release mode where fuel metering is disabled).
pub(crate) fn read_fuel_consumed(
    store: &Store<VirtualHost>,
    run_cfg: &RunConfig,
) -> Result<u64, RuntimeError> {
    if run_cfg.release {
        return Ok(0);
    }
    let remaining = store
        .get_fuel()
        .map_err(|e| RuntimeError::Wasmtime(format!("{e:#}")))?;
    Ok(run_cfg.fuel_limit.saturating_sub(remaining))
}
