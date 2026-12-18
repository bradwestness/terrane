//! Shared checked binary TLV reader/writer and status-frame helpers.

use crate::wasm::runtime::RuntimeError;
use std::collections::BTreeMap;

pub(crate) fn rt_err(msg: impl Into<String>) -> RuntimeError {
    RuntimeError::Wasmtime(msg.into())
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
pub struct TlvReader<'a> {
    data: &'a [u8],
    pos: usize,
    ctx: &'a str,
}

impl<'a> TlvReader<'a> {
    /// Creates a new cursor over `data` tagged with `ctx` for diagnostics.
    #[must_use]
    pub const fn new(data: &'a [u8], ctx: &'a str) -> Self {
        Self { data, pos: 0, ctx }
    }

    /// Returns the number of unread bytes remaining.
    #[must_use]
    pub const fn remaining(&self) -> usize {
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

    /// Reads one unsigned byte.
    pub fn read_u8(&mut self) -> Result<u8, RuntimeError> {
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
        Ok(i64::from_le_bytes(
            self.take(8)?.try_into().unwrap_or([0; 8]),
        ))
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, RuntimeError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().unwrap_or([0; 8]),
        ))
    }

    pub(crate) fn read_bytes(&mut self) -> Result<Vec<u8>, RuntimeError> {
        let len = self.read_u32()?;
        Ok(self.take(len)?.to_vec())
    }

    fn read_utf8(&mut self, len: usize) -> Result<String, RuntimeError> {
        std::str::from_utf8(self.take(len)?)
            .map(str::to_owned)
            .map_err(|_| rt_err(format!("{}: invalid UTF-8", self.ctx)))
    }

    /// Reads a `u32` length-prefixed UTF-8 string.
    pub fn read_str(&mut self) -> Result<String, RuntimeError> {
        let len = self.read_u32()?;
        self.read_utf8(len)
    }

    pub(crate) fn read_opt_str(&mut self) -> Result<Option<String>, RuntimeError> {
        (self.read_u8()? != 0).then(|| self.read_str()).transpose()
    }

    pub(crate) fn read_u16_str(&mut self) -> Result<String, RuntimeError> {
        let len = self.read_u16()?;
        self.read_utf8(len)
    }

    pub(crate) fn read_list<T>(
        &mut self,
        max: usize,
        mut f: impl FnMut(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<Vec<T>, RuntimeError> {
        let count = self.read_u32()?;
        if count > max {
            return Err(RuntimeError::Wasmtime(format!(
                "{}: list count {count} exceeds limit {max}",
                self.ctx
            )));
        }
        let mut out = Vec::with_capacity(count.min(self.remaining()));
        for _ in 0..count {
            out.push(f(self)?);
        }
        Ok(out)
    }

    pub(crate) fn read_vec<T>(
        &mut self,
        f: impl FnMut(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<Vec<T>, RuntimeError> {
        self.read_list(usize::MAX, f)
    }

    /// Reads a `u32` count followed by that many `u32` length-prefixed UTF-8 strings.
    pub fn read_str_list(&mut self) -> Result<Vec<String>, RuntimeError> {
        self.read_vec(Self::read_str)
    }

    pub(crate) fn read_str_map(&mut self) -> Result<BTreeMap<String, String>, RuntimeError> {
        let count = self.read_u32()?;
        let mut out = BTreeMap::new();
        for _ in 0..count {
            out.insert(self.read_str()?, self.read_str()?);
        }
        Ok(out)
    }

    pub(crate) fn read_bytes_map(
        &mut self,
        max: usize,
    ) -> Result<BTreeMap<String, Vec<u8>>, RuntimeError> {
        let count = self.read_u32()?;
        if count > max {
            return Err(RuntimeError::Wasmtime(format!(
                "{}: map count {count} exceeds limit",
                self.ctx
            )));
        }
        let mut out = BTreeMap::new();
        for _ in 0..count {
            out.insert(self.read_str()?, self.read_bytes()?);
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
pub struct TlvWriter(Vec<u8>);

impl TlvWriter {
    /// Creates a new builder with preallocated capacity `cap`.
    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        Self(Vec::with_capacity(cap))
    }

    /// Appends one unsigned byte.
    pub fn push_u8(&mut self, v: u8) {
        self.0.push(v);
    }

    pub(crate) fn push_u16_raw(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    /// Appends a little-endian `u32`.
    pub fn push_u32(&mut self, v: usize) {
        self.0
            .extend_from_slice(&u32::try_from(v).unwrap_or(u32::MAX).to_le_bytes());
    }

    /// Appends a little-endian `i64`.
    pub fn push_i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    /// Appends a little-endian `u64`.
    pub fn push_u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn push_u16_str(&mut self, s: &str) {
        let len = u16::try_from(s.len()).unwrap_or(u16::MAX);
        self.0.extend_from_slice(&len.to_le_bytes());
        self.0.extend_from_slice(&s.as_bytes()[..usize::from(len)]);
    }

    /// Appends a `u32` length-prefixed UTF-8 string.
    pub fn push_u32_str(&mut self, s: &str) {
        self.push_u32_bytes(s.as_bytes());
    }

    pub(crate) fn push_u32_bytes(&mut self, bytes: &[u8]) {
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        self.0.extend_from_slice(&len.to_le_bytes());
        self.0.extend_from_slice(&bytes[..len as usize]);
    }

    pub(crate) fn push_str_list(&mut self, items: &[String]) {
        self.push_u32(items.len());
        for s in items {
            self.push_u32_str(s);
        }
    }

    pub(crate) fn push_str_pairs<S: AsRef<str>, V: AsRef<str>>(
        &mut self,
        pairs: impl ExactSizeIterator<Item = (S, V)>,
    ) {
        self.push_u32(pairs.len());
        for (k, v) in pairs {
            self.push_u32_str(k.as_ref());
            self.push_u32_str(v.as_ref());
        }
    }

    pub(crate) fn push_bytes_map(&mut self, map: &BTreeMap<String, Vec<u8>>) {
        self.push_u32(map.len());
        for (k, v) in map {
            self.push_u32_str(k);
            self.push_u32_bytes(v);
        }
    }

    pub(crate) fn push_raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Consumes the builder and returns the encoded byte buffer.
    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

pub(crate) fn encode_err_frame(msg: &str) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(5 + msg.len());
    w.push_u8(1);
    w.push_u32_str(msg);
    w.into_vec()
}
