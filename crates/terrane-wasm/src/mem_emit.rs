//! Linear-memory dynamic growth (`memory.grow`), bulk `memory.copy`, and fixed-layout struct lowering.

use crate::emit::{EmitError, ModuleEmitCtx};
use terrane_ir::Type;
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
        Type::I64 | Type::Buf | Type::Bytes | Type::Struct(_) => {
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
        Type::I64 | Type::Buf | Type::Bytes | Type::Struct(_) => {
            out.push(Ins::I64Store(mem0(3, offset)));
        }
        Type::Unit => out.push(Ins::Drop),
    }
}
