//! Core WebAssembly Canonical ABI adapter builders (`build_export_adapter_module`,
//! `build_import_shim_module`, and `build_import_fixup_module`) used by `component_emit`.

use crate::wasm::component_abi::{
    CabType, CoreValType, HostCapSpec, MAX_FLAT_PARAMS, MAX_FLAT_RESULTS, write_name,
    write_s32_leb, write_section, write_u32_leb,
};
use crate::wasm::component_lift::build_cabi_lift_wrapper;
use crate::wasm::component_wasm_ops::{
    build_cabi_realloc_body, emit_call, emit_i32_const, emit_i32_load, emit_local_get,
    emit_local_tee, encode_func_body, write_type_section,
};

const WASM_CORE_PREAMBLE: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

/// Description of one exported Terrane function wrapped by the Canonical ABI adapter.
#[derive(Debug, Clone)]
pub struct ExportedFnSpec {
    /// Core export name in the Terrane module (e.g. `"shift_manhattan"`).
    pub core_name: String,
    /// WIT kebab-case export name (e.g. `"shift-manhattan"`).
    pub wit_name: String,
    /// Non-unit parameters `(wit_name, type)`.
    pub params: Vec<(String, CabType)>,
    /// Return type (`CabType::Unit` for void).
    pub ret: CabType,
}

impl ExportedFnSpec {
    /// Flattened Core Wasm signature of the Terrane Core module export.
    #[must_use]
    pub fn core_sig(&self) -> (Vec<CoreValType>, Vec<CoreValType>) {
        let mut p = Vec::new();
        for (_, ty) in &self.params {
            append_terrane_core_types(ty, &mut p);
        }
        let mut r = Vec::new();
        append_terrane_core_types(&self.ret, &mut r);
        (p, r)
    }

    /// Flattened Core Wasm signature of the Canonical ABI `cabi_<name>` lifted wrapper.
    #[must_use]
    pub fn cabi_lift_sig(&self) -> (Vec<CoreValType>, Vec<CoreValType>) {
        let mut flat_p = Vec::new();
        for (_, ty) in &self.params {
            flat_p.extend(ty.layout().flat);
        }
        let params = if flat_p.len() <= MAX_FLAT_PARAMS {
            flat_p
        } else {
            vec![CoreValType::I32]
        };
        let flat_r = self.ret.layout().flat;
        let results = if flat_r.len() <= MAX_FLAT_RESULTS {
            flat_r
        } else {
            vec![CoreValType::I32]
        };
        (params, results)
    }

    /// Returns `true` iff `canon lift` for this export requires `(memory ...)` / `(realloc ...)`.
    #[must_use]
    pub fn lift_needs_memory(&self) -> bool {
        let flat_p: usize = self.params.iter().map(|(_, t)| t.layout().flat.len()).sum();
        let flat_r = self.ret.layout().flat.len();
        flat_p > MAX_FLAT_PARAMS
            || flat_r > MAX_FLAT_RESULTS
            || self.params.iter().any(|(_, t)| t.uses_memory())
            || self.ret.uses_memory()
    }
}

fn append_terrane_core_types(ty: &CabType, out: &mut Vec<CoreValType>) {
    match ty {
        CabType::Unit => {}
        CabType::Bool | CabType::S32 => out.push(CoreValType::I32),
        CabType::S64 | CabType::ListU8 | CabType::ListS64 | CabType::Enum { .. } => {
            out.push(CoreValType::I64);
        }
        CabType::Record {
            is_value_struct: true,
            fields,
            ..
        } => {
            for (_, fty) in fields {
                append_terrane_core_types(fty, out);
            }
        }
        CabType::Record {
            is_value_struct: false,
            ..
        }
        | CabType::Variant { .. } => out.push(CoreValType::I64),
    }
}

/// Core Wasm signature of a Terrane `env::<op>` host capability import.
#[must_use]
pub fn host_core_sig(spec: &HostCapSpec) -> (Vec<CoreValType>, Vec<CoreValType>) {
    let mut p = Vec::new();
    for (_, ty) in &spec.params {
        append_terrane_core_types(ty, &mut p);
    }
    let mut r = Vec::new();
    append_terrane_core_types(&spec.ret, &mut r);
    (p, r)
}

/// Core Wasm signature of a `canon lower`-ed host capability import.
#[must_use]
pub fn host_lowered_sig(spec: &HostCapSpec) -> (Vec<CoreValType>, Vec<CoreValType>) {
    let mut p = Vec::new();
    for (_, ty) in &spec.params {
        p.extend(ty.layout().flat);
    }
    let flat_r = spec.ret.layout().flat;
    if flat_r.len() <= MAX_FLAT_RESULTS {
        (p, flat_r)
    } else {
        p.push(CoreValType::I32);
        (p, Vec::new())
    }
}

