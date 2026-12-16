//! Deterministic POSIX USTAR `.tar` bundler and hardened extractor for Terrane
//! OCI Plate artifacts (`application/vnd.terrane.plate.v1+tar`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const BLOCK_SIZE: usize = 512;
const MAX_ARCHIVE_FILES: usize = 512;
const MAX_ARCHIVE_BYTES: usize = 32 * 1024 * 1024;
const MAX_NAME_LEN: usize = 100;

/// Packs all canonical Terrane Plate files (`_plate.trn.v.md`, `*.trn.v.md`, and `.trn/*.trn`)
/// inside `plate_dir` into a deterministic, bit-reproducible POSIX USTAR `.tar` archive.
pub fn pack_plate_tar(plate_dir: &Path) -> Result<Vec<u8>, String> {
    if !plate_dir.is_dir() {
        return Err(format!(
            "plate directory '{}' does not exist",
            plate_dir.display()
        ));
    }
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_plate_files(plate_dir, plate_dir, &mut files)?;
    if files.is_empty() {
        return Err(format!(
            "no Terrane spec or module files found under '{}'",
            plate_dir.display()
        ));
    }
    encode_ustar(&files)
}

fn collect_plate_files(
    root: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("failed to read '{}': {e}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("failed to list '{}': {e}", dir.display()))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);

    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("failed to stat '{}': {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if meta.is_dir() {
            if name_str == "build" || name_str == "bootstrap" || name_str == "target" {
                continue;
            }
            if name_str.starts_with('.') && name_str != ".trn" {
                continue;
            }
            collect_plate_files(root, &path, out)?;
        } else if meta.is_file() {
            let is_plate_file = name_str.ends_with(".trn.v.md") || name_str.ends_with(".trn");
            if !is_plate_file {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|e| format!("strip_prefix failed: {e}"))?;
            let rel_posix = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let bytes =
                fs::read(&path).map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
            out.insert(rel_posix, bytes);
        }
    }
    Ok(())
}

/// Encodes `files` (sorted POSIX relative paths -> bytes) as a deterministic POSIX USTAR archive.
pub fn encode_ustar(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    if files.len() > MAX_ARCHIVE_FILES {
        return Err(format!(
            "plate archive exceeds maximum file count ({MAX_ARCHIVE_FILES})"
        ));
    }
    let mut tar = Vec::new();
    let mut total_bytes = 0usize;
    for (rel, data) in files {
        validate_rel_path(rel)?;
        total_bytes = total_bytes
            .checked_add(data.len())
            .ok_or_else(|| "archive size overflow".to_owned())?;
        if total_bytes > MAX_ARCHIVE_BYTES {
            return Err(format!(
                "plate archive exceeds maximum size ({MAX_ARCHIVE_BYTES} bytes)"
            ));
        }
        let header = build_ustar_header(rel, data.len())?;
        tar.extend_from_slice(&header);
        tar.extend_from_slice(data);
        let rem = data.len() % BLOCK_SIZE;
        if rem != 0 {
            tar.resize(tar.len() + (BLOCK_SIZE - rem), 0);
        }
    }
    // End-of-archive marker: two 512-byte zero blocks.
    tar.resize(tar.len() + 2 * BLOCK_SIZE, 0);
    Ok(tar)
}

