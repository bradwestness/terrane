//! Self-hosted `cli.wasm::resolve_plate` Wasm bridge and TLV plan decoder.
//!
//! Executes Plate directory & standalone root discovery, recursive `## Includes` cycle detection,
//! ancestor `_plate.trn.v.md` policy ceiling composition, capability enforcement, executable
//! `## Entrypoint` resolution, canonical IR formatting, and `terrane-plate-v1` BLAKE3 Merkle
//! hashing strictly inside `plates/cli/.trn/bootstrap/cli.wasm` under a read-only
//! capability-confined filesystem root.

use crate::spec::ast::{Budget, CapabilityPolicy};
use crate::spec::markdown::is_valid_namespace;
use crate::spec::plate::{PlateEntrypoint, PlateSummary, allowed_effects_summary};
use crate::spec::policy::mask_to_effects;
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, SmtMode, WasmArg, run_wasm_args};
use std::path::Path;

/// Lightweight per-member metadata returned by self-hosted `cli.wasm::resolve_plate`
/// without hydrating Rust `Spec`/`Module` ASTs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlateMemberMetadata {
    /// Canonical module namespace.
    pub namespace: String,
    /// Relative `.trn.v.md` spec path under `plates_root`.
    pub spec_rel: String,
    /// Relative `.trn` module path under `plates_root`.
    pub module_rel: String,
    /// BLAKE3 hex hash of spec bytes.
    pub spec_hash: String,
    /// BLAKE3 hex hash of canonical IR bytes.
    pub module_hash: String,
    /// Number of functions declared in the module.
    pub fn_count: usize,
    /// Effective composed capability policy.
    pub capabilities: CapabilityPolicy,
    /// Effective composed budget ceiling.
    pub budget: Budget,
}

/// Lightweight resolved Plate plan returned directly by `cli.wasm::resolve_plate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPlatePlan {
    /// Plate namespace.
    pub name: String,
    /// Whether this plate lives directly at `plates_root` (standalone root plate).
    pub is_root: bool,
    /// Whether `_plate.trn.v.md` exists.
    pub has_manifest: bool,
    /// Effective capability ceiling of the plate.
    pub capabilities: CapabilityPolicy,
    /// Optional resource budget ceiling declared in `_plate.trn.v.md`.
    pub budget: Budget,
    /// Direct sub-plates bundled by this plate.
    pub includes: Vec<String>,
    /// Resolved executable entrypoint.
    pub entrypoint: Option<PlateEntrypoint>,
    /// Sorted member metadata.
    pub members: Vec<PlateMemberMetadata>,
    /// Deterministic `terrane-plate-v1` BLAKE3 Merkle hash.
    pub merkle_hash: String,
}

impl ResolvedPlatePlan {
    /// Builds a compact JSON-friendly [`PlateSummary`] directly from the self-hosted plan.
    #[must_use]
    pub fn summary(&self) -> PlateSummary {
        PlateSummary {
            name: self.name.clone(),
            merkle_hash: self.merkle_hash.clone(),
            includes: self.includes.clone(),
            entrypoint: self.entrypoint.as_ref().map(ToString::to_string),
            members: self.members.iter().map(|m| m.namespace.clone()).collect(),
            allowed_effects: allowed_effects_summary(&self.capabilities),
        }
    }
}

/// Resolves a Plate directly via self-hosted `cli.wasm::resolve_plate` under a read-only
/// capability-confined filesystem rooted at `plates_root`, without hydrating Rust ASTs.
pub fn inspect_plate(plate_name: &str, plates_root: &Path) -> Result<ResolvedPlatePlan, String> {
    if plate_name.len() > 256 || !is_valid_namespace(plate_name) {
        return Err(format!("invalid plate namespace '{plate_name}'"));
    }
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        fs_host_root: Some(plates_root.to_path_buf()),
        fs_read_only: true,
        fs_max_file_bytes: 4 * 1024 * 1024,
        ..RunConfig::default()
    };
    let run = run_wasm_args(
        BOOTSTRAP_CLI_WASM,
        "resolve_plate",
        &[WasmArg::Bytes(plate_name.as_bytes())],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("self-hosted cli.wasm::resolve_plate failed: {e}"))?;

    let raw = run
        .output_bytes
        .ok_or_else(|| "cli.wasm::resolve_plate returned no bytes".to_owned())?;
    decode_plate_plan(&raw)
}