/// Builds the tiny trampoline Core Module exporting `__shim_table` and forwarding functions
/// for memory-using host imports so `User` can be instantiated before `canon lower`.
#[must_use]
pub fn build_import_shim_module(mem_imports: &[HostCapSpec]) -> Vec<u8> {
    let mut wasm = WASM_CORE_PREAMBLE.to_vec();
    let sigs: Vec<_> = mem_imports.iter().map(host_core_sig).collect();
    write_type_section(&mut wasm, &sigs);

    let n = u32::try_from(mem_imports.len()).unwrap_or(0);
    let mut fsec = Vec::new();
    write_u32_leb(&mut fsec, n);
    for i in 0..n {
        write_u32_leb(&mut fsec, i);
    }
    write_section(&mut wasm, 3, &fsec);

    let mut tsec = Vec::new();
    write_u32_leb(&mut tsec, 1);
    tsec.push(0x70);
    tsec.push(0x01);
    write_u32_leb(&mut tsec, n);
    write_u32_leb(&mut tsec, n);
    write_section(&mut wasm, 4, &tsec);

    let mut esec = Vec::new();
    write_u32_leb(&mut esec, n + 1);
    write_name(&mut esec, "__shim_table");
    esec.push(0x01);
    write_u32_leb(&mut esec, 0);
    for (idx, spec) in mem_imports.iter().enumerate() {
        write_name(&mut esec, spec.core_name);
        esec.push(0x00);
        write_u32_leb(&mut esec, u32::try_from(idx).unwrap_or(0));
    }
    write_section(&mut wasm, 7, &esec);

    let mut csec = Vec::new();
    write_u32_leb(&mut csec, n);
    for (idx, (params, _)) in sigs.iter().enumerate() {
        let mut code = Vec::new();
        for p in 0..params.len() {
            emit_local_get(&mut code, u32::try_from(p).unwrap_or(0));
        }
        emit_i32_const(&mut code, i32::try_from(idx).unwrap_or(0));
        code.push(0x11);
        write_u32_leb(&mut code, u32::try_from(idx).unwrap_or(0));
        write_u32_leb(&mut code, 0);
        csec.extend_from_slice(&encode_func_body(&[], &code));
    }
    write_section(&mut wasm, 10, &csec);
    wasm
}

/// Builds the tiny fixup Core Module that populates `__shim_table` with wrappers bridging
/// Terrane packed `i64` `(ptr<<32)|len` handles to `canon lower`ed `(ptr, len) + retptr` imports.
#[must_use]
pub fn build_import_fixup_module(mem_imports: &[HostCapSpec]) -> Vec<u8> {
    let mut wasm = WASM_CORE_PREAMBLE.to_vec();
    let n = u32::try_from(mem_imports.len()).unwrap_or(0);
    let mut sigs = vec![(vec![CoreValType::I32; 4], vec![CoreValType::I32])];
    for spec in mem_imports {
        sigs.push(host_lowered_sig(spec));
    }
    for spec in mem_imports {
        sigs.push(host_core_sig(spec));
    }
    write_type_section(&mut wasm, &sigs);

    let mut isec = Vec::new();
    write_u32_leb(&mut isec, 3 + n);
    write_name(&mut isec, "shim");
    write_name(&mut isec, "__shim_table");
    isec.push(0x01);
    isec.push(0x70);
    isec.push(0x00);
    write_u32_leb(&mut isec, n);
    write_name(&mut isec, "mem");
    write_name(&mut isec, "memory");
    isec.push(0x02);
    isec.push(0x00);
    write_u32_leb(&mut isec, 1);
    write_name(&mut isec, "realloc");
    write_name(&mut isec, "cabi_realloc");
    isec.push(0x00);
    write_u32_leb(&mut isec, 0);
    for (i, spec) in mem_imports.iter().enumerate() {
        write_name(&mut isec, "lower");
        write_name(&mut isec, spec.wit_name);
        isec.push(0x00);
        write_u32_leb(&mut isec, 1 + u32::try_from(i).unwrap_or(0));
    }
    write_section(&mut wasm, 2, &isec);

    let mut fsec = Vec::new();
    write_u32_leb(&mut fsec, n);
    for i in 0..n {
        write_u32_leb(&mut fsec, 1 + n + i);
    }
    write_section(&mut wasm, 3, &fsec);

    let mut elem = Vec::new();
    write_u32_leb(&mut elem, 1);
    elem.push(0x00);
    emit_i32_const(&mut elem, 0);
    elem.push(0x0B);
    write_u32_leb(&mut elem, n);
    for i in 0..n {
        write_u32_leb(&mut elem, 1 + n + i);
    }
    write_section(&mut wasm, 9, &elem);

    let mut csec = Vec::new();
    write_u32_leb(&mut csec, n);
    for (i, spec) in mem_imports.iter().enumerate() {
        let lower_fn = 1 + u32::try_from(i).unwrap_or(0);
        csec.extend_from_slice(&encode_fixup_wrapper_body(spec, lower_fn));
    }
    write_section(&mut wasm, 10, &csec);
    wasm
}

