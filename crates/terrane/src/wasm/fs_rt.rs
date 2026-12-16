//! Deterministic virtualized filesystem (`SimFs`) capability host for `Effect::Fs`.
//!
//! Provides zero-ambient-OS in-memory file storage with strict path sanitization (rejecting
//! leading `/`, `\`, NUL, `.` / `..` traversal, and oversized paths), optional read-only mode,
//! and per-file byte caps.

pub(crate) use crate::wasm::guest_mem::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use wasmtime::{Caller, Linker};

/// Maximum allowed virtual path length in bytes.
const MAX_PATH_BYTES: usize = 256;

/// Filesystem capability state attached to [`VirtualHost`] — either in-memory `SimFs`
/// (`host_root: None`) or a strictly confined real host directory (`host_root: Some(root)`).
#[derive(Debug, Clone)]
pub(crate) struct FsHostState {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub(crate) host_root: Option<PathBuf>,
    pub(crate) host_mounts: Vec<(String, PathBuf)>,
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
        let mut host_mounts = Vec::new();
        for (prefix, dir) in &cfg.fs_host_mounts {
            if let Some(clean_prefix) = sanitize_vfs_path(prefix)
                && !clean_prefix.contains('/')
                && let Ok(canon) = fs::canonicalize(dir)
            {
                host_mounts.push((clean_prefix, canon));
            }
        }
        Self {
            files,
            host_root,
            host_mounts,
            read_only: cfg.fs_read_only,
            max_file_bytes: cfg.fs_max_file_bytes,
            reads: 0,
            writes: 0,
        }
    }

    fn resolve_host_target<'a>(&'a self, clean: &'a str) -> Option<(&'a Path, &'a str)> {
        if !self.host_mounts.is_empty() {
            for (prefix, root) in &self.host_mounts {
                if let Some(rest) = clean
                    .strip_prefix(prefix.as_str())
                    .and_then(|r| r.strip_prefix('/'))
                {
                    return Some((root.as_path(), rest));
                }
            }
            return None;
        }
        self.host_root.as_deref().map(|root| (root, clean))
    }

    fn exists(&self, clean: &str) -> bool {
        if self.files.contains_key(clean) {
            return true;
        }
        if !self.host_mounts.is_empty() || self.host_root.is_some() {
            if let Some((root, rel)) = self.resolve_host_target(clean) {
                return resolve_confined_host_path(root, rel, false).is_some_and(|p| p.is_file());
            }
            return false;
        }
        false
    }

    fn read_bytes(&mut self, clean: &str) -> Vec<u8> {
        self.reads += 1;
        if let Some(data) = self.files.get(clean) {
            return data.clone();
        }
        if !self.host_mounts.is_empty() || self.host_root.is_some() {
            if let Some((root, rel)) = self.resolve_host_target(clean) {
                let Some(path) = resolve_confined_host_path(root, rel, false) else {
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
            return Vec::new();
        }
        Vec::new()
    }

    fn write_bytes(&mut self, clean: String, data: Vec<u8>) -> bool {
        if self.read_only || data.len() > self.max_file_bytes {
            return false;
        }
        if !self.host_mounts.is_empty() || self.host_root.is_some() {
            let Some((root, rel)) = self.resolve_host_target(&clean) else {
                return false;
            };
            let Some(path) = resolve_confined_host_path(root, rel, true) else {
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
        if !self.host_mounts.is_empty() || self.host_root.is_some() {
            let Some((root, rel)) = self.resolve_host_target(clean) else {
                return false;
            };
            let Some(path) = resolve_confined_host_path(root, rel, false) else {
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
        if !self.host_mounts.is_empty() {
            for (mprefix, root) in &self.host_mounts {
                let start_dir = match clean_prefix.as_deref() {
                    None => Some(root.clone()),
                    Some(p) if p == mprefix => Some(root.clone()),
                    Some(p) => p
                        .strip_prefix(mprefix.as_str())
                        .and_then(|r| r.strip_prefix('/'))
                        .and_then(|rel| resolve_confined_host_path(root, rel, false)),
                };
                if let Some(dir) = start_dir {
                    let mut sub = Vec::new();
                    collect_confined_host_files(root, &dir, &mut sub);
                    for rel in sub {
                        paths.push(format!("{mprefix}/{rel}"));
                    }
                }
            }
            paths.sort();
        } else if let Some(root) = &self.host_root {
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

        // Multi-root confined mounts (`r0`, `r1`) resolve strictly per prefix and reject unknown mounts
        let mut mounts = std::collections::BTreeMap::new();
        mounts.insert("r0".to_owned(), root.clone());
        let mut mounted = FsHostState::new(&RunConfig {
            fs_host_mounts: mounts,
            fs_read_only: true,
            ..RunConfig::default()
        });
        assert!(mounted.exists("r0/sub/hello.txt"));
        assert_eq!(mounted.read_bytes("r0/sub/hello.txt"), b"terrane");
        assert!(!mounted.exists("r1/sub/hello.txt"));
        assert_eq!(mounted.list_files("r0"), b"r0/sub/hello.txt");
        assert_eq!(mounted.list_files("r0/sub"), b"r0/sub/hello.txt");
        assert!(!mounted.write_bytes("r0/ro.txt".to_owned(), b"no".to_vec()));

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
