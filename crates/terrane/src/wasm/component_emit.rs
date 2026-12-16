//! WebAssembly Component Model binary emitter (`\0asm\x0d\x00\x01\x00`) wrapping any
//! verified Terrane Core Wasm module into a standards-compliant, `wasmparser`-validated
//! Component with Canonical ABI lifting/lowering and typed WIT capability imports.

use crate::ir::{Module as IrModule, Type};
use crate::wasm::component_abi::{
    CabType, CabTypeResolver, HostCapSpec, MAX_FLAT_PARAMS, lookup_host_cap_by_core, to_wit_kebab,
};
use crate::wasm::component_adapter::{
    ExportedFnSpec, build_export_adapter_module, build_import_fixup_module,
    build_import_shim_module,
};
use crate::wasm::component_builder::CompBuilder;
use crate::wasm::host_config::RuntimeError;
use std::collections::{BTreeMap, BTreeSet};
use wasmparser::{ExternalKind, Parser, Payload, Validator, WasmFeatures};

struct CoreSummary {
    has_memory: bool,
    has_heap: bool,
    exported_fns: BTreeSet<String>,
    scalar_host_imports: Vec<HostCapSpec>,
    mem_host_imports: Vec<HostCapSpec>,
}

fn inspect_core_wasm(core_wasm: &[u8]) -> Result<CoreSummary, RuntimeError> {
    let mut has_memory = false;
    let mut has_heap = false;
    let mut exported_fns = BTreeSet::new();
    let mut scalar_host_imports = Vec::new();
    let mut mem_host_imports = Vec::new();

    for payload in Parser::new(0).parse_all(core_wasm) {
        let payload = payload.map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
        match payload {
            Payload::ImportSection(reader) => {
                for imp in reader.into_imports() {
                    let imp = imp.map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
                    if imp.module != "env" {
                        return Err(RuntimeError::Wasmtime(format!(
                            "unsupported core import '{}::{}' in Component emitter",
                            imp.module, imp.name
                        )));
                    }
                    let Some(spec) = lookup_host_cap_by_core(imp.name) else {
                        return Err(RuntimeError::Wasmtime(format!(
                            "unknown Terrane host import 'env::{}' in Component emitter",
                            imp.name
                        )));
                    };
                    if spec.needs_memory() {
                        mem_host_imports.push(spec);
                    } else {
                        scalar_host_imports.push(spec);
                    }
                }
            }
            Payload::ExportSection(reader) => {
                for exp in reader {
                    let exp = exp.map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
                    match exp.kind {
                        ExternalKind::Memory if exp.name == "memory" => has_memory = true,
                        ExternalKind::Global if exp.name == "__terrane_heap_ptr" => {
                            has_heap = true;
                        }
                        ExternalKind::Func => {
                            exported_fns.insert(exp.name.to_owned());
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    Ok(CoreSummary {
        has_memory,
        has_heap,
        exported_fns,
        scalar_host_imports,
        mem_host_imports,
    })
}

fn collect_exported_specs(
    module_ir: &IrModule,
    summary: &CoreSummary,
) -> Result<(Vec<ExportedFnSpec>, BTreeSet<String>), RuntimeError> {
    let resolver = CabTypeResolver::new(module_ir);
    let mut exports = Vec::new();
    let mut reserved_names = BTreeSet::new();
    for f in &module_ir.functions {
        if !summary.exported_fns.contains(&f.name) {
            continue;
        }
        let mut params = Vec::new();
        for p in &f.params {
            if p.ty == Type::Unit {
                continue;
            }
            let cty = resolver.resolve(&p.ty).map_err(RuntimeError::Wasmtime)?;
            params.push((to_wit_kebab(&p.name), cty));
        }
        let ret = resolver.resolve(&f.ret).map_err(RuntimeError::Wasmtime)?;
        let wit_name = to_wit_kebab(&f.name);
        reserved_names.insert(wit_name.clone());
        exports.push(ExportedFnSpec {
            core_name: f.name.clone(),
            wit_name,
            params,
            ret,
        });
    }
    for h in summary
        .scalar_host_imports
        .iter()
        .chain(summary.mem_host_imports.iter())
    {
        reserved_names.insert(h.wit_name.to_owned());
    }
    Ok((exports, reserved_names))
}

fn wire_mem_import_fixup(
    b: &mut CompBuilder,
    summary: &CoreSummary,
    host_comp_fns: &BTreeMap<&str, u32>,
    fix_mod: u32,
    tbl_idx: u32,
    adapter_mem: u32,
    adapter_realloc: u32,
) {
    let mut lower_bag_items: Vec<(&str, u8, u32)> = Vec::new();
    for h in &summary.mem_host_imports {
        let cfn = host_comp_fns[h.core_name];
        let realloc_opt = if h.ret.uses_memory() {
            Some(adapter_realloc)
        } else {
            None
        };
        let lowered = b.emit_canon_lower(cfn, Some(adapter_mem), realloc_opt);
        lower_bag_items.push((h.wit_name, 0x00, lowered));
    }
    let shim_bag = b.emit_core_inline_instance(&[("__shim_table", 0x01, tbl_idx)]);
    let mem_bag = b.emit_core_inline_instance(&[("memory", 0x02, adapter_mem)]);
    let realloc_bag = b.emit_core_inline_instance(&[("cabi_realloc", 0x00, adapter_realloc)]);
    let lower_bag = b.emit_core_inline_instance(&lower_bag_items);
    let _fix_inst = b.emit_core_instantiate(
        fix_mod,
        &[
            ("shim", shim_bag),
            ("mem", mem_bag),
            ("realloc", realloc_bag),
            ("lower", lower_bag),
        ],
    );
}

fn lift_and_export_all(
    b: &mut CompBuilder,
    exports: &[ExportedFnSpec],
    cabi_fns: Vec<u32>,
    adapter_mem: u32,
    adapter_realloc: u32,
) {
    for (ex, core_cabi_fn) in exports.iter().zip(cabi_fns) {
        let fty = b.emit_func_type(&ex.params, &ex.ret);
        let mem_opt = if ex.lift_needs_memory() {
            Some(adapter_mem)
        } else {
            None
        };
        let flat_p: usize = ex.params.iter().map(|(_, t)| t.layout().flat.len()).sum();
        let params_need_realloc =
            flat_p > MAX_FLAT_PARAMS || ex.params.iter().any(|(_, t)| t.uses_memory());
        let realloc_opt = if params_need_realloc {
            Some(adapter_realloc)
        } else {
            None
        };
        let lifted = b.emit_canon_lift(core_cabi_fn, fty, mem_opt, realloc_opt);
        b.emit_export_func(&ex.wit_name, lifted);
    }
}

/// Wraps a validated Terrane Core Wasm binary (`core_wasm`) and its `module_ir` into a
/// standards-compliant, `wasmparser`-validated WebAssembly Component Model binary
/// (`\0asm\x0d\x00\x01\x00`).
pub fn emit_component(core_wasm: &[u8], module_ir: &IrModule) -> Result<Vec<u8>, RuntimeError> {
    let summary = inspect_core_wasm(core_wasm)?;
    let (exports, reserved_names) = collect_exported_specs(module_ir, &summary)?;
    let mut b = CompBuilder::new(reserved_names);

    let mut host_comp_fns: BTreeMap<&str, u32> = BTreeMap::new();
    for h in summary
        .scalar_host_imports
        .iter()
        .chain(summary.mem_host_imports.iter())
    {
        let p: Vec<(String, CabType)> = h
            .params
            .iter()
            .map(|(nm, ty)| ((*nm).to_owned(), ty.clone()))
            .collect();
        let fty = b.emit_func_type(&p, &h.ret);
        let cfn = b.emit_import_func(h.wit_name, fty);
        host_comp_fns.insert(h.core_name, cfn);
    }

    let user_mod = b.emit_core_module(core_wasm);
    let adapter_wasm = build_export_adapter_module(&exports, summary.has_memory, summary.has_heap);
    let adapter_mod = b.emit_core_module(&adapter_wasm);
    let shim_fixup = if summary.mem_host_imports.is_empty() {
        None
    } else {
        let shim_mod = b.emit_core_module(&build_import_shim_module(&summary.mem_host_imports));
        let fix_mod = b.emit_core_module(&build_import_fixup_module(&summary.mem_host_imports));
        Some((shim_mod, fix_mod))
    };

    let mut env_exports: Vec<(&str, u8, u32)> = Vec::new();
    for h in &summary.scalar_host_imports {
        let core_fn = b.emit_canon_lower(host_comp_fns[h.core_name], None, None);
        env_exports.push((h.core_name, 0x00, core_fn));
    }
    let shim_table = if let Some((shim_mod, _)) = shim_fixup {
        let shim_inst = b.emit_core_instantiate(shim_mod, &[]);
        let tbl = b.emit_alias_core_export(0x01, shim_inst, "__shim_table");
        for h in &summary.mem_host_imports {
            let fn_idx = b.emit_alias_core_export(0x00, shim_inst, h.core_name);
            env_exports.push((h.core_name, 0x00, fn_idx));
        }
        Some(tbl)
    } else {
        None
    };

    let user_inst = if env_exports.is_empty() {
        b.emit_core_instantiate(user_mod, &[])
    } else {
        let env_bag = b.emit_core_inline_instance(&env_exports);
        b.emit_core_instantiate(user_mod, &[("env", env_bag)])
    };

    let mut u_exports: Vec<(String, u8, u32)> = Vec::new();
    if summary.has_memory {
        let m = b.emit_alias_core_export(0x02, user_inst, "memory");
        u_exports.push(("memory".to_owned(), 0x02, m));
    }
    if summary.has_heap {
        let g = b.emit_alias_core_export(0x03, user_inst, "__terrane_heap_ptr");
        u_exports.push(("__terrane_heap_ptr".to_owned(), 0x03, g));
    }
    for ex in &exports {
        let f = b.emit_alias_core_export(0x00, user_inst, &ex.core_name);
        u_exports.push((ex.core_name.clone(), 0x00, f));
    }

    let adapter_inst = if u_exports.is_empty() {
        b.emit_core_instantiate(adapter_mod, &[])
    } else {
        let refs: Vec<(&str, u8, u32)> = u_exports
            .iter()
            .map(|(n, k, i)| (n.as_str(), *k, *i))
            .collect();
        let u_bag = b.emit_core_inline_instance(&refs);
        b.emit_core_instantiate(adapter_mod, &[("u", u_bag)])
    };
    let adapter_mem = b.emit_alias_core_export(0x02, adapter_inst, "memory");
    let adapter_realloc = b.emit_alias_core_export(0x00, adapter_inst, "cabi_realloc");
    let cabi_fns: Vec<u32> = exports
        .iter()
        .map(|ex| b.emit_alias_core_export(0x00, adapter_inst, &format!("cabi_{}", ex.core_name)))
        .collect();

    if let (Some((_, fix_mod)), Some(tbl_idx)) = (shim_fixup, shim_table) {
        wire_mem_import_fixup(
            &mut b,
            &summary,
            &host_comp_fns,
            fix_mod,
            tbl_idx,
            adapter_mem,
            adapter_realloc,
        );
    }
    lift_and_export_all(&mut b, &exports, cabi_fns, adapter_mem, adapter_realloc);

    let mut validator = Validator::new_with_features(WasmFeatures::all());
    validator
        .validate_all(&b.bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("invalid component binary: {e}")))?;
    Ok(b.bytes)
}
