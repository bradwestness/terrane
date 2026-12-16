//! Shared-nothing WebAssembly Component Model composition (`compose_components`).
//!
//! Embeds pre-verified standalone `.wasm` Component Plates as nested Components
//! (Section 4), instantiates each provider with completely isolated linear memory and
//! arena state (eliminating diamond-dependency conflicts), wires provider exports and
//! forwarded host capabilities into the consumer Component, and re-exports the
//! consumer's typed WIT surface as a single `wasmparser`-validated Component binary.

use crate::wasm::component_abi::{
    COMPONENT_PREAMBLE, CabType, HostCapSpec, lookup_host_cap_by_wit, to_wit_kebab, write_name,
    write_s32_leb, write_section, write_u32_leb,
};
use crate::wasm::host_config::RuntimeError;
use std::collections::{BTreeMap, BTreeSet};
use wasmparser::{
    ComponentExternalKind, ComponentTypeRef, Parser, Payload, Validator, WasmFeatures,
};

const SEC_COMPONENT: u8 = 4;
const SEC_INSTANCE: u8 = 5;
const SEC_ALIAS: u8 = 6;
const SEC_TYPE: u8 = 7;
const SEC_IMPORT: u8 = 10;
const SEC_EXPORT: u8 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompSort {
    Func,
    Type,
    Instance,
}

impl CompSort {
    const fn byte(self) -> u8 {
        match self {
            Self::Func => 0x01,
            Self::Type => 0x03,
            Self::Instance => 0x05,
        }
    }
}

#[derive(Debug, Clone)]
struct CompImportDesc {
    name: String,
    sort: CompSort,
}

#[derive(Debug, Clone)]
struct CompExportDesc {
    name: String,
    sort: CompSort,
}

#[derive(Debug, Clone)]
struct CompSummary {
    imports: Vec<CompImportDesc>,
    exports: Vec<CompExportDesc>,
}

fn inspect_component(bytes: &[u8]) -> Result<CompSummary, RuntimeError> {
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    validator
        .validate_all(bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("invalid input component: {e}")))?;

    let mut imports = Vec::new();
    let mut exports = Vec::new();
    let mut depth = 0usize;

    for payload in Parser::new(0).parse_all(bytes) {
        let payload = payload.map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
        match payload {
            Payload::Version { encoding, .. } => {
                if depth == 0 && encoding != wasmparser::Encoding::Component {
                    return Err(RuntimeError::Wasmtime(
                        "expected WebAssembly Component binary, got core module".to_owned(),
                    ));
                }
                depth += 1;
            }
            Payload::End(_) => {
                depth = depth.saturating_sub(1);
            }
            Payload::ComponentImportSection(reader) if depth == 1 => {
                for imp in reader {
                    let imp = imp.map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
                    let sort = match imp.ty {
                        ComponentTypeRef::Func(_) => CompSort::Func,
                        ComponentTypeRef::Type(_) => CompSort::Type,
                        ComponentTypeRef::Instance(_) => CompSort::Instance,
                        other => {
                            return Err(RuntimeError::Wasmtime(format!(
                                "unsupported component import '{}' of kind {other:?}",
                                imp.name.name
                            )));
                        }
                    };
                    imports.push(CompImportDesc {
                        name: imp.name.name.to_owned(),
                        sort,
                    });
                }
            }
            Payload::ComponentExportSection(reader) if depth == 1 => {
                for exp in reader {
                    let exp = exp.map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
                    let sort = match exp.kind {
                        ComponentExternalKind::Func => CompSort::Func,
                        ComponentExternalKind::Type => CompSort::Type,
                        ComponentExternalKind::Instance => CompSort::Instance,
                        _ => continue,
                    };
                    exports.push(CompExportDesc {
                        name: exp.name.name.to_owned(),
                        sort,
                    });
                }
            }
            _ => {}
        }
    }

    Ok(CompSummary { imports, exports })
}

struct ComposeBuilder {
    bytes: Vec<u8>,
    comp_count: u32,
    inst_count: u32,
    func_count: u32,
    type_count: u32,
    list_u8_ty: Option<u32>,
}

impl ComposeBuilder {
    fn new() -> Self {
        Self {
            bytes: COMPONENT_PREAMBLE.to_vec(),
            comp_count: 0,
            inst_count: 0,
            func_count: 0,
            type_count: 0,
            list_u8_ty: None,
        }
    }