fn encode_fixup_wrapper_body(spec: &HostCapSpec, lower_fn: u32) -> Vec<u8> {
    let mut code = Vec::new();
    let needs_retptr = spec.ret == CabType::ListU8;
    let retptr_local = u32::try_from(spec.params.len()).unwrap_or(0);
    let locals = if needs_retptr {
        vec![(1u32, CoreValType::I32)]
    } else {
        Vec::new()
    };
    for (p_idx, (_, pty)) in spec.params.iter().enumerate() {
        let p = u32::try_from(p_idx).unwrap_or(0);
        if *pty == CabType::ListU8 {
            emit_local_get(&mut code, p);
            code.push(0x42);
            write_s32_leb(&mut code, 32);
            code.push(0x88);
            code.push(0xA7);
            emit_local_get(&mut code, p);
            code.push(0xA7);
        } else {
            emit_local_get(&mut code, p);
        }
    }
    if needs_retptr {
        emit_i32_const(&mut code, 0);
        emit_i32_const(&mut code, 0);
        emit_i32_const(&mut code, 4);
        emit_i32_const(&mut code, 8);
        emit_call(&mut code, 0);
        emit_local_tee(&mut code, retptr_local);
    }
    emit_call(&mut code, lower_fn);
    if needs_retptr {
        emit_local_get(&mut code, retptr_local);
        emit_i32_load(&mut code, 2, 0);
        code.push(0xAD);
        code.push(0x42);
        write_s32_leb(&mut code, 32);
        code.push(0x86);
        emit_local_get(&mut code, retptr_local);
        emit_i32_load(&mut code, 2, 4);
        code.push(0xAD);
        code.push(0x84);
    }
    encode_func_body(&locals, &code)
}

/// Builds the Canonical ABI export adapter Core Module exporting `memory`, `cabi_realloc`,
/// and `cabi_<fn>` wrappers for every exported function in `exports`.
#[must_use]
pub fn build_export_adapter_module(
    exports: &[ExportedFnSpec],
    has_user_memory: bool,
    has_user_heap: bool,
) -> Vec<u8> {
    let mut wasm = WASM_CORE_PREAMBLE.to_vec();
    let n = u32::try_from(exports.len()).unwrap_or(0);

    let mut sigs = Vec::with_capacity(exports.len() * 2 + 1);
    for ex in exports {
        sigs.push(ex.core_sig());
    }
    sigs.push((vec![CoreValType::I32; 4], vec![CoreValType::I32]));
    for ex in exports {
        sigs.push(ex.cabi_lift_sig());
    }
    write_type_section(&mut wasm, &sigs);

    let mut isec = Vec::new();
    let imp_cnt = n + u32::from(has_user_memory) + u32::from(has_user_heap);
    write_u32_leb(&mut isec, imp_cnt);
    if has_user_memory {
        write_name(&mut isec, "u");
        write_name(&mut isec, "memory");
        isec.push(0x02);
        isec.push(0x00);
        write_u32_leb(&mut isec, 1);
    }
    if has_user_heap {
        write_name(&mut isec, "u");
        write_name(&mut isec, "__terrane_heap_ptr");
        isec.push(0x03);
        isec.push(0x7F);
        isec.push(0x01);
    }
    for (i, ex) in exports.iter().enumerate() {
        write_name(&mut isec, "u");
        write_name(&mut isec, &ex.core_name);
        isec.push(0x00);
        write_u32_leb(&mut isec, u32::try_from(i).unwrap_or(0));
    }
    write_section(&mut wasm, 2, &isec);

    let mut fsec = Vec::new();
    write_u32_leb(&mut fsec, 1 + n);
    write_u32_leb(&mut fsec, n);
    for i in 0..n {
        write_u32_leb(&mut fsec, n + 1 + i);
    }
    write_section(&mut wasm, 3, &fsec);

    if !has_user_memory {
        let mut msec = Vec::new();
        write_u32_leb(&mut msec, 1);
        msec.push(0x00);
        write_u32_leb(&mut msec, 1);
        write_section(&mut wasm, 5, &msec);
    }
    if !has_user_heap {
        let mut gsec = Vec::new();
        write_u32_leb(&mut gsec, 1);
        gsec.push(0x7F);
        gsec.push(0x01);
        emit_i32_const(&mut gsec, 1024);
        gsec.push(0x0B);
        write_section(&mut wasm, 6, &gsec);
    }

    let mut esec = Vec::new();
    write_u32_leb(&mut esec, 2 + n);
    write_name(&mut esec, "memory");
    esec.push(0x02);
    write_u32_leb(&mut esec, 0);
    write_name(&mut esec, "cabi_realloc");
    esec.push(0x00);
    write_u32_leb(&mut esec, n);
    for (i, ex) in exports.iter().enumerate() {
        write_name(&mut esec, &format!("cabi_{}", ex.core_name));
        esec.push(0x00);
        write_u32_leb(&mut esec, n + 1 + u32::try_from(i).unwrap_or(0));
    }
    write_section(&mut wasm, 7, &esec);

    let mut csec = Vec::new();
    write_u32_leb(&mut csec, 1 + n);
    csec.extend_from_slice(&build_cabi_realloc_body());
    for (i, ex) in exports.iter().enumerate() {
        csec.extend_from_slice(&build_cabi_lift_wrapper(
            ex,
            u32::try_from(i).unwrap_or(0),
            n,
        ));
    }
    write_section(&mut wasm, 10, &csec);
    wasm
}