fn build_ustar_header(rel: &str, size: usize) -> Result<[u8; BLOCK_SIZE], String> {
    let mut hdr = [0u8; BLOCK_SIZE];
    let (prefix, name) = split_ustar_name(rel)?;
    hdr[..name.len()].copy_from_slice(name.as_bytes());
    write_octal(&mut hdr[100..108], 0o644);
    write_octal(&mut hdr[108..116], 0);
    write_octal(&mut hdr[116..124], 0);
    write_octal(&mut hdr[124..136], size as u64);
    write_octal(&mut hdr[136..148], 0);
    hdr[148..156].fill(b' ');
    hdr[156] = b'0'; // regular file
    hdr[257..263].copy_from_slice(b"ustar\0");
    hdr[263..265].copy_from_slice(b"00");
    if !prefix.is_empty() {
        hdr[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    }
    let chksum: u64 = hdr.iter().map(|&b| u64::from(b)).sum();
    write_octal_chksum(&mut hdr[148..156], chksum);
    Ok(hdr)
}

fn split_ustar_name(rel: &str) -> Result<(&str, &str), String> {
    if rel.len() <= MAX_NAME_LEN {
        return Ok(("", rel));
    }
    for (idx, _) in rel.match_indices('/') {
        let prefix = &rel[..idx];
        let name = &rel[idx + 1..];
        if prefix.len() <= 155 && !name.is_empty() && name.len() <= MAX_NAME_LEN {
            return Ok((prefix, name));
        }
    }
    Err(format!("archive entry path '{rel}' exceeds USTAR limits"))
}

fn write_octal(slot: &mut [u8], val: u64) {
    let width = slot.len() - 1;
    let formatted = format!("{val:0width$o}");
    let bytes = formatted.as_bytes();
    let start = bytes.len().saturating_sub(width);
    slot[..width].copy_from_slice(&bytes[start..]);
    slot[width] = 0;
}

fn write_octal_chksum(slot: &mut [u8], val: u64) {
    let formatted = format!("{val:06o}");
    slot[..6].copy_from_slice(formatted.as_bytes());
    slot[6] = 0;
    slot[7] = b' ';
}

/// Validates and extracts a POSIX USTAR `.tar` archive into `dst_dir`, strictly rejecting
/// path traversal (`..`, absolute paths, backslashes), symlinks/hardlinks/devices, bad
/// checksums, and oversized payloads. Returns the sorted list of extracted relative paths.
pub fn unpack_plate_tar(tar_bytes: &[u8], dst_dir: &Path) -> Result<Vec<String>, String> {
    if tar_bytes.len() < BLOCK_SIZE || !tar_bytes.len().is_multiple_of(BLOCK_SIZE) {
        return Err("invalid tar archive length (must be multiple of 512 bytes)".to_owned());
    }
    let mut offset = 0usize;
    let mut files_extracted = Vec::new();
    let mut total_bytes = 0usize;

    while offset + BLOCK_SIZE <= tar_bytes.len() {
        let hdr = &tar_bytes[offset..offset + BLOCK_SIZE];
        offset += BLOCK_SIZE;
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        verify_header_checksum(hdr)?;
        let rel = extract_header_path(hdr)?;
        let typeflag = hdr[156];
        let size = parse_octal(&hdr[124..136])?;
        let size_usize = usize::try_from(size).map_err(|_| "tar entry size overflow".to_owned())?;
        let padded_size = size_usize.div_ceil(BLOCK_SIZE) * BLOCK_SIZE;
        if offset + padded_size > tar_bytes.len() {
            return Err(format!("truncated tar entry '{rel}'"));
        }
        let payload = &tar_bytes[offset..offset + size_usize];
        offset += padded_size;

        match typeflag {
            b'0' | 0 => {
                validate_rel_path(&rel)?;
                if files_extracted.len() >= MAX_ARCHIVE_FILES {
                    return Err(format!(
                        "tar archive exceeds maximum file count ({MAX_ARCHIVE_FILES})"
                    ));
                }
                total_bytes = total_bytes
                    .checked_add(size_usize)
                    .ok_or_else(|| "tar total size overflow".to_owned())?;
                if total_bytes > MAX_ARCHIVE_BYTES {
                    return Err(format!(
                        "tar archive exceeds maximum unpacked size ({MAX_ARCHIVE_BYTES} bytes)"
                    ));
                }
                let out_path = dst_dir.join(&rel);
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
                }
                fs::write(&out_path, payload)
                    .map_err(|e| format!("failed to write '{}': {e}", out_path.display()))?;
                files_extracted.push(rel);
            }
            b'5' => {
                let trimmed = rel.trim_end_matches('/');
                if !trimmed.is_empty() {
                    validate_rel_path(trimmed)?;
                    fs::create_dir_all(dst_dir.join(trimmed))
                        .map_err(|e| format!("failed to create directory '{trimmed}': {e}"))?;
                }
            }
            other => {
                return Err(format!(
                    "rejected unsafe tar entry '{rel}' with unsupported typeflag 0x{other:02x}"
                ));
            }
        }
    }

    files_extracted.sort();
    Ok(files_extracted)
}

fn verify_header_checksum(hdr: &[u8]) -> Result<(), String> {
    let expected = parse_octal(&hdr[148..156])?;
    let actual: u64 = hdr
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            if (148..156).contains(&i) {
                u64::from(b' ')
            } else {
                u64::from(b)
            }
        })
        .sum();
    if actual != expected {
        return Err(format!(
            "corrupt tar header checksum (expected {expected:#o}, got {actual:#o})"
        ));
    }
    Ok(())
}

fn extract_header_path(hdr: &[u8]) -> Result<String, String> {
    let name = cstr_field(&hdr[..100])?;
    let prefix = cstr_field(&hdr[345..500])?;
    if prefix.is_empty() {
        Ok(name.to_owned())
    } else {
        Ok(format!("{prefix}/{name}"))
    }
}

fn cstr_field(raw: &[u8]) -> Result<&str, String> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    std::str::from_utf8(&raw[..end]).map_err(|e| format!("non-UTF-8 tar path: {e}"))
}

fn parse_octal(raw: &[u8]) -> Result<u64, String> {
    let trimmed = std::str::from_utf8(raw)
        .map_err(|_| "invalid octal field in tar header".to_owned())?
        .trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(trimmed, 8)
        .map_err(|_| format!("invalid octal value '{trimmed}' in tar header"))
}

/// Strictly validates a POSIX relative path inside a Plate archive.
pub fn validate_rel_path(rel: &str) -> Result<(), String> {
    if rel.is_empty()
        || rel.starts_with('/')
        || rel.ends_with('/')
        || rel.contains('\\')
        || rel.contains('\0')
        || rel.contains(':')
    {
        return Err(format!("unsafe archive path '{rel}'"));
    }
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("path traversal segment in archive path '{rel}'"));
        }
    }
    Ok(())
}
