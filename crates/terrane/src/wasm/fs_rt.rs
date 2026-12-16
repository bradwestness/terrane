//! Deterministic virtualized filesystem (`SimFs`) capability host for `Effect::Fs`.
//!
//! Provides zero-ambient-OS in-memory file storage with strict path sanitization (rejecting
//! leading `/`, `\`, NUL, `.` / `..` traversal, and oversized paths), optional read-only mode,
//! and per-file byte caps.

use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use wasmtime::{Caller, Linker, Val};

/// Maximum allowed virtual path length in bytes.
const MAX_PATH_BYTES: usize = 256;

/// Filesystem capability state attached to [`VirtualHost`] — either in-memory `SimFs`
/// (`host_root: None`) or a strictly confined real host directory (`host_root: Some(root)`).
#[derive(Debug, Clone)]
pub(crate) struct FsHostState {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub(crate) host_root: Option<PathBuf>,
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
        let host_root = cfg
            .fs_host_root
            .as_ref()
            .and_then(|p| fs::canonicalize(p).ok());
        Self {
            files,
            host_root,
            read_only: cfg.fs_read_only,
            max_file_bytes: cfg.fs_max_file_bytes,
            reads: 0,
            writes: 0,
        }
    }

    fn exists(&self, clean: &str) -> bool {
        if let Some(root) = &self.host_root {
            return resolve_confined_host_path(root, clean, false).is_some_and(|p| p.is_file());
        }
        self.files.contains_key(clean)
    }

    fn read_bytes(&mut self, clean: &str) -> Vec<u8> {
        self.reads += 1;
        if let Some(root) = &self.host_root {
            let Some(path) = resolve_confined_host_path(root, clean, false) else {
                return Vec::new();
            };
            let Ok(meta) = fs::symlink_metadata(&path) else {
                return Vec::new();
            };
            if !meta.file_type().is_file() || meta.len() > self.max_file_bytes as u64 {
                return Vec::new();
            }
            return fs::read(&path).unwrap_or_default();
        }
        self.files.get(clean).cloned().unwrap_or_default()
    }

    fn write_bytes(&mut self, clean: String, data: Vec<u8>) -> bool {
        if self.read_only || data.len() > self.max_file_bytes {
            return false;
        }
        if let Some(root) = &self.host_root {
            let Some(path) = resolve_confined_host_path(root, &clean, true) else {
                return false;
            };
            if let Some(parent) = path.parent()
                && fs::create_dir_all(parent).is_err()
            {
                return false;
            }
            if path
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink())
            {
                return false;
            }
            if fs::write(&path, &data).is_err() {
                return false;
            }
            self.writes += 1;
            return true;
        }
        self.writes += 1;
        self.files.insert(clean, data);
        true
    }

    fn delete(&mut self, clean: &str) -> bool {
        if self.read_only {
            return false;
        }
        if let Some(root) = &self.host_root {
            let Some(path) = resolve_confined_host_path(root, clean, false) else {
                return false;
            };
            if fs::remove_file(&path).is_ok() {
                self.writes += 1;
                return true;
            }
            return false;
        }
        if self.files.remove(clean).is_some() {
            self.writes += 1;
            true
        } else {
            false
        }
    }

    fn list_files(&mut self, prefix: &str) -> Vec<u8> {
        self.reads += 1;
        let clean_prefix = if prefix.is_empty() {
            None
        } else {
            let Some(clean) = sanitize_vfs_path(prefix) else {
                return Vec::new();
            };
            Some(clean)
        };
        let mut paths = Vec::new();
        if let Some(root) = &self.host_root {
            let start_dir = match &clean_prefix {
                None => root.clone(),
                Some(p) => match resolve_confined_host_path(root, p, false) {
                    Some(resolved) => resolved,
                    None => return Vec::new(),
                },
            };
            collect_confined_host_files(root, &start_dir, &mut paths);
            paths.sort();
        } else {
            for k in self.files.keys() {
                let matched = match &clean_prefix {
                    None => true,
                    Some(p) => {
                        k == p
                            || (k.len() > p.len()
                                && k.starts_with(p.as_str())
                                && k.as_bytes()[p.len()] == b'/')
                    }
                };
                if matched {
                    paths.push(k.clone());
                }
            }
        }
        paths.join("\n").into_bytes()
    }
}

fn collect_confined_host_files(root: &Path, cur: &Path, out: &mut Vec<String>) {
    let Ok(meta) = fs::symlink_metadata(cur) else {
        return;
    };
    if meta.file_type().is_symlink() {
        return;
    }
    if meta.file_type().is_file() {
        if let Ok(canon) = fs::canonicalize(cur)
            && canon.starts_with(root)
            && let Ok(rel) = canon.strip_prefix(root)
            && let Some(s) = rel.to_str()
        {
            let norm = s.replace('\\', "/");
            if sanitize_vfs_path(&norm).is_some() {
                out.push(norm);
            }
        }
        return;
    }
    if !meta.file_type().is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    for entry in entries.flatten() {
        collect_confined_host_files(root, &entry.path(), out);
    }
}

