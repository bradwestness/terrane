//! Linear-memory dynamic growth (`memory.grow`), bulk `memory.copy`, and fixed-layout struct lowering.

use crate::emit::{EmitError, ModuleEmitCtx};
use std::collections::BTreeMap;
use terrane_ir::{ConstVal, Expr, Module, Stmt, Type};
use wasm_encoder::{BlockType, Instruction as Ins, MemArg, MemArgTarget};

/// Emits a dynamic `memory.grow` guard ensuring linear memory covers `[0..new_ptr)`.
/// Traps with `unreachable` if the host refuses to grow memory beyond the maximum page limit.
pub(crate) fn emit_memory_grow_guard(new_ptr_local: u32, out: &mut Vec<Ins<'static>>) {
    out.push(Ins::LocalGet(new_ptr_local));
    out.push(Ins::MemorySize(0));
    out.push(Ins::I32Const(16));
    out.push(Ins::I32Shl);
    out.push(Ins::I32GtU);
    out.push(Ins::If(BlockType::Empty));
    out.push(Ins::LocalGet(new_ptr_local));
    out.push(Ins::I32Const(1));
    out.push(Ins::I32Sub);
    out.push(Ins::I32Const(16));
    out.push(Ins::I32ShrU);
    out.push(Ins::I32Const(1));
    out.push(Ins::I32Add);
    out.push(Ins::MemorySize(0));
    out.push(Ins::I32Sub);
    out.push(Ins::MemoryGrow(0));
    out.push(Ins::I32Const(-1));
    out.push(Ins::I32Eq);
    out.push(Ins::If(BlockType::Empty));
    out.push(Ins::Unreachable);
    out.push(Ins::End);
    out.push(Ins::End);
}

/// Emits a linear-memory bump allocation using `scratch_i64` (already holding `count`),
/// `scratch_i32_ptr` (receives old base pointer), and `scratch_i32_end` (receives new heap pointer),
/// growing memory dynamically via `memory.grow` when needed, and leaving `(ptr << 32) | count` on stack.
pub(crate) fn emit_bump_alloc_with_grow(
    scratch_i64: u32,
    scratch_i32_ptr: u32,
    scratch_i32_end: u32,
    elem_size: i32,
    out: &mut Vec<Ins<'static>>,
) {
    out.push(Ins::GlobalGet(0));
    out.push(Ins::LocalTee(scratch_i32_ptr));
    out.push(Ins::LocalGet(scratch_i64));
    out.push(Ins::I32WrapI64);
    if elem_size == 1 {
        out.push(Ins::I32Const(7));
        out.push(Ins::I32Add);
        out.push(Ins::I32Const(-8));
        out.push(Ins::I32And);
    } else {
        out.push(Ins::I32Const(elem_size));
        out.push(Ins::I32Mul);
    }
    out.push(Ins::I32Add);
    out.push(Ins::LocalTee(scratch_i32_end));
    out.push(Ins::GlobalSet(0));
    emit_memory_grow_guard(scratch_i32_end, out);

    out.push(Ins::LocalGet(scratch_i32_ptr));
    out.push(Ins::I64ExtendI32U);
    out.push(Ins::I64Const(32));
    out.push(Ins::I64Shl);
    out.push(Ins::LocalGet(scratch_i64));
    out.push(Ins::I64Const(0xFFFF_FFFF));
    out.push(Ins::I64And);
    out.push(Ins::I64Or);
}

/// Looks up `(field_index, field_type)` for `field_name` on struct `struct_name`.
pub(crate) fn lookup_struct_field(
    ctx: &ModuleEmitCtx,
    fn_name: &str,
    struct_name: &str,
    field_name: &str,
) -> Result<(u64, Type), EmitError> {
    let fields = ctx
        .structs
        .get(struct_name)
        .ok_or_else(|| EmitError::UnknownSymbol {
            function: fn_name.to_owned(),
            name: struct_name.to_owned(),
        })?;
    fields
        .iter()
        .enumerate()
        .find(|(_, (n, _))| n == field_name)
        .map(|(idx, (_, ty))| (u64::try_from(idx).unwrap_or(0) * 8, ty.clone()))
        .ok_or_else(|| EmitError::UnknownSymbol {
            function: fn_name.to_owned(),
            name: format!("{struct_name}.{field_name}"),
        })
}

