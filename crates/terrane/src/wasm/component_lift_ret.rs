//! Canonical ABI return-value lifting helpers (`emit_lift_return`) serializing Terrane
//! Core Wasm return values (scalars, lists, multi-value structs, arena structs, enums,
//! and payload variants) into Canonical ABI flat scalars or `retptr` linear memory.

use crate::wasm::component_abi::{
    CabType, CoreValType, align_to, discriminant_size, tuple_layout, write_s32_leb,
};
use crate::wasm::component_lift::LiftCtx;
use crate::wasm::component_wasm_ops::{
    emit_i32_const, emit_i32_store, emit_i32_store8, emit_i64_load, emit_i64_store, emit_local_get,
    emit_local_set, emit_store_disc, emit_unpack_ptr,
};

pub(crate) fn emit_lift_return(ctx: &mut LiftCtx, ret: &CabType, cabi_results: &[CoreValType]) {
    let ret_lay = ret.layout();
    match ret {
        CabType::Unit | CabType::Bool | CabType::S32 | CabType::S64 => {}
        CabType::Enum { .. } => {
            ctx.code.push(0xA7);
        }
        CabType::Record {
            is_value_struct: true,
            ..
        } if ret_lay.flat.len() == 1 && !cabi_results.is_empty() => {}
        CabType::Record {
            is_value_struct: false,
            fields,
            ..
        } if ret_lay.flat.len() == 1 => {
            let h_loc = ctx.alloc_local(CoreValType::I64);
            emit_local_set(&mut ctx.code, h_loc);
            let p_loc = ctx.alloc_local(CoreValType::I32);
            emit_unpack_ptr(&mut ctx.code, h_loc, p_loc);
            emit_local_get(&mut ctx.code, p_loc);
            emit_i64_load(&mut ctx.code, 3, 0);
            if matches!(fields[0].1, CabType::Bool | CabType::S32) {
                ctx.code.push(0xA7);
            }
        }
        CabType::Record {
            is_value_struct: true,
            fields,
            ..
        } => {
            let mut f_locals = Vec::with_capacity(fields.len());
            for (_, fty) in fields {
                let ct = match fty {
                    CabType::Bool | CabType::S32 => CoreValType::I32,
                    _ => CoreValType::I64,
                };
                f_locals.push(ctx.alloc_local(ct));
            }
            for &loc in f_locals.iter().rev() {
                emit_local_set(&mut ctx.code, loc);
            }
            let retptr = ctx.alloc_local(CoreValType::I32);
            ctx.emit_realloc(ret_lay.align, ret_lay.size);
            emit_local_set(&mut ctx.code, retptr);
            let ftys: Vec<CabType> = fields.iter().map(|(_, t)| t.clone()).collect();
            let (offs, _, _) = tuple_layout(&ftys);
            for (((_, fty), &loc), &foff) in fields.iter().zip(f_locals.iter()).zip(offs.iter()) {
                emit_local_get(&mut ctx.code, retptr);
                emit_local_get(&mut ctx.code, loc);
                match fty {
                    CabType::Bool => emit_i32_store8(&mut ctx.code, foff),
                    CabType::S32 => emit_i32_store(&mut ctx.code, 2, foff),
                    _ => emit_i64_store(&mut ctx.code, 3, foff),
                }
            }
            emit_local_get(&mut ctx.code, retptr);
        }
        other => {
            let h_loc = ctx.alloc_local(CoreValType::I64);
            emit_local_set(&mut ctx.code, h_loc);
            let retptr = ctx.alloc_local(CoreValType::I32);
            ctx.emit_realloc(ret_lay.align, ret_lay.size);
            emit_local_set(&mut ctx.code, retptr);
            store_i64_slot_to_cabi_mem(ctx, other, h_loc, retptr, 0);
            emit_local_get(&mut ctx.code, retptr);
        }
    }
}

