//! Minimal WebAssembly Component Model preamble, WIT kebab-case naming, and runtime
//! capability-bit lookup helpers used by `component_rt` and `component_compose`.

/// Standard 8-byte WebAssembly Component Model preamble (`\0asm`, version 13, layer 1).
pub const COMPONENT_PREAMBLE: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x0D, 0x00, 0x01, 0x00];

/// Returns `true` iff `bytes` begins with the WebAssembly Component Model preamble
/// (`\0asm\x0d\x00\x01\x00`).
#[must_use]
pub fn is_wasm_component(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == COMPONENT_PREAMBLE
}

/// Converts a Terrane identifier (`snake_case`, `PascalCase`, or namespaced `a/b::c`)
/// into a valid WIT kebab-case identifier matching `cli/component/abi::to_wit_kebab`.
#[must_use]
pub fn to_wit_kebab(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4);
    let bytes = raw.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_uppercase() {
            let prev_is_lower_or_digit =
                i > 0 && (bytes[i - 1].is_ascii_lowercase() || bytes[i - 1].is_ascii_digit());
            if prev_is_lower_or_digit && !out.ends_with('-') {
                out.push('-');
            }
            out.push(b.to_ascii_lowercase() as char);
        } else if b.is_ascii_lowercase() || b.is_ascii_digit() {
            out.push(b as char);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        out.push('x');
    } else if out.as_bytes()[0].is_ascii_digit() {
        out.insert_str(0, "v-");
    }
    out
}

/// Runtime capability metadata for a Canonical WIT host import checked by `component_rt`.
#[derive(Debug, Clone, Copy)]
pub struct HostCapInfo {
    /// Capability bitmask (matches `crate::wasm::sandbox::import_capability`).
    pub cap_bit: u16,
    /// Human-readable capability name.
    pub cap_name: &'static str,
}

/// Looks up the runtime capability bit and name for a Canonical WIT host import name.
#[must_use]
pub fn lookup_host_cap_by_wit(wit_name: &str) -> Option<HostCapInfo> {
    let (cap_bit, cap_name) = match wit_name {
        "io-write-i64" | "io-write-bytes" => (2, "io"),
        "clock-now" => (4, "clock"),
        "rng-next-i64" => (8, "rng"),
        "async-sleep-ms" | "async-yield" | "chan-new" | "chan-send" | "chan-recv"
        | "chan-close" | "chan-len" | "chan-is-closed" => (16, "async"),
        "fs-exists" | "fs-read-bytes" | "fs-write-bytes" | "fs-delete" => (32, "fs"),
        "http-get" | "http-post" | "http-last-status" => (64, "http"),
        "db-has" | "db-get" | "db-put" | "db-delete" => (128, "db"),
        "net-connect" | "net-send" | "net-recv" | "net-close" => (256, "net"),
        _ => return None,
    };
    Some(HostCapInfo { cap_bit, cap_name })
}
