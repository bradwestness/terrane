//! Shared linear-memory handle marshaling (`read_guest_bytes`, `alloc_guest_bytes`)
//! used by Terrane's capability host runtimes (`fs`, `http`, `db`, `chan`, `net`).

use crate::wasm::runtime::VirtualHost;
use wasmtime::{Caller, Val};

pub(crate) fn read_guest_bytes(
    caller: &mut Caller<'_, VirtualHost>,
    handle: i64,
    op_name: &str,
) -> wasmtime::Result<Vec<u8>> {
    let bits = u64::from_ne_bytes(handle.to_ne_bytes());
    let ptr = usize::try_from(bits >> 32)
        .map_err(|_| wasmtime::Error::msg(format!("{op_name} pointer out of bounds")))?;
    let len = usize::try_from(bits & 0xFFFF_FFFF)
        .map_err(|_| wasmtime::Error::msg(format!("{op_name} length out of bounds")))?;
    let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
        return Err(wasmtime::Error::msg(format!(
            "{op_name} called on module without exported linear memory"
        )));
    };
    let end = ptr
        .checked_add(len)
        .ok_or_else(|| wasmtime::Error::msg(format!("{op_name} handle overflow")))?;
    let slice = mem.data(&*caller).get(ptr..end).ok_or_else(|| {
        wasmtime::Error::msg(format!(
            "{op_name} handle ({ptr}..{end}) out of linear memory bounds"
        ))
    })?;
    Ok(slice.to_vec())
}

pub(crate) fn alloc_guest_bytes(
    caller: &mut Caller<'_, VirtualHost>,
    data: &[u8],
    op_name: &str,
) -> wasmtime::Result<i64> {
    let Some(wasmtime::Extern::Memory(mem)) = caller.get_export("memory") else {
        return Err(wasmtime::Error::msg(format!(
            "{op_name} requires exported linear memory"
        )));
    };
    let Some(wasmtime::Extern::Global(heap_global)) = caller.get_export("__terrane_heap_ptr")
    else {
        return Err(wasmtime::Error::msg(format!(
            "{op_name} requires exported '__terrane_heap_ptr'"
        )));
    };
    let ptr_i32 = heap_global
        .get(&mut *caller)
        .i32()
        .ok_or_else(|| wasmtime::Error::msg("'__terrane_heap_ptr' is not i32"))?;
    let ptr = usize::try_from(ptr_i32)
        .map_err(|_| wasmtime::Error::msg("negative '__terrane_heap_ptr'"))?;
    let aligned_len = data.len().saturating_add(7) & !7usize;
    let next_ptr = ptr
        .checked_add(aligned_len)
        .ok_or_else(|| wasmtime::Error::msg(format!("{op_name} arena pointer overflow")))?;
    let cur_bytes = mem.data_size(&*caller);
    if next_ptr > cur_bytes {
        let extra_pages = u64::try_from((next_ptr - cur_bytes).div_ceil(65_536))
            .map_err(|_| wasmtime::Error::msg(format!("{op_name} memory grow overflow")))?;
        mem.grow(&mut *caller, extra_pages)
            .map_err(|e| wasmtime::Error::msg(format!("{op_name} memory.grow failed: {e}")))?;
    }
    if !data.is_empty() {
        mem.write(&mut *caller, ptr, data)
            .map_err(|e| wasmtime::Error::msg(format!("{op_name} memory write failed: {e}")))?;
    }
    let next_i32 = i32::try_from(next_ptr)
        .map_err(|_| wasmtime::Error::msg(format!("{op_name} arena exceeded 2 GiB")))?;
    heap_global
        .set(&mut *caller, Val::I32(next_i32))
        .map_err(|e| wasmtime::Error::msg(format!("{op_name} heap update failed: {e}")))?;
    let base_u64 = u64::try_from(ptr)
        .map_err(|_| wasmtime::Error::msg(format!("{op_name} ptr exceeds u64")))?;
    let len_u64 = u64::try_from(data.len())
        .map_err(|_| wasmtime::Error::msg(format!("{op_name} len exceeds u64")))?;
    Ok(i64::from_ne_bytes(
        ((base_u64 << 32) | len_u64).to_ne_bytes(),
    ))
}
