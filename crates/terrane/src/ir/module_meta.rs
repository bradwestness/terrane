//! Thin TLV decoder over self-hosted `cli.wasm::parse_module_meta` / `parse_function_meta`
//! (`plates/cli/spec/ir_meta.trn`) and canonical module printer for Terrane IR.

use crate::ir::ast::{
    ConstDef, Effect, EnumDef, FieldDef, Function, Module, Param, ParamMode, Span, StructDef, Type,
    VariantDef,
};
use crate::ir::sexpr::{SExpr, SExprError, format_sexpr};
use crate::wasm::tlv::TlvReader;
use std::collections::BTreeSet;
use thiserror::Error;

/// Errors produced when decoding module/function metadata from self-hosted `ir_meta`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// S-expression lexing or bracket-matching error.
    #[error(transparent)]
    SExpr(#[from] SExprError),
    /// Structural IR metadata error at a specific source location.
    #[error("parse error at {line}:{col}: {message}")]
    Syntax {
        /// 1-based line.
        line: usize,
        /// 1-based column.
        col: usize,
        /// Diagnostic message.
        message: String,
    },
}

fn tlv_err(e: impl std::fmt::Display) -> ParseError {
    ParseError::Syntax {
        line: 0,
        col: 0,
        message: e.to_string(),
    }
}

fn decode_type_name(tok: String) -> Type {
    match tok.as_str() {
        "i32" => Type::I32,
        "i64" => Type::I64,
        "f64" => Type::F64,
        "bool" => Type::Bool,
        "unit" => Type::Unit,
        "buf" => Type::Buf,
        "bytes" => Type::Bytes,
        _ => Type::Named(tok),
    }
}

fn decode_effect_mask(mask: u16) -> BTreeSet<Effect> {
    let bits: [(u16, Effect); 11] = [
        (1, Effect::Alloc),
        (2, Effect::Io),
        (4, Effect::Clock),
        (8, Effect::Rng),
        (16, Effect::Async),
        (32, Effect::Fs),
        (64, Effect::Http),
        (128, Effect::Db),
        (256, Effect::Net),
        (512, Effect::Smt),
        (1024, Effect::Wasm),
    ];
    let mut out = BTreeSet::new();
    for (bit, eff) in bits {
        if (mask & bit) != 0 {
            out.insert(eff);
        }
    }
    out
}

fn decode_header_status(r: &mut TlvReader<'_>) -> Result<(), ParseError> {
    match r.read_u8().map_err(tlv_err)? {
        0 => Ok(()),
        1 => {
            let line = r.read_u32().map_err(tlv_err)?;
            let col = r.read_u32().map_err(tlv_err)?;
            let message = r.read_str().map_err(tlv_err)?;
            Err(ParseError::Syntax { line, col, message })
        }
        2 => {
            let line = r.read_u32().map_err(tlv_err)?;
            let col = r.read_u32().map_err(tlv_err)?;
            Err(ParseError::SExpr(SExprError::UnexpectedClose { line, col }))
        }
        3 => {
            let line = r.read_u32().map_err(tlv_err)?;
            let col = r.read_u32().map_err(tlv_err)?;
            Err(ParseError::SExpr(SExprError::UnclosedList { line, col }))
        }
        other => Err(tlv_err(format!("unexpected ir_meta status tag {other}"))),
    }
}

fn decode_function_record(r: &mut TlvReader<'_>) -> Result<Function, ParseError> {
    let name = r.read_str().map_err(tlv_err)?;
    let span = Span::new(
        r.read_u32().map_err(tlv_err)?,
        r.read_u32().map_err(tlv_err)?,
    );
    let pcnt = r.read_u32().map_err(tlv_err)?;
    let mut params = Vec::with_capacity(pcnt.min(64));
    for _ in 0..pcnt {
        let mode = match r.read_u8().map_err(tlv_err)? {
            0 => ParamMode::Val,
            1 => ParamMode::Mv,
            2 => ParamMode::Mut,
            3 => ParamMode::Ref,
            m => return Err(tlv_err(format!("invalid param mode tag {m}"))),
        };
        let pname = r.read_str().map_err(tlv_err)?;
        let ty = decode_type_name(r.read_str().map_err(tlv_err)?);
        let pspan = Span::new(
            r.read_u32().map_err(tlv_err)?,
            r.read_u32().map_err(tlv_err)?,
        );
        params.push(Param {
            mode,
            name: pname,
            ty,
            span: pspan,
        });
    }
    let eff_mask = u16::try_from(r.read_u16().map_err(tlv_err)?).unwrap_or(0);
    let ret = decode_type_name(r.read_str().map_err(tlv_err)?);
    let contract_count = r.read_u32().map_err(tlv_err)?;
    let ccnt = r.read_u32().map_err(tlv_err)?;
    let mut callees = BTreeSet::new();
    for _ in 0..ccnt {
        callees.insert(r.read_str().map_err(tlv_err)?);
    }
    let canonical_src = r.read_str().map_err(tlv_err)?;
    Ok(Function {
        name,
        params,
        effects: decode_effect_mask(eff_mask),
        ret,
        canonical_src,
        callees,
        contract_count,
        span,
    })
}

