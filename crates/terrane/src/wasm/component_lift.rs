//! Canonical ABI parameter-lowering codegen (`build_cabi_lift_wrapper`) bridging
//! Canonical ABI flat/memory parameters to Terrane Core Wasm signatures.

use crate::wasm::component_abi::{
    CabType, CoreValType, MAX_FLAT_PARAMS, align_to, discriminant_size, tuple_layout,
    write_s32_leb, write_u32_leb,
};
use crate::wasm::component_adapter::ExportedFnSpec;
use crate::wasm::component_lift_ret::emit_lift_return;
use crate::wasm::component_wasm_ops::{
    emit_call, emit_i32_const, emit_i32_load, emit_i64_load, emit_i64_store, emit_load_disc,
    emit_local_get, emit_local_set, emit_pack_handle, emit_pack_handle_const_len, encode_func_body,
};

pub(crate) struct LiftCtx {
    pub(crate) realloc_fn: u32,
    pub(crate) code: Vec<u8>,
    pub(crate) extra_locals: Vec<CoreValType>,
    pub(crate) param_count: u32,
}

impl LiftCtx {
    pub(crate) fn alloc_local(&mut self, ty: CoreValType) -> u32 {
        let idx = self.param_count + u32::try_from(self.extra_locals.len()).unwrap_or(0);
        self.extra_locals.push(ty);
        idx
    }

    pub(crate) fn emit_realloc(&mut self, align: u32, size: u32) {
        emit_i32_const(&mut self.code, 0);
        emit_i32_const(&mut self.code, 0);
        emit_i32_const(&mut self.code, i32::try_from(align).unwrap_or(1));
        emit_i32_const(&mut self.code, i32::try_from(size).unwrap_or(0));
        emit_call(&mut self.code, self.realloc_fn);
    }

    fn lower_flat_to_i64_slot(&mut self, ty: &CabType, cursor: &mut u32) {
        match ty {
            CabType::Unit => {
                self.code.push(0x42);
                write_s32_leb(&mut self.code, 0);
            }
            CabType::Bool | CabType::Enum { .. } => {
                emit_local_get(&mut self.code, *cursor);
                *cursor += 1;
                self.code.push(0xAD);
            }
            CabType::S32 => {
                emit_local_get(&mut self.code, *cursor);
                *cursor += 1;
                self.code.push(0xAC);
            }
            CabType::S64 => {
                emit_local_get(&mut self.code, *cursor);
                *cursor += 1;
            }
            CabType::ListU8 | CabType::ListS64 => {
                let ptr_l = *cursor;
                let len_l = *cursor + 1;
                *cursor += 2;
                emit_pack_handle(&mut self.code, ptr_l, len_l);
            }
            CabType::Record { fields, .. } => {
                let n = u32::try_from(fields.len()).unwrap_or(0);
                let ptr_l = self.alloc_local(CoreValType::I32);
                self.emit_realloc(8, n * 8);
                emit_local_set(&mut self.code, ptr_l);
                for (fi, (_, fty)) in fields.iter().enumerate() {
                    emit_local_get(&mut self.code, ptr_l);
                    self.lower_flat_to_i64_slot(fty, cursor);
                    emit_i64_store(&mut self.code, 3, u32::try_from(fi * 8).unwrap_or(0));
                }
                emit_pack_handle_const_len(&mut self.code, ptr_l, n);
            }
            CabType::Variant {
                ir_slot_count,
                cases,
                ..
            } => {
                let lay = ty.layout();
                let disc_l = *cursor;
                let payload_start = *cursor + 1;
                *cursor += u32::try_from(lay.flat.len()).unwrap_or(1);
                let joined = &lay.flat[1..];
                let slots = u32::try_from(*ir_slot_count).unwrap_or(1);
                let ptr_l = self.alloc_local(CoreValType::I32);
                self.emit_realloc(8, slots * 8);
                emit_local_set(&mut self.code, ptr_l);
                emit_local_get(&mut self.code, ptr_l);
                emit_local_get(&mut self.code, disc_l);
                self.code.push(0xAD);
                emit_i64_store(&mut self.code, 3, 0);
                for (ci, (_, p_fields)) in cases.iter().enumerate() {
                    if p_fields.is_empty() {
                        continue;
                    }
                    emit_local_get(&mut self.code, disc_l);
                    emit_i32_const(&mut self.code, i32::try_from(ci).unwrap_or(0));
                    self.code.push(0x46);
                    self.code.push(0x04);
                    self.code.push(0x40);
                    let mut j_off = 0usize;
                    for (fi, fty) in p_fields.iter().enumerate() {
                        emit_local_get(&mut self.code, ptr_l);
                        self.lower_joined_flat_to_i64_slot(fty, payload_start, joined, &mut j_off);
                        emit_i64_store(&mut self.code, 3, u32::try_from((1 + fi) * 8).unwrap_or(8));
                    }
                    self.code.push(0x0B);
                }
                emit_pack_handle_const_len(&mut self.code, ptr_l, slots);
            }
        }
    }

