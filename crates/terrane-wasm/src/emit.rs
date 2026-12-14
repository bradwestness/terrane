//! Module-level WebAssembly section layout, least-privilege imports, and `wasmparser` validation.

use crate::fn_emit::emit_function;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{Expr, HostOp, Module, Stmt, Type};
use thiserror::Error;
use wasm_encoder::{
    CodeSection, ConstExpr, DataSection, EntityType, ExportKind, ExportSection, FunctionSection,
    GlobalSection, GlobalType, ImportSection, MemorySection, MemoryType, Module as WasmModule,
    TypeSection, ValType,
};

/// Errors encountered during WebAssembly emission or validation.
#[derive(Debug, Error)]
pub enum EmitError {
    /// Function contains an unresolved typed hole.
    #[error("cannot emit Wasm for function '{function}' containing unresolved hole '?{hole}'")]
    UnresolvedHole {
        /// Function name.
        function: String,
        /// Hole name.
        hole: String,
    },
    /// Unknown symbol referenced during lowering.
    #[error("unknown symbol '{name}' in function '{function}'")]
    UnknownSymbol {
        /// Function name.
        function: String,
        /// Missing local or callee name.
        name: String,
    },
    /// Emitted bytes failed `wasmparser` validation (internal compiler bug).
    #[error("emitted WebAssembly failed validation: {0}")]
    ValidationFailed(String),
}

pub(crate) struct ModuleEmitCtx {
    pub(crate) host_indices: BTreeMap<HostOp, u32>,
    pub(crate) fn_indices: BTreeMap<String, u32>,
    pub(crate) fn_types: BTreeMap<String, Type>,
    pub(crate) structs: BTreeMap<String, Vec<(String, Type)>>,
    pub(crate) string_handles: BTreeMap<String, i64>,
}

pub(crate) const fn val_type(ty: &Type) -> Option<ValType> {
    match ty {
        Type::I32 | Type::Bool => Some(ValType::I32),
        Type::I64 | Type::Buf | Type::Bytes | Type::Struct(_) => Some(ValType::I64),
        Type::F64 => Some(ValType::F64),
        Type::Unit => None,
    }
}

/// Emits a validated standard WebAssembly binary (`.wasm`) for `module`.
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, EmitError> {
    let used_hosts = collect_used_hosts(module);
    let (data_blob, string_handles) = collect_string_data(module);
    if data_blob.len() > 1_000_000 {
        return Err(EmitError::ValidationFailed(
            "static string data exceeds initial linear memory (1 MB)".to_owned(),
        ));
    }
    let uses_mem = !data_blob.is_empty()
        || !module.structs.is_empty()
        || used_hosts.contains(&HostOp::IoWriteBytes)
        || module_uses_memory(module);

    let mut wasm = WasmModule::new();
    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut funcs = FunctionSection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();

    let mut host_indices: BTreeMap<HostOp, u32> = BTreeMap::new();
    let mut type_idx = 0u32;
    let mut func_idx = 0u32;

    for &op in &used_hosts {
        let params: Vec<ValType> = op.param_types().iter().filter_map(val_type).collect();
        let results: Vec<ValType> = val_type(&op.return_type()).into_iter().collect();
        types.ty().function(params, results);
        imports.import("env", op.canonical_name(), EntityType::Function(type_idx));
        host_indices.insert(op, func_idx);
        type_idx += 1;
        func_idx += 1;
    }

    let mut fn_indices: BTreeMap<String, u32> = BTreeMap::new();
    let mut fn_types: BTreeMap<String, Type> = BTreeMap::new();
    for func in &module.functions {
        let params: Vec<ValType> = func.params.iter().filter_map(|p| val_type(&p.ty)).collect();
        let results: Vec<ValType> = val_type(&func.ret).into_iter().collect();
        types.ty().function(params, results);
        funcs.function(type_idx);
        exports.export(&func.name, ExportKind::Func, func_idx);
        fn_indices.insert(func.name.clone(), func_idx);
        fn_types.insert(func.name.clone(), func.ret.clone());
        type_idx += 1;
        func_idx += 1;
    }

    let structs = build_struct_map(module);

    let ctx = ModuleEmitCtx {
        host_indices,
        fn_indices,
        fn_types,
        structs,
        string_handles,
    };

    for func in &module.functions {
        let wasm_fn = emit_function(func, &ctx)?;
        code.function(&wasm_fn);
    }

    wasm.section(&types);
    if !used_hosts.is_empty() {
        wasm.section(&imports);
    }
    wasm.section(&funcs);

    if uses_mem {
        append_memory_and_globals(&mut wasm, &mut exports, data_blob.len())?;
    }

    wasm.section(&exports);
    wasm.section(&code);

    if !data_blob.is_empty() {
        let mut data = DataSection::new();
        data.active(0, &ConstExpr::i32_const(16), data_blob);
        wasm.section(&data);
    }

    let bytes = wasm.finish();
    wasmparser::Validator::new()
        .validate_all(&bytes)
        .map_err(|e| EmitError::ValidationFailed(e.to_string()))?;

    Ok(bytes)
}

