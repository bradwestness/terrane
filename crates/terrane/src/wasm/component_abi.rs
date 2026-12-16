//! Canonical ABI layout engine, WIT naming helpers, and binary framing primitives
//! for Terrane's WebAssembly Component Model encoder and runtime.

use crate::ir::{EnumDef, Module as IrModule, StructDef, Type};
pub use crate::wasm::component_caps::{
    HostCapSpec, all_host_cap_specs, lookup_host_cap_by_core, lookup_host_cap_by_wit,
};
use crate::wasm::typed_val::classify_value_structs;
use std::collections::{BTreeMap, BTreeSet};

/// Standard 8-byte WebAssembly Component Model preamble (`\0asm`, version 13, layer 1).
pub const COMPONENT_PREAMBLE: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x0D, 0x00, 0x01, 0x00];

/// Canonical ABI maximum flattened parameter count before switching to indirect pointer passing.
pub const MAX_FLAT_PARAMS: usize = 16;

/// Canonical ABI maximum flattened result count before switching to `retptr` return-area passing.
pub const MAX_FLAT_RESULTS: usize = 1;

/// Returns `true` iff `bytes` begins with the WebAssembly Component Model preamble
/// (`\0asm\x0d\x00\x01\x00`).
#[must_use]
pub fn is_wasm_component(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == COMPONENT_PREAMBLE
}

/// Converts a Terrane identifier (`snake_case`, `PascalCase`, or namespaced `a/b::c`)
/// into a valid WIT kebab-case identifier matching `compiler/orchestrator::emit_wit`.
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

/// Core WebAssembly scalar value type used in Canonical ABI flattened signatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreValType {
    /// WebAssembly `i32` (`0x7F`).
    I32,
    /// WebAssembly `i64` (`0x7E`).
    I64,
}

impl CoreValType {
    /// Binary WebAssembly valtype encoding byte.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::I32 => 0x7F,
            Self::I64 => 0x7E,
        }
    }

    /// Canonical ABI `join` of two flat core value types across variant cases.
    #[must_use]
    pub const fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::I32, Self::I32) => Self::I32,
            _ => Self::I64,
        }
    }
}

/// Canonical ABI type representation for Terrane IR types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CabType {
    /// WIT `bool` (1 byte, flat `[I32]`).
    Bool,
    /// WIT `s32` (4 bytes, flat `[I32]`).
    S32,
    /// WIT `s64` (8 bytes, flat `[I64]`).
    S64,
    /// WIT empty result (`unit`).
    Unit,
    /// WIT `list<u8>` (8 bytes `(ptr, len)`, flat `[I32, I32]`).
    ListU8,
    /// WIT `list<s64>` (8 bytes `(ptr, len)`, flat `[I32, I32]`).
    ListS64,
    /// WIT `record` mapped from a Terrane `struct`.
    Record {
        /// Original Terrane struct name.
        ir_name: String,
        /// WIT kebab-case type name.
        wit_name: String,
        /// `true` iff lowered as a WebAssembly 2.0 multi-value struct in `wasm_emit`.
        is_value_struct: bool,
        /// Ordered fields `(wit_name, field_type)`.
        fields: Vec<(String, Self)>,
    },
    /// WIT `enum` mapped from an all-unit Terrane `enum`.
    Enum {
        /// Original Terrane enum name.
        ir_name: String,
        /// WIT kebab-case type name.
        wit_name: String,
        /// Ordered WIT kebab-case variant labels.
        cases: Vec<String>,
    },
    /// WIT `variant` mapped from a payload-carrying Terrane `enum`.
    Variant {
        /// Original Terrane enum name.
        ir_name: String,
        /// WIT kebab-case type name.
        wit_name: String,
        /// Total Terrane arena slots (`1 + max_payload_fields`).
        ir_slot_count: usize,
        /// Ordered cases `(wit_name, payload_fields)`.
        cases: Vec<(String, Vec<Self>)>,
    },
}

/// Memory size, alignment, and flattened representation of a [`CabType`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CabLayout {
    /// Canonical ABI byte size in linear memory.
    pub size: u32,
    /// Canonical ABI byte alignment in linear memory (`>= 1`).
    pub align: u32,
    /// Flattened core Wasm scalar types.
    pub flat: Vec<CoreValType>,
}

