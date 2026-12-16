//! Low-level WebAssembly 1.0/2.0 core instruction & `cabi_realloc` emitters shared
//! by `component_adapter` and `component_lift`.

use crate::wasm::component_abi::{
    CoreValType, discriminant_size, write_s32_leb, write_section, write_u32_leb,
};

pub(crate) fn write_type_section(out: &mut Vec<u8>, sigs: &[(Vec<CoreValType>, Vec<CoreValType>)]) {
    let mut sec = Vec::new();
    write_u32_leb(&mut sec, u32::try_from(sigs.len()).unwrap_or(0));
    for (params, results) in sigs {
        sec.push(0x60);
        write_u32_leb(&mut sec, u32::try_from(params.len()).unwrap_or(0));
        for p in params {
            sec.push(p.code());
        }
        write_u32_leb(&mut sec, u32::try_from(results.len()).unwrap_or(0));
        for r in results {
            sec.push(r.code());
        }
    }
    write_section(out, 1, &sec);
}

pub(crate) fn encode_func_body(locals: &[(u32, CoreValType)], code: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    write_u32_leb(&mut body, u32::try_from(locals.len()).unwrap_or(0));
    for &(cnt, ty) in locals {
        write_u32_leb(&mut body, cnt);
        body.push(ty.code());
    }
    body.extend_from_slice(code);
    body.push(0x0B);
    let mut framed = Vec::new();
    write_u32_leb(&mut framed, u32::try_from(body.len()).unwrap_or(0));
    framed.extend_from_slice(&body);
    framed
}

/// Emits the framed WebAssembly body for overflow-checked aligned `cabi_realloc`.
pub(crate) fn build_cabi_realloc_body() -> Vec<u8> {
    let mut c = Vec::new();
    emit_local_get(&mut c, 2);
    emit_i32_const(&mut c, 1);
    c.push(0x4D);
    c.push(0x04);
    c.push(0x40);
    emit_i32_const(&mut c, 1);
    emit_local_set(&mut c, 2);
    c.push(0x0B);

    c.push(0x23);
    write_u32_leb(&mut c, 0);
    emit_local_get(&mut c, 2);
    emit_i32_const(&mut c, 1);
    c.push(0x6B);
    c.push(0x6A);
    emit_local_get(&mut c, 2);
    c.push(0x6E);
    emit_local_get(&mut c, 2);
    c.push(0x6C);
    emit_local_set(&mut c, 4);

    emit_local_get(&mut c, 4);
    emit_local_get(&mut c, 3);
    c.push(0x6A);
    emit_local_tee(&mut c, 5);
    emit_local_get(&mut c, 4);
    c.push(0x49);
    c.push(0x04);
    c.push(0x40);
    c.push(0x00);
    c.push(0x0B);

    c.push(0x3F);
    c.push(0x00);
    emit_i32_const(&mut c, 16);
    c.push(0x74);
    emit_local_tee(&mut c, 6);
    emit_local_get(&mut c, 5);
    c.push(0x49);
    c.push(0x04);
    c.push(0x40);
    emit_local_get(&mut c, 5);
    emit_local_get(&mut c, 6);
    c.push(0x6B);
    emit_i32_const(&mut c, 65_535);
    c.push(0x6A);
    emit_i32_const(&mut c, 16);
    c.push(0x76);
    c.push(0x40);
    c.push(0x00);
    emit_i32_const(&mut c, -1);
    c.push(0x46);
    c.push(0x04);
    c.push(0x40);
    c.push(0x00);
    c.push(0x0B);
    c.push(0x0B);

    emit_local_get(&mut c, 5);
    c.push(0x24);
    write_u32_leb(&mut c, 0);

    emit_local_get(&mut c, 1);
    c.push(0x45);
    c.push(0x45);
    emit_local_get(&mut c, 3);
    c.push(0x45);
    c.push(0x45);
    c.push(0x71);
    c.push(0x04);
    c.push(0x40);
    emit_local_get(&mut c, 1);
    emit_local_get(&mut c, 3);
    emit_local_get(&mut c, 1);
    emit_local_get(&mut c, 3);
    c.push(0x49);
    c.push(0x1B);
    emit_local_set(&mut c, 7);
    emit_local_get(&mut c, 4);
    emit_local_get(&mut c, 0);
    emit_local_get(&mut c, 7);
    c.push(0xFC);
    write_u32_leb(&mut c, 10);
    c.push(0x00);
    c.push(0x00);
    c.push(0x0B);

    emit_local_get(&mut c, 4);
    encode_func_body(&[(4, CoreValType::I32)], &c)
}