fn append_memory_and_globals(
    wasm: &mut WasmModule,
    exports: &mut ExportSection,
    data_len: usize,
) -> Result<(), EmitError> {
    let mut memories = MemorySection::new();
    memories.memory(MemoryType {
        minimum: 16,
        maximum: Some(1024),
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    wasm.section(&memories);

    let aligned_data = (data_len + 7) & !7;
    let heap_start = i32::try_from(aligned_data)
        .ok()
        .and_then(|n| 16i32.checked_add(n))
        .ok_or_else(|| {
            EmitError::ValidationFailed(
                "static string data overflows linear memory pointer".to_owned(),
            )
        })?;
    let mut globals = GlobalSection::new();
    globals.global(
        GlobalType {
            val_type: ValType::I32,
            mutable: true,
            shared: false,
        },
        &ConstExpr::i32_const(heap_start),
    );
    wasm.section(&globals);

    exports.export("memory", ExportKind::Memory, 0);
    exports.export("__terrane_heap_ptr", ExportKind::Global, 0);
    Ok(())
}

fn build_struct_map(module: &Module) -> BTreeMap<String, Vec<(String, Type)>> {
    module
        .structs
        .iter()
        .map(|s| {
            (
                s.name.clone(),
                s.fields
                    .iter()
                    .map(|f| (f.name.clone(), f.ty.clone()))
                    .collect(),
            )
        })
        .collect()
}

fn collect_used_hosts(module: &Module) -> BTreeSet<HostOp> {
    let mut set = BTreeSet::new();
    for f in &module.functions {
        for s in &f.body {
            scan_stmt_hosts(s, &mut set);
        }
    }
    set
}

fn scan_stmt_hosts(stmt: &Stmt, out: &mut BTreeSet<HostOp>) {
    match stmt {
        Stmt::Let { value, .. }
        | Stmt::LetMut { value, .. }
        | Stmt::Set { value, .. }
        | Stmt::Ret { value, .. } => scan_expr_hosts(value, out),
        Stmt::Store {
            buf, index, value, ..
        }
        | Stmt::StoreU8 {
            buf, index, value, ..
        } => {
            scan_expr_hosts(buf, out);
            scan_expr_hosts(index, out);
            scan_expr_hosts(value, out);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Assert { .. } => {}
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            ..
        } => {
            scan_expr_hosts(cond, out);
            for s in then_branch {
                scan_stmt_hosts(s, out);
            }
            for s in else_branch {
                scan_stmt_hosts(s, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            scan_expr_hosts(cond, out);
            for s in body {
                scan_stmt_hosts(s, out);
            }
        }
        Stmt::CopyBytes {
            dst,
            dst_off,
            src,
            src_off,
            count,
            ..
        } => {
            scan_expr_hosts(dst, out);
            scan_expr_hosts(dst_off, out);
            scan_expr_hosts(src, out);
            scan_expr_hosts(src_off, out);
            scan_expr_hosts(count, out);
        }
        Stmt::SetField { target, value, .. } => {
            scan_expr_hosts(target, out);
            scan_expr_hosts(value, out);
        }
        Stmt::Expr { expr, .. } => scan_expr_hosts(expr, out),
    }
}

fn scan_expr_hosts(expr: &Expr, out: &mut BTreeSet<HostOp>) {
    match expr {
        Expr::Host { op, args } => {
            out.insert(*op);
            for a in args {
                scan_expr_hosts(a, out);
            }
        }
        Expr::Unary { arg, .. }
        | Expr::Alloc { count: arg }
        | Expr::AllocBytes { count: arg }
        | Expr::BufLen { buf: arg }
        | Expr::GetField { target: arg, .. } => {
            scan_expr_hosts(arg, out);
        }
        Expr::Binary { lhs, rhs, .. }
        | Expr::Load {
            buf: lhs,
            index: rhs,
        }
        | Expr::LoadU8 {
            buf: lhs,
            index: rhs,
        } => {
            scan_expr_hosts(lhs, out);
            scan_expr_hosts(rhs, out);
        }
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => {
            scan_expr_hosts(cond, out);
            scan_expr_hosts(then_val, out);
            scan_expr_hosts(else_val, out);
        }
        Expr::Call { args, .. } | Expr::NewStruct { args, .. } => {
            for a in args {
                scan_expr_hosts(a, out);
            }
        }
        _ => {}
    }
}

fn module_uses_memory(module: &Module) -> bool {
    !module.structs.is_empty()
        || module.functions.iter().any(|f| {
            f.params
                .iter()
                .any(|p| matches!(p.ty, Type::Buf | Type::Bytes | Type::Struct(_)))
                || matches!(f.ret, Type::Buf | Type::Bytes | Type::Struct(_))
                || stmts_use_memory(&f.body)
        })
}

fn stmts_use_memory(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Store { .. }
        | Stmt::StoreU8 { .. }
        | Stmt::CopyBytes { .. }
        | Stmt::SetField { .. } => true,
        Stmt::Let { value, .. }
        | Stmt::LetMut { value, .. }
        | Stmt::Set { value, .. }
        | Stmt::Ret { value, .. }
        | Stmt::Expr { expr: value, .. } => expr_uses_memory(value),
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            ..
        } => {
            expr_uses_memory(cond) || stmts_use_memory(then_branch) || stmts_use_memory(else_branch)
        }
        Stmt::While { cond, body, .. } => expr_uses_memory(cond) || stmts_use_memory(body),
        Stmt::Assert { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => false,
    })
}

fn expr_uses_memory(expr: &Expr) -> bool {
    match expr {
        Expr::Str(_)
        | Expr::Alloc { .. }
        | Expr::AllocBytes { .. }
        | Expr::Load { .. }
        | Expr::LoadU8 { .. }
        | Expr::BufLen { .. }
        | Expr::NewStruct { .. }
        | Expr::GetField { .. } => true,
        Expr::Unary { arg, .. } => expr_uses_memory(arg),
        Expr::Binary { lhs, rhs, .. } => expr_uses_memory(lhs) || expr_uses_memory(rhs),
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => expr_uses_memory(cond) || expr_uses_memory(then_val) || expr_uses_memory(else_val),
        Expr::Call { args, .. } | Expr::Host { args, .. } => args.iter().any(expr_uses_memory),
        _ => false,
    }
}

fn collect_string_data(module: &Module) -> (Vec<u8>, BTreeMap<String, i64>) {
    let mut blob = Vec::new();
    let mut handles = BTreeMap::new();
    for f in &module.functions {
        collect_stmt_strings(&f.body, &mut blob, &mut handles);
    }
    (blob, handles)
}

fn collect_stmt_strings(stmts: &[Stmt], blob: &mut Vec<u8>, handles: &mut BTreeMap<String, i64>) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { value, .. }
            | Stmt::LetMut { value, .. }
            | Stmt::Set { value, .. }
            | Stmt::Ret { value, .. }
            | Stmt::Expr { expr: value, .. } => collect_expr_strings(value, blob, handles),
            Stmt::Store {
                buf, index, value, ..
            }
            | Stmt::StoreU8 {
                buf, index, value, ..
            } => {
                collect_expr_strings(buf, blob, handles);
                collect_expr_strings(index, blob, handles);
                collect_expr_strings(value, blob, handles);
            }
            Stmt::CopyBytes {
                dst,
                dst_off,
                src,
                src_off,
                count,
                ..
            } => {
                collect_expr_strings(dst, blob, handles);
                collect_expr_strings(dst_off, blob, handles);
                collect_expr_strings(src, blob, handles);
                collect_expr_strings(src_off, blob, handles);
                collect_expr_strings(count, blob, handles);
            }
            Stmt::SetField { target, value, .. } => {
                collect_expr_strings(target, blob, handles);
                collect_expr_strings(value, blob, handles);
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
                ..
            } => {
                collect_expr_strings(cond, blob, handles);
                collect_stmt_strings(then_branch, blob, handles);
                collect_stmt_strings(else_branch, blob, handles);
            }
            Stmt::While { cond, body, .. } => {
                collect_expr_strings(cond, blob, handles);
                collect_stmt_strings(body, blob, handles);
            }
            Stmt::Assert { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }
}

fn collect_expr_strings(expr: &Expr, blob: &mut Vec<u8>, handles: &mut BTreeMap<String, i64>) {
    match expr {
        Expr::Str(s) => {
            if !handles.contains_key(s) {
                let offset = 16u64 + u64::try_from(blob.len()).unwrap_or(0);
                let len = u64::try_from(s.len()).unwrap_or(0);
                blob.extend_from_slice(s.as_bytes());
                let packed = (offset << 32) | (len & 0xFFFF_FFFF);
                handles.insert(s.clone(), i64::from_ne_bytes(packed.to_ne_bytes()));
            }
        }
        Expr::Unary { arg, .. }
        | Expr::Alloc { count: arg }
        | Expr::AllocBytes { count: arg }
        | Expr::BufLen { buf: arg }
        | Expr::GetField { target: arg, .. } => collect_expr_strings(arg, blob, handles),
        Expr::Binary { lhs, rhs, .. }
        | Expr::Load {
            buf: lhs,
            index: rhs,
        }
        | Expr::LoadU8 {
            buf: lhs,
            index: rhs,
        } => {
            collect_expr_strings(lhs, blob, handles);
            collect_expr_strings(rhs, blob, handles);
        }
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => {
            collect_expr_strings(cond, blob, handles);
            collect_expr_strings(then_val, blob, handles);
            collect_expr_strings(else_val, blob, handles);
        }
        Expr::Call { args, .. } | Expr::Host { args, .. } | Expr::NewStruct { args, .. } => {
            for a in args {
                collect_expr_strings(a, blob, handles);
            }
        }
        _ => {}
    }
}