/// Rounds `offset` up to the next multiple of `align` (power of two >= 1).
#[must_use]
pub const fn align_to(offset: u32, align: u32) -> u32 {
    let a = if align == 0 { 1 } else { align };
    offset.div_ceil(a) * a
}

/// Canonical ABI discriminant width in bytes for `case_count` enum/variant cases.
#[must_use]
pub const fn discriminant_size(case_count: usize) -> u32 {
    if case_count <= 256 {
        1
    } else if case_count <= 65_536 {
        2
    } else {
        4
    }
}

/// Computes Canonical ABI `(field_offsets, total_size, total_align)` for an ordered list of types.
#[must_use]
pub fn tuple_layout(types: &[CabType]) -> (Vec<u32>, u32, u32) {
    let mut offsets = Vec::with_capacity(types.len());
    let mut cur = 0u32;
    let mut max_align = 1u32;
    for ty in types {
        let lay = ty.layout();
        max_align = max_align.max(lay.align);
        let off = align_to(cur, lay.align);
        offsets.push(off);
        cur = off + lay.size;
    }
    let total = align_to(cur, max_align);
    (offsets, total, max_align)
}

impl CabType {
    /// Computes Canonical ABI size, alignment, and flattened core types.
    #[must_use]
    pub fn layout(&self) -> CabLayout {
        match self {
            Self::Bool => CabLayout {
                size: 1,
                align: 1,
                flat: vec![CoreValType::I32],
            },
            Self::S32 => CabLayout {
                size: 4,
                align: 4,
                flat: vec![CoreValType::I32],
            },
            Self::S64 => CabLayout {
                size: 8,
                align: 8,
                flat: vec![CoreValType::I64],
            },
            Self::Unit => CabLayout {
                size: 0,
                align: 1,
                flat: Vec::new(),
            },
            Self::ListU8 | Self::ListS64 => CabLayout {
                size: 8,
                align: 4,
                flat: vec![CoreValType::I32, CoreValType::I32],
            },
            Self::Record { fields, .. } => {
                let field_tys: Vec<Self> = fields.iter().map(|(_, t)| t.clone()).collect();
                let (_, size, align) = tuple_layout(&field_tys);
                let mut flat = Vec::new();
                for t in &field_tys {
                    flat.extend(t.layout().flat);
                }
                CabLayout { size, align, flat }
            }
            Self::Enum { cases, .. } => {
                let d = discriminant_size(cases.len());
                CabLayout {
                    size: d,
                    align: d,
                    flat: vec![CoreValType::I32],
                }
            }
            Self::Variant { cases, .. } => {
                let disc = discriminant_size(cases.len());
                let mut max_p_align = 1u32;
                let mut max_p_size = 0u32;
                let mut joined: Vec<CoreValType> = Vec::new();
                for (_, payload) in cases {
                    if payload.is_empty() {
                        continue;
                    }
                    let (_, p_size, p_align) = tuple_layout(payload);
                    max_p_align = max_p_align.max(p_align);
                    max_p_size = max_p_size.max(p_size);
                    let mut case_flat = Vec::new();
                    for p in payload {
                        case_flat.extend(p.layout().flat);
                    }
                    for (idx, ft) in case_flat.into_iter().enumerate() {
                        if idx < joined.len() {
                            joined[idx] = joined[idx].join(ft);
                        } else {
                            joined.push(ft);
                        }
                    }
                }
                let payload_off = align_to(disc, max_p_align);
                let align = disc.max(max_p_align);
                let size = align_to(payload_off + max_p_size, align);
                let mut flat = Vec::with_capacity(1 + joined.len());
                flat.push(CoreValType::I32);
                flat.extend(joined);
                CabLayout { size, align, flat }
            }
        }
    }

    /// Returns `true` iff lifting or lowering this type requires guest `memory` / `cabi_realloc`.
    #[must_use]
    pub fn uses_memory(&self) -> bool {
        match self {
            Self::ListU8 | Self::ListS64 => true,
            Self::Record { fields, .. } => fields.iter().any(|(_, t)| t.uses_memory()),
            Self::Variant { cases, .. } => {
                cases.iter().any(|(_, ps)| ps.iter().any(Self::uses_memory))
            }
            Self::Bool | Self::S32 | Self::S64 | Self::Unit | Self::Enum { .. } => false,
        }
    }
}