/// Decodes a Terrane [`Module`] from the binary TLV emitted by `cli.wasm::parse_module_meta`.
pub fn decode_module_meta_tlv(raw: &[u8]) -> Result<Module, ParseError> {
    let mut r = TlvReader::new(raw, "parse_module_meta");
    decode_header_status(&mut r)?;
    let name = r.read_str().map_err(tlv_err)?;
    let scnt = r.read_u32().map_err(tlv_err)?;
    let mut structs = Vec::with_capacity(scnt.min(64));
    for _ in 0..scnt {
        let sname = r.read_str().map_err(tlv_err)?;
        let span = Span::new(
            r.read_u32().map_err(tlv_err)?,
            r.read_u32().map_err(tlv_err)?,
        );
        let fcnt = r.read_u32().map_err(tlv_err)?;
        let mut fields = Vec::with_capacity(fcnt.min(64));
        for _ in 0..fcnt {
            fields.push(FieldDef {
                name: r.read_str().map_err(tlv_err)?,
                ty: decode_type_name(r.read_str().map_err(tlv_err)?),
            });
        }
        structs.push(StructDef {
            name: sname,
            fields,
            span,
        });
    }
    let ecnt = r.read_u32().map_err(tlv_err)?;
    let mut enums = Vec::with_capacity(ecnt.min(64));
    for _ in 0..ecnt {
        let ename = r.read_str().map_err(tlv_err)?;
        let span = Span::new(
            r.read_u32().map_err(tlv_err)?,
            r.read_u32().map_err(tlv_err)?,
        );
        let vcnt = r.read_u32().map_err(tlv_err)?;
        let mut variants = Vec::with_capacity(vcnt.min(64));
        for _ in 0..vcnt {
            let vname = r.read_str().map_err(tlv_err)?;
            let tfcnt = r.read_u32().map_err(tlv_err)?;
            let mut fields = Vec::with_capacity(tfcnt.min(16));
            for _ in 0..tfcnt {
                fields.push(decode_type_name(r.read_str().map_err(tlv_err)?));
            }
            variants.push(VariantDef {
                name: vname,
                fields,
            });
        }
        enums.push(EnumDef {
            name: ename,
            variants,
            span,
        });
    }
    let ccnt = r.read_u32().map_err(tlv_err)?;
    let mut consts = Vec::with_capacity(ccnt.min(64));
    for _ in 0..ccnt {
        let cname = r.read_str().map_err(tlv_err)?;
        let ty = decode_type_name(r.read_str().map_err(tlv_err)?);
        let raw_value = r.read_str().map_err(tlv_err)?;
        let span = Span::new(
            r.read_u32().map_err(tlv_err)?,
            r.read_u32().map_err(tlv_err)?,
        );
        consts.push(ConstDef {
            name: cname,
            ty,
            raw_value,
            span,
        });
    }
    let fcnt = r.read_u32().map_err(tlv_err)?;
    let mut functions = Vec::with_capacity(fcnt.min(256));
    for _ in 0..fcnt {
        functions.push(decode_function_record(&mut r)?);
    }
    Ok(Module {
        name,
        structs,
        enums,
        consts,
        functions,
    })
}

/// Decodes a standalone Terrane [`Function`] from the binary TLV emitted by
/// `cli.wasm::parse_function_meta`.
pub fn decode_function_meta_tlv(raw: &[u8]) -> Result<Function, ParseError> {
    let mut r = TlvReader::new(raw, "parse_function_meta");
    decode_header_status(&mut r)?;
    decode_function_record(&mut r)
}

/// Formats a standalone [`Function`] canonically (comment- and whitespace-normalized).
#[must_use]
pub fn format_function(func: &Function) -> String {
    func.canonical_src.clone()
}

/// Formats an [`SExpr`] expression canonically.
#[must_use]
pub fn format_expr(expr: &SExpr) -> String {
    format_sexpr(expr)
}

/// Formats a complete [`Module`] canonically into Terrane S-expression source.
#[must_use]
pub fn format_module(module: &Module) -> String {
    let mut out = format!("(module {}", module.name);
    for c in &module.consts {
        out.push_str("\n  (const ");
        out.push_str(&c.name);
        out.push(' ');
        out.push_str(&c.ty.to_string());
        out.push(' ');
        out.push_str(&c.raw_value);
        out.push(')');
    }
    for s in &module.structs {
        out.push_str("\n  (struct ");
        out.push_str(&s.name);
        for f in &s.fields {
            out.push_str(" (field ");
            out.push_str(&f.name);
            out.push(' ');
            out.push_str(&f.ty.to_string());
            out.push(')');
        }
        out.push(')');
    }
    for e in &module.enums {
        out.push_str("\n  (enum ");
        out.push_str(&e.name);
        for v in &e.variants {
            out.push_str(" (variant ");
            out.push_str(&v.name);
            for ty in &v.fields {
                out.push(' ');
                out.push_str(&ty.to_string());
            }
            out.push(')');
        }
        out.push(')');
    }
    for f in &module.functions {
        out.push_str("\n  ");
        out.push_str(&format_function(f));
    }
    out.push(')');
    out
}