fn unpack_policy_and_budget(
    cap_flags: i64,
    max_wasm: i64,
    max_arena: i64,
    max_fuel: i64,
) -> (CapabilityPolicy, Budget) {
    let bits = u64::from_ne_bytes(cap_flags.to_ne_bytes());
    let has_allowlist = (bits & 1) != 0;
    let allow_mask = ((bits >> 1) & 0xFFFF) as u16;
    let deny_mask = ((bits >> 17) & 0xFFFF) as u16;
    let smt_mode_explicit = ((bits >> 35) & 1) != 0;
    let smt_mode = smt_mode_explicit.then(|| SmtMode::from_bits(bits >> 33));
    let capabilities = CapabilityPolicy {
        has_allowlist,
        allow: mask_to_effects(allow_mask),
        deny: mask_to_effects(deny_mask),
    };
    let budget = Budget {
        max_wasm_bytes: usize::try_from(max_wasm).ok(),
        max_arena_bytes: u32::try_from(max_arena).ok(),
        max_fuel: u64::try_from(max_fuel).ok(),
        smt_mode,
    };
    (capabilities, budget)
}

struct TlvCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> TlvCursor<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        let &b = self
            .data
            .get(self.pos)
            .ok_or_else(|| "truncated plate TLV (u8)".to_owned())?;
        self.pos += 1;
        Ok(b)
    }

    fn read_u32(&mut self) -> Result<usize, String> {
        let end = self.pos + 4;
        let bytes = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| "truncated plate TLV (u32)".to_owned())?;
        self.pos = end;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }

    fn read_i64(&mut self) -> Result<i64, String> {
        let end = self.pos + 8;
        let bytes = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| "truncated plate TLV (i64)".to_owned())?;
        self.pos = end;
        Ok(i64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    fn read_str(&mut self) -> Result<String, String> {
        let len = self.read_u32()?;
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| "plate TLV string length overflow".to_owned())?;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| "truncated plate TLV (str)".to_owned())?;
        self.pos = end;
        Ok(String::from_utf8_lossy(slice).into_owned())
    }
}

fn decode_plate_plan(raw: &[u8]) -> Result<ResolvedPlatePlan, String> {
    let (&status, payload) = raw
        .split_first()
        .ok_or_else(|| "cli.wasm::resolve_plate returned empty buffer".to_owned())?;
    if status != 0 {
        return Err(String::from_utf8_lossy(payload).into_owned());
    }
    let mut cur = TlvCursor::new(payload);
    let name = cur.read_str()?;
    let is_root = cur.read_u8()? != 0;
    let has_manifest = cur.read_u8()? != 0;
    let (capabilities, budget) = unpack_policy_and_budget(
        cur.read_i64()?,
        cur.read_i64()?,
        cur.read_i64()?,
        cur.read_i64()?,
    );
    let merkle_hash = cur.read_str()?;
    let entrypoint = if cur.read_u8()? != 0 {
        let module = cur.read_str()?;
        let function = cur.read_str()?;
        Some(PlateEntrypoint { module, function })
    } else {
        None
    };

    let inc_cnt = cur.read_u32()?;
    let mut includes = Vec::with_capacity(inc_cnt);
    for _ in 0..inc_cnt {
        includes.push(cur.read_str()?);
    }

    let mem_cnt = cur.read_u32()?;
    let mut members = Vec::with_capacity(mem_cnt);
    for _ in 0..mem_cnt {
        let namespace = cur.read_str()?;
        let spec_rel = cur.read_str()?;
        let module_rel = cur.read_str()?;
        let spec_hash = cur.read_str()?;
        let module_hash = cur.read_str()?;
        let fn_count = cur.read_u32()?;
        let (m_caps, m_budget) = unpack_policy_and_budget(
            cur.read_i64()?,
            cur.read_i64()?,
            cur.read_i64()?,
            cur.read_i64()?,
        );
        members.push(PlateMemberMetadata {
            namespace,
            spec_rel,
            module_rel,
            spec_hash,
            module_hash,
            fn_count,
            capabilities: m_caps,
            budget: m_budget,
        });
    }

    Ok(ResolvedPlatePlan {
        name,
        is_root,
        has_manifest,
        capabilities,
        budget,
        includes,
        entrypoint,
        members,
        merkle_hash,
    })
}