    fn emit_type(&mut self, body: &[u8]) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.extend_from_slice(body);
        write_section(&mut self.bytes, SEC_TYPE, &sec);
        let id = self.type_count;
        self.type_count += 1;
        id
    }

    fn encode_host_valtype(&mut self, ty: &CabType, out: &mut Vec<u8>) {
        match ty {
            CabType::Bool => out.push(0x7F),
            CabType::S32 => out.push(0x7A),
            CabType::ListU8 => {
                let id = if let Some(id) = self.list_u8_ty {
                    id
                } else {
                    let id = self.emit_type(&[0x70, 0x7D]);
                    self.list_u8_ty = Some(id);
                    id
                };
                write_s32_leb(out, i32::try_from(id).unwrap_or(0));
            }
            _ => out.push(0x78),
        }
    }

    fn emit_host_import(&mut self, spec: &HostCapSpec) -> u32 {
        let mut fbody = vec![0x40];
        write_u32_leb(&mut fbody, u32::try_from(spec.params.len()).unwrap_or(0));
        for (nm, ty) in &spec.params {
            write_name(&mut fbody, nm);
            self.encode_host_valtype(ty, &mut fbody);
        }
        if spec.ret == CabType::Unit {
            fbody.push(0x01);
            fbody.push(0x00);
        } else {
            fbody.push(0x00);
            self.encode_host_valtype(&spec.ret, &mut fbody);
        }
        let fty = self.emit_type(&fbody);

        let mut isec = Vec::new();
        write_u32_leb(&mut isec, 1);
        isec.push(0x00);
        write_name(&mut isec, spec.wit_name);
        isec.push(0x01);
        write_u32_leb(&mut isec, fty);
        write_section(&mut self.bytes, SEC_IMPORT, &isec);
        let id = self.func_count;
        self.func_count += 1;
        id
    }

    fn emit_nested_component(&mut self, comp_bytes: &[u8]) -> u32 {
        write_section(&mut self.bytes, SEC_COMPONENT, comp_bytes);
        let id = self.comp_count;
        self.comp_count += 1;
        id
    }

    fn emit_instantiate(&mut self, comp_idx: u32, args: &[(&str, CompSort, u32)]) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00); // instantiate component
        write_u32_leb(&mut sec, comp_idx);
        write_u32_leb(&mut sec, u32::try_from(args.len()).unwrap_or(0));
        for &(name, sort, idx) in args {
            write_name(&mut sec, name);
            sec.push(sort.byte());
            write_u32_leb(&mut sec, idx);
        }
        write_section(&mut self.bytes, SEC_INSTANCE, &sec);
        let id = self.inst_count;
        self.inst_count += 1;
        id
    }

    fn emit_alias_export(&mut self, sort: CompSort, inst_idx: u32, name: &str) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(sort.byte());
        sec.push(0x00); // component instance export target
        write_u32_leb(&mut sec, inst_idx);
        write_name(&mut sec, name);
        write_section(&mut self.bytes, SEC_ALIAS, &sec);
        match sort {
            CompSort::Func => {
                let id = self.func_count;
                self.func_count += 1;
                id
            }
            CompSort::Type => {
                let id = self.type_count;
                self.type_count += 1;
                id
            }
            CompSort::Instance => {
                let id = self.inst_count;
                self.inst_count += 1;
                id
            }
        }
    }

    fn emit_export(&mut self, name: &str, sort: CompSort, idx: u32) {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        write_name(&mut sec, name);
        sec.push(sort.byte());
        write_u32_leb(&mut sec, idx);
        sec.push(0x00);
        write_section(&mut self.bytes, SEC_EXPORT, &sec);
        // Component Model spec: every export allocates a new index in its sort's index space.
        match sort {
            CompSort::Func => self.func_count += 1,
            CompSort::Type => self.type_count += 1,
            CompSort::Instance => self.inst_count += 1,
        }
    }
}