/// Resolves Terrane IR [`Type`] definitions into [`CabType`] using unified value-struct classification.
pub struct CabTypeResolver<'a> {
    structs: BTreeMap<&'a str, &'a StructDef>,
    enums: BTreeMap<&'a str, &'a EnumDef>,
    val_structs: BTreeSet<&'a str>,
}

impl<'a> CabTypeResolver<'a> {
    /// Creates a type resolver for `module_ir`.
    #[must_use]
    pub fn new(module_ir: &'a IrModule) -> Self {
        Self {
            structs: module_ir
                .structs
                .iter()
                .map(|s| (s.name.as_str(), s))
                .collect(),
            enums: module_ir
                .enums
                .iter()
                .map(|e| (e.name.as_str(), e))
                .collect(),
            val_structs: classify_value_structs(module_ir),
        }
    }

    /// Resolves `ty` into its Canonical ABI representation.
    pub fn resolve(&self, ty: &Type) -> Result<CabType, String> {
        self.resolve_inner(ty, 0)
    }

    fn resolve_inner(&self, ty: &Type, depth: usize) -> Result<CabType, String> {
        if depth > 16 {
            return Err(format!("recursive type cycle while resolving '{ty}'"));
        }
        match ty {
            Type::I64 => Ok(CabType::S64),
            Type::I32 => Ok(CabType::S32),
            Type::Bool => Ok(CabType::Bool),
            Type::Unit => Ok(CabType::Unit),
            Type::Bytes => Ok(CabType::ListU8),
            Type::Buf => Ok(CabType::ListS64),
            Type::F64 => Err("f64 is not supported in Terrane Component Model exports".to_owned()),
            Type::Named(name) => {
                if let Some(st) = self.structs.get(name.as_str()) {
                    let mut fields = Vec::with_capacity(st.fields.len());
                    for f in &st.fields {
                        fields.push((to_wit_kebab(&f.name), self.resolve_inner(&f.ty, depth + 1)?));
                    }
                    return Ok(CabType::Record {
                        ir_name: st.name.clone(),
                        wit_name: to_wit_kebab(&st.name),
                        is_value_struct: self.val_structs.contains(st.name.as_str()),
                        fields,
                    });
                }
                if let Some(en) = self.enums.get(name.as_str()) {
                    if !en.has_payload() {
                        return Ok(CabType::Enum {
                            ir_name: en.name.clone(),
                            wit_name: to_wit_kebab(&en.name),
                            cases: en.variants.iter().map(|v| to_wit_kebab(&v.name)).collect(),
                        });
                    }
                    let mut cases = Vec::with_capacity(en.variants.len());
                    for v in &en.variants {
                        let mut p = Vec::with_capacity(v.fields.len());
                        for fty in &v.fields {
                            p.push(self.resolve_inner(fty, depth + 1)?);
                        }
                        cases.push((to_wit_kebab(&v.name), p));
                    }
                    return Ok(CabType::Variant {
                        ir_name: en.name.clone(),
                        wit_name: to_wit_kebab(&en.name),
                        ir_slot_count: en.slot_count(),
                        cases,
                    });
                }
                Err(format!("unknown named IR type '{name}'"))
            }
        }
    }
}

/// Appends an unsigned 32-bit LEB128 integer to `out`.
pub fn write_u32_leb(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let mut byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if v == 0 {
            break;
        }
    }
}

/// Appends a signed 32-bit LEB128 integer to `out`.
pub fn write_s32_leb(out: &mut Vec<u8>, mut v: i32) {
    loop {
        let byte = u8::try_from(v & 0x7F).unwrap_or(0);
        v >>= 7;
        let done = (v == 0 && (byte & 0x40) == 0) || (v == -1 && (byte & 0x40) != 0);
        if done {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
}

/// Appends a UTF-8 length-prefixed WebAssembly name string to `out`.
pub fn write_name(out: &mut Vec<u8>, s: &str) {
    write_u32_leb(out, u32::try_from(s.len()).unwrap_or(0));
    out.extend_from_slice(s.as_bytes());
}

/// Appends a WebAssembly section `(id, payload)` to `out`.
pub fn write_section(out: &mut Vec<u8>, id: u8, payload: &[u8]) {
    out.push(id);
    write_u32_leb(out, u32::try_from(payload.len()).unwrap_or(0));
    out.extend_from_slice(payload);
}
