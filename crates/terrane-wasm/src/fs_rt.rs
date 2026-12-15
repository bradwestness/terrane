//! Deterministic virtualized filesystem (`SimFs`) capability host for `Effect::Fs`.
//!
//! Provides zero-ambient-OS in-memory file storage with strict path sanitization (rejecting
//! leading `/`, `\`, NUL, `.` / `..` traversal, and oversized paths), optional read-only mode,
//! and per-file byte caps.

use crate::host_config::{RunConfig, RuntimeError};
use crate::runtime::VirtualHost;
use std::collections::BTreeMap;
use wasmtime::{Caller, Linker, Val};

/// Maximum allowed virtual path length in bytes.
const MAX_PATH_BYTES: usize = 256;

/// Deterministic in-memory virtual filesystem state attached to [`VirtualHost`].
#[derive(Debug, Clone)]
pub(crate) struct FsHostState {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub(crate) read_only: bool,
    pub(crate) max_file_bytes: usize,
    pub(crate) reads: u64,
    pub(crate) writes: u64,
}

impl FsHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        let mut files = BTreeMap::new();
        for (k, v) in &cfg.fs_files {
            if let Some(clean) = sanitize_vfs_path(k) {
                files.insert(clean, v.clone());
            }
        }
        Self {
            files,
            read_only: cfg.fs_read_only,
            max_file_bytes: cfg.fs_max_file_bytes,
            reads: 0,
            writes: 0,
        }
    }
}

/// Validates and normalizes a relative virtual filesystem path.
///
/// Rejects empty paths, leading/trailing `/`, backslashes `\`, NUL bytes, empty segments (`//`),
/// `.` / `..` traversal segments, and paths longer than 256 bytes.
#[must_use]
pub fn sanitize_vfs_path(raw: &str) -> Option<String> {
    if raw.is_empty()
        || raw.len() > MAX_PATH_BYTES
        || raw.starts_with('/')
        || raw.ends_with('/')
        || raw.contains('\\')
        || raw.contains('\0')
    {
        return None;
    }
    for seg in raw.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
    }
    Some(raw.to_owned())
}

/// Registers `env.fs.{exists, read_bytes, write_bytes, delete}` on the Wasmtime linker.
pub(crate) fn register_fs_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "fs.exists",
            |mut caller: Caller<'_, VirtualHost>, path_handle: i64| -> wasmtime::Result<i32> {
                let raw = read_guest_bytes(&mut caller, path_handle, "fs.exists")?;
                let Ok(path_str) = std::str::from_utf8(&raw) else {
                    return Ok(0);
                };
                let Some(clean) = sanitize_vfs_path(path_str) else {
                    return Ok(0);
                };
                Ok(i32::from(caller.data().fs_state.files.contains_key(&clean)))
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "fs.read_bytes",
            |mut caller: Caller<'_, VirtualHost>, path_handle: i64| -> wasmtime::Result<i64> {
                let raw = read_guest_bytes(&mut caller, path_handle, "fs.read_bytes")?;
                let Ok(path_str) = std::str::from_utf8(&raw) else {
                    return alloc_guest_bytes(&mut caller, &[], "fs.read_bytes");
                };
                let Some(clean) = sanitize_vfs_path(path_str) else {
                    return alloc_guest_bytes(&mut caller, &[], "fs.read_bytes");
                };
                let data = {
                    let fs = &mut caller.data_mut().fs_state;
                    fs.reads += 1;
                    fs.files.get(&clean).cloned().unwrap_or_default()
                };
                alloc_guest_bytes(&mut caller, &data, "fs.read_bytes")
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "fs.write_bytes",
            |mut caller: Caller<'_, VirtualHost>,
             path_handle: i64,
             data_handle: i64|
             -> wasmtime::Result<i32> {
                let raw_path = read_guest_bytes(&mut caller, path_handle, "fs.write_bytes")?;
                let data = read_guest_bytes(&mut caller, data_handle, "fs.write_bytes")?;
                let Ok(path_str) = std::str::from_utf8(&raw_path) else {
                    return Ok(0);
                };
                let Some(clean) = sanitize_vfs_path(path_str) else {
                    return Ok(0);
                };
                let fs = &mut caller.data_mut().fs_state;
                if fs.read_only || data.len() > fs.max_file_bytes {
                    return Ok(0);
                }
                fs.writes += 1;
                fs.files.insert(clean, data);
                Ok(1)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "fs.delete",
            |mut caller: Caller<'_, VirtualHost>, path_handle: i64| -> wasmtime::Result<i32> {
                let raw = read_guest_bytes(&mut caller, path_handle, "fs.delete")?;
                let Ok(path_str) = std::str::from_utf8(&raw) else {
                    return Ok(0);
                };
                let Some(clean) = sanitize_vfs_path(path_str) else {
                    return Ok(0);
                };
                let fs = &mut caller.data_mut().fs_state;
                if fs.read_only {
                    return Ok(0);
                }
                if fs.files.remove(&clean).is_some() {
                    fs.writes += 1;
                    Ok(1)
                } else {
                    Ok(0)
                }
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    Ok(())
}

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