    fn lower_joined_flat_to_i64_slot(
        &mut self,
        ty: &CabType,
        base_local: u32,
        joined: &[CoreValType],
        j_off: &mut usize,
    ) {
        let get_i32 = |c: &mut Vec<u8>, off: usize| {
            let loc = base_local + u32::try_from(off).unwrap_or(0);
            emit_local_get(c, loc);
            if joined.get(off) == Some(&CoreValType::I64) {
                c.push(0xA7);
            }
        };
        match ty {
            CabType::Unit => {
                self.code.push(0x42);
                write_s32_leb(&mut self.code, 0);
            }
            CabType::Bool | CabType::Enum { .. } => {
                get_i32(&mut self.code, *j_off);
                *j_off += 1;
                self.code.push(0xAD);
            }
            CabType::S32 => {
                get_i32(&mut self.code, *j_off);
                *j_off += 1;
                self.code.push(0xAC);
            }
            CabType::S64 => {
                let loc = base_local + u32::try_from(*j_off).unwrap_or(0);
                *j_off += 1;
                emit_local_get(&mut self.code, loc);
            }
            CabType::ListU8 | CabType::ListS64 => {
                let ptr_l = self.alloc_local(CoreValType::I32);
                let len_l = self.alloc_local(CoreValType::I32);
                get_i32(&mut self.code, *j_off);
                emit_local_set(&mut self.code, ptr_l);
                get_i32(&mut self.code, *j_off + 1);
                emit_local_set(&mut self.code, len_l);
                *j_off += 2;
                emit_pack_handle(&mut self.code, ptr_l, len_l);
            }
            CabType::Record { fields, .. } => {
                let n = u32::try_from(fields.len()).unwrap_or(0);
                let ptr_l = self.alloc_local(CoreValType::I32);
                self.emit_realloc(8, n * 8);
                emit_local_set(&mut self.code, ptr_l);
                for (fi, (_, fty)) in fields.iter().enumerate() {
                    emit_local_get(&mut self.code, ptr_l);
                    self.lower_joined_flat_to_i64_slot(fty, base_local, joined, j_off);
                    emit_i64_store(&mut self.code, 3, u32::try_from(fi * 8).unwrap_or(0));
                }
                emit_pack_handle_const_len(&mut self.code, ptr_l, n);
            }
            CabType::Variant { .. } => {
                *j_off += ty.layout().flat.len();
                self.code.push(0x42);
                write_s32_leb(&mut self.code, 0);
            }
        }
    }

