//! Module-level WebAssembly section layout, least-privilege imports, and `wasmparser` validation.

use crate::async_emit::AsyncIntrinsicIndices;
use crate::fn_emit::emit_function;
use crate::mem_emit::collect_string_data;
use std::collections::{BTreeMap, BTreeSet};
use terrane_ir::{ConstVal, EnumDef, Expr, HostOp, Module, Stmt, Type};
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
    pub(crate) async_intrinsics: Option<AsyncIntrinsicIndices>,
    pub(crate) fn_indices: BTreeMap<String, u32>,
    pub(crate) fn_types: BTreeMap<String, Type>,
    pub(crate) structs: BTreeMap<String, Vec<(String, Type)>>,
    pub(crate) enums: BTreeMap<String, EnumDef>,
    pub(crate) consts: BTreeMap<String, ConstVal>,
    pub(crate) string_handles: BTreeMap<String, i64>,
}

pub(crate) const fn val_type(ty: &Type) -> Option<ValType> {
    match ty {
        Type::I32 | Type::Bool => Some(ValType::I32),
        Type::I64 | Type::Buf | Type::Bytes | Type::Named(_) => Some(ValType::I64),
        Type::F64 => Some(ValType::F64),
        Type::Unit => None,
    }
}

/// Emits a validated standard WebAssembly binary (`.wasm`) for `module`, exporting
/// every function in `module`.
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, EmitError> {
    emit_wasm_with_exports(module, None)
}