/// Composes `consumer` with one or more named `providers` (`(alias, component_bytes)`) into a
/// single standalone, `wasmparser`-validated WebAssembly Component binary where every provider
/// runs in its own isolated linear memory (zero diamond-dependency conflicts).
///
/// Import resolution order for `consumer`:
/// 1. Matching provider export (by `<alias>-<export>`, `<alias>/<export>`, exact `<export>`,
///    or `<alias>` for whole-instance imports).
/// 2. Forwarded Terrane WIT host capability import (`io-*`, `clock-now`, `rng-next-i64`,
///    `fs-*`, `http-*`, `db-*`, `net-*`, `async-*`).
pub fn compose_components(
    consumer: &[u8],
    providers: &[(&str, &[u8])],
) -> Result<Vec<u8>, RuntimeError> {
    let consumer_meta = inspect_component(consumer)?;
    let mut provider_metas = Vec::with_capacity(providers.len());
    for &(alias, bytes) in providers {
        provider_metas.push((alias, bytes, inspect_component(bytes)?));
    }

    let forwarded_hosts = collect_forwarded_hosts(&consumer_meta, &provider_metas)?;

    let mut b = ComposeBuilder::new();

    let mut host_fn_idx: BTreeMap<String, u32> = BTreeMap::new();
    for (name, spec) in &forwarded_hosts {
        let idx = b.emit_host_import(spec);
        host_fn_idx.insert(name.clone(), idx);
    }

    let mut prov_comp_ids = Vec::with_capacity(provider_metas.len());
    for (_, bytes, _) in &provider_metas {
        prov_comp_ids.push(b.emit_nested_component(bytes));
    }
    let consumer_comp_id = b.emit_nested_component(consumer);

    let mut resolved_items: BTreeMap<String, (CompSort, u32)> = BTreeMap::new();
    for ((alias, _, meta), comp_id) in provider_metas.iter().zip(prov_comp_ids) {
        let args: Vec<(&str, CompSort, u32)> = meta
            .imports
            .iter()
            .map(|imp| (imp.name.as_str(), CompSort::Func, host_fn_idx[&imp.name]))
            .collect();
        let inst_id = b.emit_instantiate(comp_id, &args);
        let alias_kebab = to_wit_kebab(alias);
        resolved_items.insert((*alias).to_owned(), (CompSort::Instance, inst_id));
        resolved_items.insert(alias_kebab.clone(), (CompSort::Instance, inst_id));
        for exp in &meta.exports {
            let item_id = b.emit_alias_export(exp.sort, inst_id, &exp.name);
            resolved_items.insert(format!("{alias_kebab}-{}", exp.name), (exp.sort, item_id));
            resolved_items.insert(format!("{alias_kebab}/{}", exp.name), (exp.sort, item_id));
            resolved_items
                .entry(exp.name.clone())
                .or_insert((exp.sort, item_id));
        }
    }

    let mut consumer_args: Vec<(&str, CompSort, u32)> =
        Vec::with_capacity(consumer_meta.imports.len());
    for imp in &consumer_meta.imports {
        if let Some(&(sort, idx)) = resolved_items.get(&imp.name) {
            if sort != imp.sort {
                return Err(RuntimeError::Wasmtime(format!(
                    "consumer import '{}' kind mismatch: expected {:?}, provider exported {:?}",
                    imp.name, imp.sort, sort
                )));
            }
            consumer_args.push((imp.name.as_str(), sort, idx));
        } else if let Some(&idx) = host_fn_idx.get(&imp.name) {
            consumer_args.push((imp.name.as_str(), CompSort::Func, idx));
        } else {
            return Err(RuntimeError::Wasmtime(format!(
                "unresolved consumer import '{}'",
                imp.name
            )));
        }
    }
    let consumer_inst = b.emit_instantiate(consumer_comp_id, &consumer_args);

    for exp in &consumer_meta.exports {
        let item_id = b.emit_alias_export(exp.sort, consumer_inst, &exp.name);
        b.emit_export(&exp.name, exp.sort, item_id);
    }

    let mut validator = Validator::new_with_features(WasmFeatures::all());
    validator
        .validate_all(&b.bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("invalid composed component: {e}")))?;
    Ok(b.bytes)
}

fn collect_forwarded_hosts(
    consumer_meta: &CompSummary,
    provider_metas: &[(&str, &[u8], CompSummary)],
) -> Result<BTreeMap<String, HostCapSpec>, RuntimeError> {
    let mut provided_names: BTreeSet<String> = BTreeSet::new();
    for (alias, _, meta) in provider_metas {
        let alias_kebab = to_wit_kebab(alias);
        provided_names.insert((*alias).to_owned());
        provided_names.insert(alias_kebab.clone());
        for exp in &meta.exports {
            provided_names.insert(exp.name.clone());
            provided_names.insert(format!("{alias_kebab}-{}", exp.name));
            provided_names.insert(format!("{alias_kebab}/{}", exp.name));
        }
    }

    let mut forwarded_hosts: BTreeMap<String, HostCapSpec> = BTreeMap::new();
    for (_, _, meta) in provider_metas {
        for imp in &meta.imports {
            if let Some(spec) = lookup_host_cap_by_wit(&imp.name) {
                forwarded_hosts.entry(imp.name.clone()).or_insert(spec);
            } else {
                return Err(RuntimeError::Wasmtime(format!(
                    "provider component has unsupported unresolved import '{}'",
                    imp.name
                )));
            }
        }
    }
    for imp in &consumer_meta.imports {
        if !provided_names.contains(&imp.name) {
            if let Some(spec) = lookup_host_cap_by_wit(&imp.name) {
                forwarded_hosts.entry(imp.name.clone()).or_insert(spec);
            } else {
                return Err(RuntimeError::Wasmtime(format!(
                    "consumer import '{}' not satisfied by any provider or host capability",
                    imp.name
                )));
            }
        }
    }
    Ok(forwarded_hosts)
}
