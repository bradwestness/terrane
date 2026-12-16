//! Linear-memory handle packing and arena buffer marshalling for Terrane Wasm bridges.

use crate::wasm::runtime::{RuntimeError, VirtualHost};
use wasmtime::{Store, Val};

pub(crate) fn write_input_buf(
    store: &mut Store<VirtualHost>,
    memory: wasmtime::Memory,
    heap_global: wasmtime::Global,
    input: &[u8],
    handle_len: u32,
) -> Result<i64, RuntimeError> {
    let raw_ptr = heap_global
        .get(&mut *store)
        .i32()
        .ok_or_else(|| RuntimeError::Wasmtime("invalid __terrane_heap_ptr global".to_owned()))?;
    let ptr = u32::try_from(raw_ptr)
        .map_err(|_| RuntimeError::Wasmtime("negative __terrane_heap_ptr".to_owned()))?;
    let byte_len = u32::try_from(input.len())
        .map_err(|_| RuntimeError::Wasmtime("input buffer exceeds u32 byte length".to_owned()))?;
    let aligned_len = byte_len
        .checked_add(7)
        .map(|v| v & !7)
        .ok_or_else(|| RuntimeError::Wasmtime("input length alignment overflow".to_owned()))?;
    let next_ptr = ptr
        .checked_add(aligned_len)
        .ok_or_else(|| RuntimeError::Wasmtime("linear memory arena overflow".to_owned()))?;

    let needed = usize::try_from(next_ptr)
        .map_err(|_| RuntimeError::Wasmtime("linear memory size overflow".to_owned()))?;
    let cur_size = memory.data_size(&*store);
    if needed > cur_size {
        let extra_bytes = needed - cur_size;
        let extra_pages = u64::try_from(extra_bytes.div_ceil(65_536))
            .map_err(|_| RuntimeError::Wasmtime("memory page count overflow".to_owned()))?;
        memory
            .grow(&mut *store, extra_pages)
            .map_err(|e| RuntimeError::Wasmtime(format!("failed to grow Wasm memory: {e}")))?;
    }

    let start = usize::try_from(ptr)
        .map_err(|_| RuntimeError::Wasmtime("invalid memory pointer".to_owned()))?;
    let end = start + input.len();
    memory.data_mut(&mut *store)[start..end].copy_from_slice(input);

    let next_ptr_i32 = i32::try_from(next_ptr)
        .map_err(|_| RuntimeError::Wasmtime("arena pointer exceeded 2 GiB i32 range".to_owned()))?;
    heap_global
        .set(&mut *store, Val::I32(next_ptr_i32))
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    let packed = (u64::from(ptr) << 32) | u64::from(handle_len);
    Ok(i64::from_ne_bytes(packed.to_ne_bytes()))
}

pub(crate) fn unpack_handle(handle: i64) -> (usize, usize) {
    let bits = u64::from_ne_bytes(handle.to_ne_bytes());
    let ptr = usize::try_from(bits >> 32).unwrap_or(usize::MAX);
    let len = usize::try_from(bits & 0xFFFF_FFFF).unwrap_or(usize::MAX);
    (ptr, len)
}

pub(crate) fn read_packed_bytes(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    handle: i64,
) -> Result<Vec<u8>, RuntimeError> {
    let (ptr, len) = unpack_handle(handle);
    let end = ptr
        .checked_add(len)
        .ok_or_else(|| RuntimeError::Wasmtime("returned bytes handle overflowed".to_owned()))?;
    let slice = memory.data(store).get(ptr..end).ok_or_else(|| {
        RuntimeError::Wasmtime(format!(
            "returned bytes handle ({ptr}..{end}) out of linear memory bounds"
        ))
    })?;
    Ok(slice.to_vec())
}

pub(crate) fn read_packed_i64s(
    store: &Store<VirtualHost>,
    memory: wasmtime::Memory,
    handle: i64,
) -> Result<Vec<i64>, RuntimeError> {
    let (ptr, len) = unpack_handle(handle);
    let byte_len = len.checked_mul(8).ok_or_else(|| {
        RuntimeError::Wasmtime("returned buf handle byte-length overflow".to_owned())
    })?;
    let end = ptr
        .checked_add(byte_len)
        .ok_or_else(|| RuntimeError::Wasmtime("returned buf handle overflowed".to_owned()))?;
    let slice = memory.data(store).get(ptr..end).ok_or_else(|| {
        RuntimeError::Wasmtime(format!(
            "returned buf handle ({ptr}..{end}) out of linear memory bounds"
        ))
    })?;
    let mut out = Vec::with_capacity(len);
    for &chunk in slice.as_chunks::<8>().0 {
        out.push(i64::from_le_bytes(chunk));
    }
    Ok(out)
}