    fn lower_mem_to_i64_slot(&mut self, ty: &CabType, base_local: u32, base_off: u32) {
        match ty {
            CabType::Unit => {
                self.code.push(0x42);
                write_s32_leb(&mut self.code, 0);
            }
            CabType::Bool => {
                emit_local_get(&mut self.code, base_local);
                self.code.push(0x2D);
                write_u32_leb(&mut self.code, 0);
                write_u32_leb(&mut self.code, base_off);
                self.code.push(0xAD);
            }
            CabType::S32 => {
                emit_local_get(&mut self.code, base_local);
                emit_i32_load(&mut self.code, 2, base_off);
                self.code.push(0xAC);
            }
            CabType::S64 => {
                emit_local_get(&mut self.code, base_local);
                emit_i64_load(&mut self.code, 3, base_off);
            }
            CabType::Enum { cases, .. } => {
                emit_load_disc(&mut self.code, base_local, base_off, cases.len());
                self.code.push(0xAD);
            }
            CabType::ListU8 | CabType::ListS64 => {
                emit_local_get(&mut self.code, base_local);
                emit_i32_load(&mut self.code, 2, base_off);
                self.code.push(0xAD);
                self.code.push(0x42);
                write_s32_leb(&mut self.code, 32);
                self.code.push(0x86);
                emit_local_get(&mut self.code, base_local);
                emit_i32_load(&mut self.code, 2, base_off + 4);
                self.code.push(0xAD);
                self.code.push(0x84);
            }
            CabType::Record { fields, .. } => {
                let ftys: Vec<CabType> = fields.iter().map(|(_, t)| t.clone()).collect();
                let (offs, _, _) = tuple_layout(&ftys);
                let n = u32::try_from(fields.len()).unwrap_or(0);
                let ptr_l = self.alloc_local(CoreValType::I32);
                self.emit_realloc(8, n * 8);
                emit_local_set(&mut self.code, ptr_l);
                for (fi, ((_, fty), foff)) in fields.iter().zip(offs.iter()).enumerate() {
                    emit_local_get(&mut self.code, ptr_l);
                    self.lower_mem_to_i64_slot(fty, base_local, base_off + *foff);
                    emit_i64_store(&mut self.code, 3, u32::try_from(fi * 8).unwrap_or(0));
                }
                emit_pack_handle_const_len(&mut self.code, ptr_l, n);
            }
            CabType::Variant {
                ir_slot_count,
                cases,
                ..
            } => {
                let disc = discriminant_size(cases.len());
                let max_p_align = cases
                    .iter()
                    .filter(|(_, p)| !p.is_empty())
                    .map(|(_, p)| tuple_layout(p).2)
                    .max()
                    .unwrap_or(1);
                let p_off = align_to(disc, max_p_align);
                let disc_l = self.alloc_local(CoreValType::I32);
                emit_load_disc(&mut self.code, base_local, base_off, cases.len());
                emit_local_set(&mut self.code, disc_l);
                let slots = u32::try_from(*ir_slot_count).unwrap_or(1);
                let ptr_l = self.alloc_local(CoreValType::I32);
                self.emit_realloc(8, slots * 8);
                emit_local_set(&mut self.code, ptr_l);
                emit_local_get(&mut self.code, ptr_l);
                emit_local_get(&mut self.code, disc_l);
                self.code.push(0xAD);
                emit_i64_store(&mut self.code, 3, 0);
                for (ci, (_, p_fields)) in cases.iter().enumerate() {
                    if p_fields.is_empty() {
                        continue;
                    }
                    let (offs, _, _) = tuple_layout(p_fields);
                    emit_local_get(&mut self.code, disc_l);
                    emit_i32_const(&mut self.code, i32::try_from(ci).unwrap_or(0));
                    self.code.push(0x46);
                    self.code.push(0x04);
                    self.code.push(0x40);
                    for (fi, (fty, foff)) in p_fields.iter().zip(offs.iter()).enumerate() {
                        emit_local_get(&mut self.code, ptr_l);
                        self.lower_mem_to_i64_slot(fty, base_local, base_off + p_off + *foff);
                        emit_i64_store(&mut self.code, 3, u32::try_from((1 + fi) * 8).unwrap_or(8));
                    }
                    self.code.push(0x0B);
                }
                emit_pack_handle_const_len(&mut self.code, ptr_l, slots);
            }
        }
    }
}