/// Resolves a pre-sanitized relative VFS path strictly inside canonical `root`, rejecting any
/// symlink segment or canonical path escaping `root`.
fn resolve_confined_host_path(root: &Path, clean_rel: &str, for_write: bool) -> Option<PathBuf> {
    let mut cur = root.to_path_buf();
    for seg in clean_rel.split('/') {
        cur.push(seg);
        match fs::symlink_metadata(&cur) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return None;
                }
            }
            Err(_) if for_write => {}
            Err(_) => return None,
        }
    }
    if for_write {
        let mut check = cur.as_path();
        while !check.exists() {
            check = check.parent()?;
        }
        let canon = fs::canonicalize(check).ok()?;
        if !canon.starts_with(root) {
            return None;
        }
        Some(cur)
    } else {
        let canon = fs::canonicalize(&cur).ok()?;
        if !canon.starts_with(root) {
            return None;
        }
        Some(canon)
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

/// Registers `env.fs.{exists, read_bytes, write_bytes, delete, list}` on the Wasmtime linker.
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
                Ok(i32::from(caller.data().fs_state.exists(&clean)))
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
                let data = caller.data_mut().fs_state.read_bytes(&clean);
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
                Ok(i32::from(
                    caller.data_mut().fs_state.write_bytes(clean, data),
                ))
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
                Ok(i32::from(caller.data_mut().fs_state.delete(&clean)))
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;

    linker
        .func_wrap(
            "env",
            "fs.list",
            |mut caller: Caller<'_, VirtualHost>, prefix_handle: i64| -> wasmtime::Result<i64> {
                let raw = read_guest_bytes(&mut caller, prefix_handle, "fs.list")?;
                let Ok(prefix_str) = std::str::from_utf8(&raw) else {
                    return alloc_guest_bytes(&mut caller, &[], "fs.list");
                };
                let data = caller.data_mut().fs_state.list_files(prefix_str);
                alloc_guest_bytes(&mut caller, &data, "fs.list")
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

#[cfg(test)]
mod tests {
    use super::{FsHostState, sanitize_vfs_path};
    use crate::wasm::host_config::RunConfig;
    use std::fs;

    #[test]
    fn confined_host_fs_supports_crud_read_only_size_cap_and_rejects_symlinks() {
        let root = std::env::temp_dir().join(format!(
            "terrane_host_fs_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let outside = root.with_extension("outside");
        fs::create_dir_all(&root).expect("create root");
        fs::write(&outside, b"secret").expect("write outside");

        let cfg = RunConfig {
            fs_host_root: Some(root.clone()),
            fs_max_file_bytes: 16,
            ..RunConfig::default()
        };
        let mut st = FsHostState::new(&cfg);
        assert!(st.write_bytes("sub/hello.txt".to_owned(), b"terrane".to_vec()));
        assert!(st.exists("sub/hello.txt"));
        assert_eq!(st.read_bytes("sub/hello.txt"), b"terrane");
        assert_eq!(st.list_files(""), b"sub/hello.txt");
        assert_eq!(st.list_files("sub"), b"sub/hello.txt");
        assert_eq!(st.list_files("../escape"), b"");
        // Reject oversized writes
        assert!(!st.write_bytes("big.txt".to_owned(), vec![b'x'; 32]));
        // Traversal rejected by sanitizer
        assert!(sanitize_vfs_path("../escape").is_none());

        // Symlink inside root pointing outside must be rejected on exists/read/write/delete/list
        #[cfg(unix)]
        {
            let link = root.join("escape_link");
            std::os::unix::fs::symlink(&outside, &link).expect("symlink");
            assert!(!st.exists("escape_link"));
            assert_eq!(st.read_bytes("escape_link"), b"");
            assert_eq!(st.list_files(""), b"sub/hello.txt");
            assert!(!st.write_bytes("escape_link".to_owned(), b"x".to_vec()));
            assert!(!st.delete("escape_link"));
        }

        // Read-only mode blocks write & delete
        let mut ro = FsHostState::new(&RunConfig {
            fs_host_root: Some(root.clone()),
            fs_read_only: true,
            ..RunConfig::default()
        });
        assert!(!ro.write_bytes("ro.txt".to_owned(), b"no".to_vec()));
        assert!(!ro.delete("sub/hello.txt"));
        assert!(st.delete("sub/hello.txt"));
        assert!(!st.exists("sub/hello.txt"));

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_file(&outside);
    }
}
