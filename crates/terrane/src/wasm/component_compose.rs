//! Shared-nothing WebAssembly Component Model composition bridge backed by self-hosted
//! `cli/component/compose` inside `plates/cli/.trn/bootstrap/cli.wasm`.

use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::tlv::TlvWriter;
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, run_wasm_with_bytes};
use wasmparser::{Validator, WasmFeatures};

fn validate_component(bytes: &[u8], label: &str) -> Result<(), RuntimeError> {
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    validator
        .validate_all(bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("{label}: {e}")))?;
    Ok(())
}

/// Composes `consumer` with one or more named `providers` (`(alias, component_bytes)`) into a
/// single standalone, `wasmparser`-validated WebAssembly Component binary where every provider
/// runs in its own isolated linear memory (zero diamond-dependency conflicts).
pub fn compose_components(
    consumer: &[u8],
    providers: &[(&str, &[u8])],
) -> Result<Vec<u8>, RuntimeError> {
    validate_component(consumer, "invalid input component")?;
    let mut cap = 8 + consumer.len();
    for &(alias, bytes) in providers {
        validate_component(bytes, "invalid input component")?;
        cap += 8 + alias.len() + bytes.len();
    }
    let mut w = TlvWriter::with_capacity(cap);
    w.push_u32_bytes(consumer);
    w.push_u32(providers.len());
    for &(alias, bytes) in providers {
        w.push_u32_str(alias);
        w.push_u32_bytes(bytes);
    }
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "component_compose",
        &w.into_vec(),
        &[],
        OutputKind::Bytes,
        &cfg,
    )?;
    let out = run.output_bytes.unwrap_or_default();
    let composed = match out.first().copied() {
        Some(0) => out[1..].to_vec(),
        Some(_) => {
            return Err(RuntimeError::Wasmtime(
                String::from_utf8_lossy(&out[1..]).into_owned(),
            ));
        }
        None => {
            return Err(RuntimeError::Wasmtime(
                "cli.wasm::component_compose returned empty response".to_owned(),
            ));
        }
    };
    validate_component(&composed, "invalid composed component")?;
    Ok(composed)
}