fn store_i64_slot_to_cabi_mem(
    ctx: &mut LiftCtx,
    ty: &CabType,
    val_local: u32,
    dst_local: u32,
    dst_off: u32,
) {
    match ty {
        CabType::Unit => {}
        CabType::Bool => {
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, val_local);
            ctx.code.push(0xA7);
            emit_i32_store8(&mut ctx.code, dst_off);
        }
        CabType::S32 => {
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, val_local);
            ctx.code.push(0xA7);
            emit_i32_store(&mut ctx.code, 2, dst_off);
        }
        CabType::S64 => {
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, val_local);
            emit_i64_store(&mut ctx.code, 3, dst_off);
        }
        CabType::Enum { cases, .. } => {
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, val_local);
            ctx.code.push(0xA7);
            emit_store_disc(&mut ctx.code, dst_off, cases.len());
        }
        CabType::ListU8 | CabType::ListS64 => {
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, val_local);
            ctx.code.push(0x42);
            write_s32_leb(&mut ctx.code, 32);
            ctx.code.push(0x88);
            ctx.code.push(0xA7);
            emit_i32_store(&mut ctx.code, 2, dst_off);
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, val_local);
            ctx.code.push(0xA7);
            emit_i32_store(&mut ctx.code, 2, dst_off + 4);
        }
        CabType::Record { fields, .. } => {
            let ftys: Vec<CabType> = fields.iter().map(|(_, t)| t.clone()).collect();
            let (offs, _, _) = tuple_layout(&ftys);
            let src_ptr = ctx.alloc_local(CoreValType::I32);
            emit_unpack_ptr(&mut ctx.code, val_local, src_ptr);
            let tmp = ctx.alloc_local(CoreValType::I64);
            for (fi, ((_, fty), foff)) in fields.iter().zip(offs.iter()).enumerate() {
                emit_local_get(&mut ctx.code, src_ptr);
                emit_i64_load(&mut ctx.code, 3, u32::try_from(fi * 8).unwrap_or(0));
                emit_local_set(&mut ctx.code, tmp);
                store_i64_slot_to_cabi_mem(ctx, fty, tmp, dst_local, dst_off + *foff);
            }
        }
        CabType::Variant { cases, .. } => {
            let disc = discriminant_size(cases.len());
            let max_p_align = cases
                .iter()
                .filter(|(_, p)| !p.is_empty())
                .map(|(_, p)| tuple_layout(p).2)
                .max()
                .unwrap_or(1);
            let p_off = align_to(disc, max_p_align);
            let src_ptr = ctx.alloc_local(CoreValType::I32);
            emit_unpack_ptr(&mut ctx.code, val_local, src_ptr);
            let tag_l = ctx.alloc_local(CoreValType::I32);
            emit_local_get(&mut ctx.code, src_ptr);
            emit_i64_load(&mut ctx.code, 3, 0);
            ctx.code.push(0xA7);
            emit_local_set(&mut ctx.code, tag_l);
            emit_local_get(&mut ctx.code, dst_local);
            emit_local_get(&mut ctx.code, tag_l);
            emit_store_disc(&mut ctx.code, dst_off, cases.len());
            let tmp = ctx.alloc_local(CoreValType::I64);
            for (ci, (_, p_fields)) in cases.iter().enumerate() {
                if p_fields.is_empty() {
                    continue;
                }
                let (offs, _, _) = tuple_layout(p_fields);
                emit_local_get(&mut ctx.code, tag_l);
                emit_i32_const(&mut ctx.code, i32::try_from(ci).unwrap_or(0));
                ctx.code.push(0x46);
                ctx.code.push(0x04);
                ctx.code.push(0x40);
                for (fi, (fty, foff)) in p_fields.iter().zip(offs.iter()).enumerate() {
                    emit_local_get(&mut ctx.code, src_ptr);
                    emit_i64_load(&mut ctx.code, 3, u32::try_from((1 + fi) * 8).unwrap_or(8));
                    emit_local_set(&mut ctx.code, tmp);
                    store_i64_slot_to_cabi_mem(ctx, fty, tmp, dst_local, dst_off + p_off + *foff);
                }
                ctx.code.push(0x0B);
            }
        }
    }
}