/// Emits a validated standard WebAssembly binary (`.wasm`) for `module`.
///
/// When `public_exports` is `Some(allow)`, only functions whose names appear in
/// `allow` are emitted into the Wasm `ExportSection` (keeping internal helpers and
/// linked dependency functions private inside the module). When `None`, every
/// function in `module` is exported.
pub fn emit_wasm_with_exports(
    module: &Module,
    public_exports: Option<&std::collections::BTreeSet<String>>,
) -> Result<Vec<u8>, EmitError> {
    let (used_hosts, uses_async_forks) = collect_used_hosts(module);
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

    let async_intrinsics = uses_async_forks
        .then(|| register_async_intrinsics(&mut types, &mut imports, &mut type_idx, &mut func_idx));

    let mut fn_indices: BTreeMap<String, u32> = BTreeMap::new();
    let mut fn_types: BTreeMap<String, Type> = BTreeMap::new();
    for func in &module.functions {
        let params: Vec<ValType> = func.params.iter().filter_map(|p| val_type(&p.ty)).collect();
        let results: Vec<ValType> = val_type(&func.ret).into_iter().collect();
        types.ty().function(params, results);
        funcs.function(type_idx);
        if public_exports.is_none_or(|allowed| allowed.contains(&func.name)) {
            exports.export(&func.name, ExportKind::Func, func_idx);
        }
        fn_indices.insert(func.name.clone(), func_idx);
        fn_types.insert(func.name.clone(), func.ret.clone());
        type_idx += 1;
        func_idx += 1;
    }

    let structs = build_struct_map(module);
    let enums: BTreeMap<String, EnumDef> = module
        .enums
        .iter()
        .map(|e| (e.name.clone(), e.clone()))
        .collect();
    let consts: BTreeMap<String, ConstVal> = module
        .consts
        .iter()
        .map(|c| (c.name.clone(), c.value.clone()))
        .collect();

    let ctx = ModuleEmitCtx {
        host_indices,
        async_intrinsics,
        fn_indices,
        fn_types,
        structs,
        enums,
        consts,
        string_handles,
    };

    for func in &module.functions {
        let wasm_fn = emit_function(func, &ctx)?;
        code.function(&wasm_fn);
    }

    wasm.section(&types);
    if !used_hosts.is_empty() || uses_async_forks {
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

fn register_async_intrinsics(
    types: &mut TypeSection,
    imports: &mut ImportSection,
    type_idx: &mut u32,
    func_idx: &mut u32,
) -> AsyncIntrinsicIndices {
    let mut add = |name: &str, params: &[ValType], results: &[ValType]| -> u32 {
        let idx = *func_idx;
        types
            .ty()
            .function(params.iter().copied(), results.iter().copied());
        imports.import("env", name, EntityType::Function(*type_idx));
        *type_idx += 1;
        *func_idx += 1;
        idx
    };
    AsyncIntrinsicIndices {
        fork_begin: add("async.fork_begin", &[], &[ValType::I32]),
        fork_branch: add("async.fork_branch", &[], &[]),
        join_end: add("async.join_end", &[], &[]),
        race_end: add("async.race_end", &[ValType::I32], &[ValType::I32]),
    }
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

fn collect_used_hosts(module: &Module) -> (BTreeSet<HostOp>, bool) {
    let mut set = BTreeSet::new();
    let mut uses_forks = false;
    for f in &module.functions {
        for s in &f.body {
            scan_stmt_hosts(s, &mut set, &mut uses_forks);
        }
    }
    (set, uses_forks)
}

fn scan_stmt_hosts(stmt: &Stmt, out: &mut BTreeSet<HostOp>, uses_forks: &mut bool) {
    match stmt {
        Stmt::Let { value, .. }
        | Stmt::LetMut { value, .. }
        | Stmt::Set { value, .. }
        | Stmt::Ret { value, .. } => scan_expr_hosts(value, out, uses_forks),
        Stmt::Store {
            buf, index, value, ..
        }
        | Stmt::StoreU8 {
            buf, index, value, ..
        } => {
            scan_expr_hosts(buf, out, uses_forks);
            scan_expr_hosts(index, out, uses_forks);
            scan_expr_hosts(value, out, uses_forks);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Assert { .. } => {}
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            ..
        } => {
            scan_expr_hosts(cond, out, uses_forks);
            for s in then_branch {
                scan_stmt_hosts(s, out, uses_forks);
            }
            for s in else_branch {
                scan_stmt_hosts(s, out, uses_forks);
            }
        }
        Stmt::Match {
            scrutinee, arms, ..
        } => {
            scan_expr_hosts(scrutinee, out, uses_forks);
            for arm in arms {
                for s in &arm.body {
                    scan_stmt_hosts(s, out, uses_forks);
                }
            }
        }
        Stmt::While { cond, body, .. } => {
            scan_expr_hosts(cond, out, uses_forks);
            for s in body {
                scan_stmt_hosts(s, out, uses_forks);
            }
        }
        Stmt::Scope { body, .. } => {
            for s in body {
                scan_stmt_hosts(s, out, uses_forks);
            }
        }
        Stmt::Join {
            lhs_expr, rhs_expr, ..
        } => {
            *uses_forks = true;
            scan_expr_hosts(lhs_expr, out, uses_forks);
            scan_expr_hosts(rhs_expr, out, uses_forks);
        }
        Stmt::CopyBytes {
            dst,
            dst_off,
            src,
            src_off,
            count,
            ..
        } => {
            scan_expr_hosts(dst, out, uses_forks);
            scan_expr_hosts(dst_off, out, uses_forks);
            scan_expr_hosts(src, out, uses_forks);
            scan_expr_hosts(src_off, out, uses_forks);
            scan_expr_hosts(count, out, uses_forks);
        }
        Stmt::SetField { target, value, .. } => {
            scan_expr_hosts(target, out, uses_forks);
            scan_expr_hosts(value, out, uses_forks);
        }
        Stmt::Expr { expr, .. } => scan_expr_hosts(expr, out, uses_forks),
    }
}

fn scan_expr_hosts(expr: &Expr, out: &mut BTreeSet<HostOp>, uses_forks: &mut bool) {
    match expr {
        Expr::Host { op, args } => {
            out.insert(*op);
            for a in args {
                scan_expr_hosts(a, out, uses_forks);
            }
        }
        Expr::Race { lhs, rhs } => {
            *uses_forks = true;
            scan_expr_hosts(lhs, out, uses_forks);
            scan_expr_hosts(rhs, out, uses_forks);
        }
        Expr::Unary { arg, .. }
        | Expr::Alloc { count: arg }
        | Expr::AllocBytes { count: arg }
        | Expr::BufLen { buf: arg }
        | Expr::GetField { target: arg, .. }
        | Expr::IsVariant { target: arg, .. }
        | Expr::EnumTag { target: arg } => {
            scan_expr_hosts(arg, out, uses_forks);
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
            scan_expr_hosts(lhs, out, uses_forks);
            scan_expr_hosts(rhs, out, uses_forks);
        }
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => {
            scan_expr_hosts(cond, out, uses_forks);
            scan_expr_hosts(then_val, out, uses_forks);
            scan_expr_hosts(else_val, out, uses_forks);
        }
        Expr::Call { args, .. } | Expr::NewStruct { args, .. } | Expr::MakeEnum { args, .. } => {
            for a in args {
                scan_expr_hosts(a, out, uses_forks);
            }
        }
        _ => {}
    }
}

fn type_uses_memory(ty: &Type, module: &Module) -> bool {
    match ty {
        Type::Buf | Type::Bytes => true,
        Type::Named(name) => module
            .enums
            .iter()
            .find(|e| e.name == *name)
            .is_none_or(EnumDef::has_payload),
        _ => false,
    }
}

fn module_uses_memory(module: &Module) -> bool {
    !module.structs.is_empty()
        || module.enums.iter().any(EnumDef::has_payload)
        || module.functions.iter().any(|f| {
            f.params.iter().any(|p| type_uses_memory(&p.ty, module))
                || type_uses_memory(&f.ret, module)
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
        Stmt::Match {
            scrutinee, arms, ..
        } => expr_uses_memory(scrutinee) || arms.iter().any(|a| stmts_use_memory(&a.body)),
        Stmt::While { cond, body, .. } => expr_uses_memory(cond) || stmts_use_memory(body),
        Stmt::Scope { body, .. } => stmts_use_memory(body),
        Stmt::Join {
            lhs_expr, rhs_expr, ..
        } => expr_uses_memory(lhs_expr) || expr_uses_memory(rhs_expr),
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
        Expr::Unary { arg, .. }
        | Expr::IsVariant { target: arg, .. }
        | Expr::EnumTag { target: arg } => expr_uses_memory(arg),
        Expr::Binary { lhs, rhs, .. } | Expr::Race { lhs, rhs } => {
            expr_uses_memory(lhs) || expr_uses_memory(rhs)
        }
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => expr_uses_memory(cond) || expr_uses_memory(then_val) || expr_uses_memory(else_val),
        Expr::Call { args, .. } | Expr::Host { args, .. } | Expr::MakeEnum { args, .. } => {
            args.iter().any(expr_uses_memory)
        }
        _ => false,
    }
}