pub(crate) fn emit_local_get(c: &mut Vec<u8>, idx: u32) {
    c.push(0x20);
    write_u32_leb(c, idx);
}

pub(crate) fn emit_local_set(c: &mut Vec<u8>, idx: u32) {
    c.push(0x21);
    write_u32_leb(c, idx);
}

pub(crate) fn emit_local_tee(c: &mut Vec<u8>, idx: u32) {
    c.push(0x22);
    write_u32_leb(c, idx);
}

pub(crate) fn emit_i32_const(c: &mut Vec<u8>, v: i32) {
    c.push(0x41);
    write_s32_leb(c, v);
}

pub(crate) fn emit_call(c: &mut Vec<u8>, idx: u32) {
    c.push(0x10);
    write_u32_leb(c, idx);
}

pub(crate) fn emit_i32_load(c: &mut Vec<u8>, align: u32, off: u32) {
    c.push(0x28);
    write_u32_leb(c, align);
    write_u32_leb(c, off);
}

pub(crate) fn emit_i64_load(c: &mut Vec<u8>, align: u32, off: u32) {
    c.push(0x29);
    write_u32_leb(c, align);
    write_u32_leb(c, off);
}

pub(crate) fn emit_i32_store(c: &mut Vec<u8>, align: u32, off: u32) {
    c.push(0x36);
    write_u32_leb(c, align);
    write_u32_leb(c, off);
}

pub(crate) fn emit_i32_store8(c: &mut Vec<u8>, off: u32) {
    c.push(0x3A);
    write_u32_leb(c, 0);
    write_u32_leb(c, off);
}

pub(crate) fn emit_i64_store(c: &mut Vec<u8>, align: u32, off: u32) {
    c.push(0x37);
    write_u32_leb(c, align);
    write_u32_leb(c, off);
}

pub(crate) fn emit_pack_handle(c: &mut Vec<u8>, ptr_l: u32, len_l: u32) {
    emit_local_get(c, ptr_l);
    c.push(0xAD);
    c.push(0x42);
    write_s32_leb(c, 32);
    c.push(0x86);
    emit_local_get(c, len_l);
    c.push(0xAD);
    c.push(0x84);
}

pub(crate) fn emit_pack_handle_const_len(c: &mut Vec<u8>, ptr_l: u32, len: u32) {
    emit_local_get(c, ptr_l);
    c.push(0xAD);
    c.push(0x42);
    write_s32_leb(c, 32);
    c.push(0x86);
    c.push(0x42);
    write_s32_leb(c, i32::try_from(len).unwrap_or(0));
    c.push(0x84);
}

pub(crate) fn emit_unpack_ptr(c: &mut Vec<u8>, handle_l: u32, dst_ptr_l: u32) {
    emit_local_get(c, handle_l);
    c.push(0x42);
    write_s32_leb(c, 32);
    c.push(0x88);
    c.push(0xA7);
    emit_local_set(c, dst_ptr_l);
}

pub(crate) fn emit_load_disc(c: &mut Vec<u8>, base_l: u32, off: u32, case_count: usize) {
    emit_local_get(c, base_l);
    match discriminant_size(case_count) {
        1 => {
            c.push(0x2D);
            write_u32_leb(c, 0);
            write_u32_leb(c, off);
        }
        2 => {
            c.push(0x2F);
            write_u32_leb(c, 1);
            write_u32_leb(c, off);
        }
        _ => emit_i32_load(c, 2, off),
    }
}

pub(crate) fn emit_store_disc(c: &mut Vec<u8>, off: u32, case_count: usize) {
    match discriminant_size(case_count) {
        1 => emit_i32_store8(c, off),
        2 => {
            c.push(0x3B);
            write_u32_leb(c, 1);
            write_u32_leb(c, off);
        }
        _ => emit_i32_store(c, 2, off),
    }
}
