//! Low-level WebAssembly Component Model section builder (`CompBuilder`) tracking
//! component type, function, core-module, core-instance, and alias index spaces.

use crate::wasm::component_abi::{
    COMPONENT_PREAMBLE, CabType, write_name, write_s32_leb, write_section, write_u32_leb,
};
use std::collections::{BTreeMap, BTreeSet};

const SEC_CORE_MODULE: u8 = 1;
const SEC_CORE_INSTANCE: u8 = 2;
const SEC_ALIAS: u8 = 6;
const SEC_TYPE: u8 = 7;
const SEC_CANON: u8 = 8;
const SEC_IMPORT: u8 = 10;
const SEC_EXPORT: u8 = 11;

#[derive(Debug, Clone, Copy)]
enum ValTypeRef {
    Prim(u8),
    Defined(u32),
}

impl ValTypeRef {
    fn encode(self, out: &mut Vec<u8>) {
        match self {
            Self::Prim(b) => out.push(b),
            Self::Defined(idx) => write_s32_leb(out, i32::try_from(idx).unwrap_or(0)),
        }
    }
}

pub(crate) struct CompBuilder {
    pub(crate) bytes: Vec<u8>,
    core_mods: u32,
    core_insts: u32,
    core_funcs: u32,
    core_mems: u32,
    core_tables: u32,
    core_globals: u32,
    comp_types: u32,
    comp_funcs: u32,
    list_u8_ty: Option<u32>,
    list_s64_ty: Option<u32>,
    nominal_tys: BTreeMap<String, u32>,
    reserved_export_names: BTreeSet<String>,
}

impl CompBuilder {
    pub(crate) fn new(reserved_export_names: BTreeSet<String>) -> Self {
        Self {
            bytes: COMPONENT_PREAMBLE.to_vec(),
            core_mods: 0,
            core_insts: 0,
            core_funcs: 0,
            core_mems: 0,
            core_tables: 0,
            core_globals: 0,
            comp_types: 0,
            comp_funcs: 0,
            list_u8_ty: None,
            list_s64_ty: None,
            nominal_tys: BTreeMap::new(),
            reserved_export_names,
        }
    }

    pub(crate) fn emit_core_module(&mut self, wasm: &[u8]) -> u32 {
        write_section(&mut self.bytes, SEC_CORE_MODULE, wasm);
        let id = self.core_mods;
        self.core_mods += 1;
        id
    }

