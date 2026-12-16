//! Shared checked binary TLV reader/writer and framed self-hosted Wasm call helpers.

use crate::wasm::bridge::{OutputKind, run_wasm_with_raw_bufs};
use crate::wasm::runtime::{RunConfig, RuntimeError};

/// Default fuel configuration for self-hosted spec/linker/verification Wasm passes.
#[must_use]
pub(crate) fn pass_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 400_000_000,
        ..RunConfig::default()
    }
}

/// Converts a length to `u32` or returns a structured `RuntimeError`.
pub(crate) fn u32_len(len: usize, ctx: &str) -> Result<u32, RuntimeError> {
    u32::try_from(len).map_err(|_| RuntimeError::Wasmtime(format!("{ctx}: length exceeds u32")))
}

/// Invokes a self-hosted `.wasm` export returning a `bytes` buffer.
pub(crate) fn call_wasm_bytes(
    wasm: &[u8],
    fn_name: &str,
    prefix: &[i64],
    inputs: &[&[u8]],
    extra: &[i64],
) -> Result<Vec<u8>, RuntimeError> {
    let bufs: Vec<(&[u8], u32)> = inputs
        .iter()
        .map(|s| u32_len(s.len(), fn_name).map(|l| (*s, l)))
        .collect::<Result<_, _>>()?;
    run_wasm_with_raw_bufs(
        wasm,
        fn_name,
        prefix,
        &bufs,
        extra,
        OutputKind::Bytes,
        &pass_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| RuntimeError::Wasmtime(format!("{fn_name} returned no bytes")))
}

/// Splits a 1-byte status-framed payload (`ok_tag` -> `Ok(rest)`, `err_tag` -> `Err(utf8(rest))`).
pub(crate) fn split_status_frame<'a>(
    ctx: &str,
    raw: &'a [u8],
    ok_tag: u8,
    err_tag: u8,
) -> Result<Result<&'a [u8], String>, RuntimeError> {
    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(format!("{ctx}: empty output")));
    };
    if tag == ok_tag {
        Ok(Ok(rest))
    } else if tag == err_tag {
        let msg = String::from_utf8(rest.to_vec())
            .map_err(|e| RuntimeError::Wasmtime(format!("{ctx}: bad UTF-8: {e}")))?;
        Ok(Err(msg))
    } else {
        Err(RuntimeError::Wasmtime(format!("{ctx}: bad status {tag}")))
    }
}

/// Checked little-endian TLV byte-stream cursor.
pub(crate) struct TlvReader<'a> {
    data: &'a [u8],
    pos: usize,
    ctx: &'a str,
}

impl<'a> TlvReader<'a> {
    #[must_use]
    pub(crate) const fn new(data: &'a [u8], ctx: &'a str) -> Self {
        Self { data, pos: 0, ctx }
    }

    #[must_use]
    pub(crate) const fn pos(&self) -> usize {
        self.pos
    }

    #[must_use]
    pub(crate) const fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    #[must_use]
    pub(crate) fn rest(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], RuntimeError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| RuntimeError::Wasmtime(format!("{}: offset overflow", self.ctx)))?;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| RuntimeError::Wasmtime(format!("{}: truncated payload", self.ctx)))?;
        self.pos = end;
        Ok(slice)
    }

    pub(crate) fn read_u8(&mut self) -> Result<u8, RuntimeError> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn read_u16(&mut self) -> Result<usize, RuntimeError> {
        let s = self.take(2)?;
        Ok(usize::from(u16::from_le_bytes([s[0], s[1]])))
    }

    pub(crate) fn read_u32(&mut self) -> Result<usize, RuntimeError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
    }

    pub(crate) fn read_i64(&mut self) -> Result<i64, RuntimeError> {
        let s = self.take(8)?;
        Ok(i64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, RuntimeError> {
        let s = self.take(8)?;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    pub(crate) fn read_bytes(&mut self) -> Result<Vec<u8>, RuntimeError> {
        let len = self.read_u32()?;
        Ok(self.take(len)?.to_vec())
    }

    pub(crate) fn read_str(&mut self) -> Result<String, RuntimeError> {
        let len = self.read_u32()?;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| RuntimeError::Wasmtime(format!("{}: invalid UTF-8", self.ctx)))
    }

    pub(crate) fn read_u16_str(&mut self) -> Result<String, RuntimeError> {
        let len = self.read_u16()?;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| RuntimeError::Wasmtime(format!("{}: invalid UTF-8", self.ctx)))
    }

    pub(crate) fn read_str_list(&mut self) -> Result<Vec<String>, RuntimeError> {
        let count = self.read_u32()?;
        let mut out = Vec::with_capacity(count.min(self.remaining() / 4));
        for _ in 0..count {
            out.push(self.read_str()?);
        }
        Ok(out)
    }

    pub(crate) fn expect_eof(&self) -> Result<(), RuntimeError> {
        if self.pos != self.data.len() {
            return Err(RuntimeError::Wasmtime(format!(
                "{}: trailing bytes",
                self.ctx
            )));
        }
        Ok(())
    }
}

/// Little-endian TLV byte-stream builder.
pub(crate) struct TlvWriter(Vec<u8>);

impl TlvWriter {
    #[must_use]
    pub(crate) fn with_capacity(cap: usize) -> Self {
        Self(Vec::with_capacity(cap))
    }

    pub(crate) fn push_u8(&mut self, v: u8) {
        self.0.push(v);
    }

    pub(crate) fn push_u16(&mut self, v: usize) {
        self.0
            .extend_from_slice(&u16::try_from(v).unwrap_or(u16::MAX).to_le_bytes());
    }

    pub(crate) fn push_u16_raw(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn push_u32(&mut self, v: usize) {
        self.0
            .extend_from_slice(&u32::try_from(v).unwrap_or(u32::MAX).to_le_bytes());
    }

    pub(crate) fn push_i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn push_u16_str(&mut self, s: &str) {
        let len = u16::try_from(s.len()).unwrap_or(u16::MAX);
        self.0.extend_from_slice(&len.to_le_bytes());
        self.0.extend_from_slice(&s.as_bytes()[..usize::from(len)]);
    }

    pub(crate) fn push_u32_str(&mut self, s: &str) {
        self.push_u32_bytes(s.as_bytes());
    }

    pub(crate) fn push_u32_bytes(&mut self, bytes: &[u8]) {
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        self.0.extend_from_slice(&len.to_le_bytes());
        self.0.extend_from_slice(&bytes[..len as usize]);
    }

    pub(crate) fn push_raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    pub(crate) fn push_str_list(&mut self, items: &[&str]) {
        self.push_u32(items.len());
        for s in items {
            self.push_u32_str(s);
        }
    }

    pub(crate) fn push_int_consts(&mut self, int_consts: &[(&str, i64)]) {
        self.push_u32(int_consts.len());
        for (name, val) in int_consts {
            self.push_u16_str(name);
            self.push_i64(*val);
        }
    }

    #[must_use]
    pub(crate) fn into_vec(self) -> Vec<u8> {
        self.0
    }
}