/// Emits the framed WebAssembly function body for `cabi_<core_name>` wrapping `user_fn_idx`.
#[must_use]
pub fn build_cabi_lift_wrapper(ex: &ExportedFnSpec, user_fn_idx: u32, realloc_fn: u32) -> Vec<u8> {
    let (cabi_params, cabi_results) = ex.cabi_lift_sig();
    let mut ctx = LiftCtx {
        realloc_fn,
        code: Vec::new(),
        extra_locals: Vec::new(),
        param_count: u32::try_from(cabi_params.len()).unwrap_or(0),
    };

    let flat_p_count: usize = ex.params.iter().map(|(_, t)| t.layout().flat.len()).sum();
    if flat_p_count <= MAX_FLAT_PARAMS {
        let mut cursor = 0u32;
        for (_, pty) in &ex.params {
            match pty {
                CabType::Unit => {}
                CabType::Bool | CabType::S32 | CabType::S64 => {
                    emit_local_get(&mut ctx.code, cursor);
                    cursor += 1;
                }
                CabType::Record {
                    is_value_struct: true,
                    fields,
                    ..
                } => {
                    for _ in fields {
                        emit_local_get(&mut ctx.code, cursor);
                        cursor += 1;
                    }
                }
                _ => ctx.lower_flat_to_i64_slot(pty, &mut cursor),
            }
        }
    } else {
        let ptys: Vec<CabType> = ex.params.iter().map(|(_, t)| t.clone()).collect();
        let (offs, _, _) = tuple_layout(&ptys);
        for ((_, pty), off) in ex.params.iter().zip(offs.iter()) {
            match pty {
                CabType::Unit => {}
                CabType::Bool => {
                    emit_local_get(&mut ctx.code, 0);
                    ctx.code.push(0x2D);
                    write_u32_leb(&mut ctx.code, 0);
                    write_u32_leb(&mut ctx.code, *off);
                }
                CabType::S32 => {
                    emit_local_get(&mut ctx.code, 0);
                    emit_i32_load(&mut ctx.code, 2, *off);
                }
                CabType::S64 => {
                    emit_local_get(&mut ctx.code, 0);
                    emit_i64_load(&mut ctx.code, 3, *off);
                }
                CabType::Record {
                    is_value_struct: true,
                    fields,
                    ..
                } => {
                    let ftys: Vec<CabType> = fields.iter().map(|(_, t)| t.clone()).collect();
                    let (foffs, _, _) = tuple_layout(&ftys);
                    for ((_, fty), foff) in fields.iter().zip(foffs.iter()) {
                        emit_local_get(&mut ctx.code, 0);
                        match fty {
                            CabType::Bool => {
                                ctx.code.push(0x2D);
                                write_u32_leb(&mut ctx.code, 0);
                                write_u32_leb(&mut ctx.code, *off + *foff);
                            }
                            CabType::S32 => emit_i32_load(&mut ctx.code, 2, *off + *foff),
                            _ => emit_i64_load(&mut ctx.code, 3, *off + *foff),
                        }
                    }
                }
                _ => ctx.lower_mem_to_i64_slot(pty, 0, *off),
            }
        }
    }

    emit_call(&mut ctx.code, user_fn_idx);
    emit_lift_return(&mut ctx, &ex.ret, &cabi_results);

    let rle_locals = compress_locals(&ctx.extra_locals);
    encode_func_body(&rle_locals, &ctx.code)
}

fn compress_locals(types: &[CoreValType]) -> Vec<(u32, CoreValType)> {
    let mut out: Vec<(u32, CoreValType)> = Vec::new();
    for &t in types {
        if let Some(last) = out.last_mut()
            && last.1 == t
        {
            last.0 += 1;
        } else {
            out.push((1, t));
        }
    }
    out
}