/// Unpacks the upper 32-bit linear-memory base address from an `i64` handle on top of stack.
pub(crate) fn emit_unpack_ptr(out: &mut Vec<Ins<'static>>) {
    out.push(Ins::I64Const(32));
    out.push(Ins::I64ShrU);
    out.push(Ins::I32WrapI64);
}

/// Emits a raw `MemArg` targeting memory 0.
pub(crate) const fn mem0(align: u32, offset: u64) -> MemArg {
    MemArg {
        offset,
        align,
        target: MemArgTarget::Memory(0),
        ordering: None,
    }
}

/// Emits a typed field load at static byte `offset` from the `i32` struct base address on top of stack.
pub(crate) fn emit_field_load(ty: &Type, offset: u64, out: &mut Vec<Ins<'static>>) {
    match ty {
        Type::I32 | Type::Bool => out.push(Ins::I32Load(mem0(2, offset))),
        Type::F64 => out.push(Ins::F64Load(mem0(3, offset))),
        Type::I64 | Type::Buf | Type::Bytes | Type::Named(_) => {
            out.push(Ins::I64Load(mem0(3, offset)));
        }
        Type::Unit => out.push(Ins::Drop),
    }
}

/// Emits a typed field store at static byte `offset` (`addr: i32`, `val` already on stack).
pub(crate) fn emit_field_store(ty: &Type, offset: u64, out: &mut Vec<Ins<'static>>) {
    match ty {
        Type::I32 | Type::Bool => out.push(Ins::I32Store(mem0(2, offset))),
        Type::F64 => out.push(Ins::F64Store(mem0(3, offset))),
        Type::I64 | Type::Buf | Type::Bytes | Type::Named(_) => {
            out.push(Ins::I64Store(mem0(3, offset)));
        }
        Type::Unit => out.push(Ins::Drop),
    }
}

pub(crate) fn collect_string_data(module: &Module) -> (Vec<u8>, BTreeMap<String, i64>) {
    let mut blob = Vec::new();
    let mut handles = BTreeMap::new();
    for c in &module.consts {
        if let ConstVal::Bytes(s) = &c.value {
            intern_string_literal(s, &mut blob, &mut handles);
        }
    }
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
            Stmt::Match {
                scrutinee, arms, ..
            } => {
                collect_expr_strings(scrutinee, blob, handles);
                for arm in arms {
                    collect_stmt_strings(&arm.body, blob, handles);
                }
            }
            Stmt::While { cond, body, .. } => {
                collect_expr_strings(cond, blob, handles);
                collect_stmt_strings(body, blob, handles);
            }
            Stmt::Scope { body, .. } => collect_stmt_strings(body, blob, handles),
            Stmt::Join {
                lhs_expr, rhs_expr, ..
            } => {
                collect_expr_strings(lhs_expr, blob, handles);
                collect_expr_strings(rhs_expr, blob, handles);
            }
            Stmt::Assert { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }
}

fn intern_string_literal(s: &str, blob: &mut Vec<u8>, handles: &mut BTreeMap<String, i64>) {
    if !handles.contains_key(s) {
        let offset = 16u64 + u64::try_from(blob.len()).unwrap_or(0);
        let len = u64::try_from(s.len()).unwrap_or(0);
        blob.extend_from_slice(s.as_bytes());
        let packed = (offset << 32) | (len & 0xFFFF_FFFF);
        handles.insert(s.to_owned(), i64::from_ne_bytes(packed.to_ne_bytes()));
    }
}

fn collect_expr_strings(expr: &Expr, blob: &mut Vec<u8>, handles: &mut BTreeMap<String, i64>) {
    match expr {
        Expr::Str(s) => intern_string_literal(s, blob, handles),
        Expr::Unary { arg, .. }
        | Expr::Alloc { count: arg }
        | Expr::AllocBytes { count: arg }
        | Expr::BufLen { buf: arg }
        | Expr::GetField { target: arg, .. }
        | Expr::IsVariant { target: arg, .. }
        | Expr::EnumTag { target: arg } => collect_expr_strings(arg, blob, handles),
        Expr::Binary { lhs, rhs, .. }
        | Expr::Race { lhs, rhs }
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
        Expr::Call { args, .. }
        | Expr::Host { args, .. }
        | Expr::NewStruct { args, .. }
        | Expr::MakeEnum { args, .. } => {
            for a in args {
                collect_expr_strings(a, blob, handles);
            }
        }
        _ => {}
    }
}