    pub(crate) fn emit_core_instantiate(&mut self, mod_idx: u32, args: &[(&str, u32)]) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        write_u32_leb(&mut sec, mod_idx);
        write_u32_leb(&mut sec, u32::try_from(args.len()).unwrap_or(0));
        for &(name, inst_idx) in args {
            write_name(&mut sec, name);
            sec.push(0x12);
            write_u32_leb(&mut sec, inst_idx);
        }
        write_section(&mut self.bytes, SEC_CORE_INSTANCE, &sec);
        let id = self.core_insts;
        self.core_insts += 1;
        id
    }

    pub(crate) fn emit_core_inline_instance(&mut self, exports: &[(&str, u8, u32)]) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x01);
        write_u32_leb(&mut sec, u32::try_from(exports.len()).unwrap_or(0));
        for &(name, kind, idx) in exports {
            write_name(&mut sec, name);
            sec.push(kind);
            write_u32_leb(&mut sec, idx);
        }
        write_section(&mut self.bytes, SEC_CORE_INSTANCE, &sec);
        let id = self.core_insts;
        self.core_insts += 1;
        id
    }

    pub(crate) fn emit_alias_core_export(
        &mut self,
        core_sort: u8,
        inst_idx: u32,
        name: &str,
    ) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        sec.push(core_sort);
        sec.push(0x01);
        write_u32_leb(&mut sec, inst_idx);
        write_name(&mut sec, name);
        write_section(&mut self.bytes, SEC_ALIAS, &sec);
        match core_sort {
            0x00 => {
                let id = self.core_funcs;
                self.core_funcs += 1;
                id
            }
            0x01 => {
                let id = self.core_tables;
                self.core_tables += 1;
                id
            }
            0x02 => {
                let id = self.core_mems;
                self.core_mems += 1;
                id
            }
            0x03 => {
                let id = self.core_globals;
                self.core_globals += 1;
                id
            }
            _ => 0,
        }
    }

    fn emit_type_entry(&mut self, body: &[u8]) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.extend_from_slice(body);
        write_section(&mut self.bytes, SEC_TYPE, &sec);
        let id = self.comp_types;
        self.comp_types += 1;
        id
    }

    fn emit_export_type(&mut self, wit_name: &str, ty_idx: u32) -> u32 {
        let mut export_name = wit_name.to_owned();
        while self.reserved_export_names.contains(&export_name) {
            export_name.push_str("-type");
        }
        self.reserved_export_names.insert(export_name.clone());
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        write_name(&mut sec, &export_name);
        sec.push(0x03);
        write_u32_leb(&mut sec, ty_idx);
        sec.push(0x00);
        write_section(&mut self.bytes, SEC_EXPORT, &sec);
        let id = self.comp_types;
        self.comp_types += 1;
        id
    }

    fn intern_valtype(&mut self, ty: &CabType) -> ValTypeRef {
        match ty {
            CabType::Bool | CabType::Unit => ValTypeRef::Prim(0x7F),
            CabType::S32 => ValTypeRef::Prim(0x7A),
            CabType::S64 => ValTypeRef::Prim(0x78),
            CabType::ListU8 => {
                if let Some(id) = self.list_u8_ty {
                    return ValTypeRef::Defined(id);
                }
                let id = self.emit_type_entry(&[0x70, 0x7D]);
                self.list_u8_ty = Some(id);
                ValTypeRef::Defined(id)
            }
            CabType::ListS64 => {
                if let Some(id) = self.list_s64_ty {
                    return ValTypeRef::Defined(id);
                }
                let id = self.emit_type_entry(&[0x70, 0x78]);
                self.list_s64_ty = Some(id);
                ValTypeRef::Defined(id)
            }
            CabType::Record {
                ir_name,
                wit_name,
                fields,
                ..
            } => {
                if let Some(&id) = self.nominal_tys.get(ir_name) {
                    return ValTypeRef::Defined(id);
                }
                let field_refs: Vec<(String, ValTypeRef)> = fields
                    .iter()
                    .map(|(fnm, fty)| (fnm.clone(), self.intern_valtype(fty)))
                    .collect();
                let mut body = vec![0x72];
                write_u32_leb(&mut body, u32::try_from(field_refs.len()).unwrap_or(0));
                for (fnm, vref) in &field_refs {
                    write_name(&mut body, fnm);
                    vref.encode(&mut body);
                }
                let raw_id = self.emit_type_entry(&body);
                let exp_id = self.emit_export_type(wit_name, raw_id);
                self.nominal_tys.insert(ir_name.clone(), exp_id);
                ValTypeRef::Defined(exp_id)
            }
            CabType::Enum {
                ir_name,
                wit_name,
                cases,
            } => {
                if let Some(&id) = self.nominal_tys.get(ir_name) {
                    return ValTypeRef::Defined(id);
                }
                let mut body = vec![0x6D];
                write_u32_leb(&mut body, u32::try_from(cases.len()).unwrap_or(0));
                for c in cases {
                    write_name(&mut body, c);
                }
                let raw_id = self.emit_type_entry(&body);
                let exp_id = self.emit_export_type(wit_name, raw_id);
                self.nominal_tys.insert(ir_name.clone(), exp_id);
                ValTypeRef::Defined(exp_id)
            }
            CabType::Variant {
                ir_name,
                wit_name,
                cases,
                ..
            } => self.intern_variant(ir_name, wit_name, cases),
        }
    }

    fn intern_variant(
        &mut self,
        ir_name: &str,
        wit_name: &str,
        cases: &[(String, Vec<CabType>)],
    ) -> ValTypeRef {
        if let Some(&id) = self.nominal_tys.get(ir_name) {
            return ValTypeRef::Defined(id);
        }
        let mut encoded_cases: Vec<(String, Option<ValTypeRef>)> = Vec::with_capacity(cases.len());
        for (cname, pfields) in cases {
            let payload_ref = match pfields.as_slice() {
                [] => None,
                [single] => Some(self.intern_valtype(single)),
                many => {
                    let elem_refs: Vec<ValTypeRef> =
                        many.iter().map(|t| self.intern_valtype(t)).collect();
                    let mut tbody = vec![0x6F];
                    write_u32_leb(&mut tbody, u32::try_from(elem_refs.len()).unwrap_or(0));
                    for er in elem_refs {
                        er.encode(&mut tbody);
                    }
                    Some(ValTypeRef::Defined(self.emit_type_entry(&tbody)))
                }
            };
            encoded_cases.push((cname.clone(), payload_ref));
        }
        let mut body = vec![0x71];
        write_u32_leb(&mut body, u32::try_from(encoded_cases.len()).unwrap_or(0));
        for (cname, pref) in encoded_cases {
            write_name(&mut body, &cname);
            if let Some(vr) = pref {
                body.push(0x01);
                vr.encode(&mut body);
            } else {
                body.push(0x00);
            }
            body.push(0x00);
        }
        let raw_id = self.emit_type_entry(&body);
        let exp_id = self.emit_export_type(wit_name, raw_id);
        self.nominal_tys.insert(ir_name.to_owned(), exp_id);
        ValTypeRef::Defined(exp_id)
    }

    pub(crate) fn emit_func_type(&mut self, params: &[(String, CabType)], ret: &CabType) -> u32 {
        let p_refs: Vec<(String, ValTypeRef)> = params
            .iter()
            .filter(|(_, t)| *t != CabType::Unit)
            .map(|(nm, ty)| (nm.clone(), self.intern_valtype(ty)))
            .collect();
        let r_ref = if *ret == CabType::Unit {
            None
        } else {
            Some(self.intern_valtype(ret))
        };
        let mut body = vec![0x40];
        write_u32_leb(&mut body, u32::try_from(p_refs.len()).unwrap_or(0));
        for (nm, vr) in &p_refs {
            write_name(&mut body, nm);
            vr.encode(&mut body);
        }
        if let Some(rr) = r_ref {
            body.push(0x00);
            rr.encode(&mut body);
        } else {
            body.push(0x01);
            body.push(0x00);
        }
        self.emit_type_entry(&body)
    }

    pub(crate) fn emit_import_func(&mut self, wit_name: &str, func_ty_idx: u32) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        write_name(&mut sec, wit_name);
        sec.push(0x01);
        write_u32_leb(&mut sec, func_ty_idx);
        write_section(&mut self.bytes, SEC_IMPORT, &sec);
        let id = self.comp_funcs;
        self.comp_funcs += 1;
        id
    }

    pub(crate) fn emit_canon_lower(
        &mut self,
        comp_fn_idx: u32,
        mem_idx: Option<u32>,
        realloc_idx: Option<u32>,
    ) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x01);
        sec.push(0x00);
        write_u32_leb(&mut sec, comp_fn_idx);
        let mut opts = Vec::new();
        if let Some(m) = mem_idx {
            opts.push((0x03u8, m));
        }
        if let Some(r) = realloc_idx {
            opts.push((0x04u8, r));
        }
        write_u32_leb(&mut sec, u32::try_from(opts.len()).unwrap_or(0));
        for (tag, val) in opts {
            sec.push(tag);
            write_u32_leb(&mut sec, val);
        }
        write_section(&mut self.bytes, SEC_CANON, &sec);
        let id = self.core_funcs;
        self.core_funcs += 1;
        id
    }

    pub(crate) fn emit_canon_lift(
        &mut self,
        core_fn_idx: u32,
        func_ty_idx: u32,
        mem_idx: Option<u32>,
        realloc_idx: Option<u32>,
    ) -> u32 {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        sec.push(0x00);
        write_u32_leb(&mut sec, core_fn_idx);
        let mut opts = Vec::new();
        if let Some(m) = mem_idx {
            opts.push((0x03u8, m));
        }
        if let Some(r) = realloc_idx {
            opts.push((0x04u8, r));
        }
        write_u32_leb(&mut sec, u32::try_from(opts.len()).unwrap_or(0));
        for (tag, val) in opts {
            sec.push(tag);
            write_u32_leb(&mut sec, val);
        }
        write_u32_leb(&mut sec, func_ty_idx);
        write_section(&mut self.bytes, SEC_CANON, &sec);
        let id = self.comp_funcs;
        self.comp_funcs += 1;
        id
    }

    pub(crate) fn emit_export_func(&mut self, wit_name: &str, comp_fn_idx: u32) {
        let mut sec = Vec::new();
        write_u32_leb(&mut sec, 1);
        sec.push(0x00);
        write_name(&mut sec, wit_name);
        sec.push(0x01);
        write_u32_leb(&mut sec, comp_fn_idx);
        sec.push(0x00);
        write_section(&mut self.bytes, SEC_EXPORT, &sec);
        // Component Model spec: every export allocates a new index in its sort's index space.
        self.comp_funcs += 1;
    }
}
