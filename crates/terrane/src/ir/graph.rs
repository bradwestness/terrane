//! BLAKE3 content-addressed semantic graph store, `cli.wasm::parse_*_meta` TLV decoders,
//! and canonical module printer for Terrane IR.

use crate::ir::types::{
    ConstDef, EnumDef, FieldDef, Function, Module, Param, ParamMode, Span, StructDef, Type,
    VariantDef,
};
use crate::wasm::RuntimeError;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{WasmArg, call_cli_framed_default};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// Syntax error returned while parsing raw S-expressions.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SExprError {
    /// Encountered `)` with no matching `(`.
    #[error("unexpected ')' at {line}:{col}")]
    UnexpectedClose {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        col: usize,
    },
    /// Reached EOF with an open `(`.
    #[error("unclosed '(' opened at {line}:{col}")]
    UnclosedList {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        col: usize,
    },
}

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

fn read_span(r: &mut TlvReader<'_>) -> Result<Span, RuntimeError> {
    Ok(Span::new(r.read_u32()?, r.read_u32()?))
}

fn decode_header_status(r: &mut TlvReader<'_>) -> Result<(), ParseError> {
    match r.read_u8().map_err(tlv_err)? {
        0 => Ok(()),
        1 => Err(ParseError::Syntax {
            line: r.read_u32().map_err(tlv_err)?,
            col: r.read_u32().map_err(tlv_err)?,
            message: r.read_str().map_err(tlv_err)?,
        }),
        2 => Err(ParseError::SExpr(SExprError::UnexpectedClose {
            line: r.read_u32().map_err(tlv_err)?,
            col: r.read_u32().map_err(tlv_err)?,
        })),
        3 => Err(ParseError::SExpr(SExprError::UnclosedList {
            line: r.read_u32().map_err(tlv_err)?,
            col: r.read_u32().map_err(tlv_err)?,
        })),
        other => Err(tlv_err(format!("unexpected ir_meta status tag {other}"))),
    }
}

fn decode_fn_inner(r: &mut TlvReader<'_>) -> Result<Function, RuntimeError> {
    let (name, span, pcnt) = (r.read_str()?, read_span(r)?, r.read_u32()?);
    let mut params = Vec::with_capacity(pcnt.min(64));
    for _ in 0..pcnt {
        let mode = match r.read_u8()? {
            0 => ParamMode::Val,
            1 => ParamMode::Mv,
            2 => ParamMode::Mut,
            3 => ParamMode::Ref,
            m => {
                return Err(RuntimeError::Wasmtime(format!(
                    "invalid param mode tag {m}"
                )));
            }
        };
        params.push(Param {
            mode,
            name: r.read_str()?,
            ty: Type::from_name(r.read_str()?),
            span: read_span(r)?,
        });
    }
    let eff_mask = u16::try_from(r.read_u16()?).unwrap_or(0);
    let ret = Type::from_name(r.read_str()?);
    let contract_count = r.read_u32()?;
    let callees = r.read_str_list()?.into_iter().collect();
    let canonical_src = r.read_str()?;
    Ok(Function {
        name,
        params,
        effects: crate::spec::policy::mask_to_effects(eff_mask),
        ret,
        canonical_src,
        callees,
        contract_count,
        span,
    })
}

fn decode_mod_inner(r: &mut TlvReader<'_>) -> Result<Module, RuntimeError> {
    let (name, scnt) = (r.read_str()?, r.read_u32()?);
    let mut structs = Vec::with_capacity(scnt.min(64));
    for _ in 0..scnt {
        let (sname, span, fcnt) = (r.read_str()?, read_span(r)?, r.read_u32()?);
        let mut fields = Vec::with_capacity(fcnt.min(64));
        for _ in 0..fcnt {
            fields.push(FieldDef {
                name: r.read_str()?,
                ty: Type::from_name(r.read_str()?),
            });
        }
        structs.push(StructDef {
            name: sname,
            fields,
            span,
        });
    }
    let ecnt = r.read_u32()?;
    let mut enums = Vec::with_capacity(ecnt.min(64));
    for _ in 0..ecnt {
        let (ename, span, vcnt) = (r.read_str()?, read_span(r)?, r.read_u32()?);
        let mut variants = Vec::with_capacity(vcnt.min(64));
        for _ in 0..vcnt {
            let (vname, tfcnt) = (r.read_str()?, r.read_u32()?);
            let mut fields = Vec::with_capacity(tfcnt.min(16));
            for _ in 0..tfcnt {
                fields.push(Type::from_name(r.read_str()?));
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
    let ccnt = r.read_u32()?;
    let mut consts = Vec::with_capacity(ccnt.min(64));
    for _ in 0..ccnt {
        consts.push(ConstDef {
            name: r.read_str()?,
            ty: Type::from_name(r.read_str()?),
            raw_value: r.read_str()?,
            span: read_span(r)?,
        });
    }
    let fcnt = r.read_u32()?;
    let mut functions = Vec::with_capacity(fcnt.min(256));
    for _ in 0..fcnt {
        functions.push(decode_fn_inner(r)?);
    }
    Ok(Module {
        name,
        structs,
        enums,
        consts,
        functions,
    })
}

/// Decodes a Terrane [`Module`] from the binary TLV emitted by `cli.wasm::parse_module_meta`.
pub fn decode_module_meta_tlv(raw: &[u8]) -> Result<Module, ParseError> {
    let mut r = TlvReader::new(raw, "parse_module_meta");
    decode_header_status(&mut r)?;
    decode_mod_inner(&mut r).map_err(tlv_err)
}

/// Decodes a standalone Terrane [`Function`] from the binary TLV emitted by `cli.wasm::parse_function_meta`.
pub fn decode_function_meta_tlv(raw: &[u8]) -> Result<Function, ParseError> {
    let mut r = TlvReader::new(raw, "parse_function_meta");
    decode_header_status(&mut r)?;
    decode_fn_inner(&mut r).map_err(tlv_err)
}

/// Formats a complete [`Module`] canonically into Terrane S-expression source.
#[must_use]
pub fn format_module(module: &Module) -> String {
    use std::fmt::Write as _;
    let mut out = format!("(module {}", module.name);
    for c in &module.consts {
        let _ = write!(out, "\n  (const {} {} {})", c.name, c.ty, c.raw_value);
    }
    for s in &module.structs {
        let _ = write!(out, "\n  (struct {}", s.name);
        for f in &s.fields {
            let _ = write!(out, " (field {} {})", f.name, f.ty);
        }
        out.push(')');
    }
    for e in &module.enums {
        let _ = write!(out, "\n  (enum {}", e.name);
        for v in &e.variants {
            let _ = write!(out, " (variant {}", v.name);
            for ty in &v.fields {
                let _ = write!(out, " {ty}");
            }
            out.push(')');
        }
        out.push(')');
    }
    for f in &module.functions {
        out.push_str("\n  ");
        out.push_str(&f.canonical_src);
    }
    out.push(')');
    out
}

/// Short hex BLAKE3 content hash identifying a canonical Terrane function node.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeHash(pub String);

impl NodeHash {
    /// Computes the deterministic 16-hex-char BLAKE3 content hash of a function's canonical IR.
    #[must_use]
    pub fn of_function(func: &Function) -> Self {
        Self(blake3::hash(func.canonical_src.as_bytes()).to_hex()[..16].to_owned())
    }
}

/// Metadata for a single function node stored in the semantic graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    /// Function name.
    pub name: String,
    /// Deterministic BLAKE3 content hash.
    pub hash: NodeHash,
    /// Direct callees referenced by this function.
    pub callees: BTreeSet<String>,
    /// Direct callers referencing this function.
    pub callers: BTreeSet<String>,
    /// Declared capability effects.
    pub effects: Vec<String>,
    /// Number of contract clauses (`req` + `ens`).
    pub contract_count: usize,
}

/// Result of applying a module or function patch to the semantic graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchSummary {
    /// Module name.
    pub module: String,
    /// Functions whose content hash changed (or were newly inserted).
    pub changed: Vec<String>,
    /// Functions whose content hash remained unchanged (cache hit).
    pub unchanged: Vec<String>,
    /// Transitive reverse dependents invalidated by this patch.
    pub invalidated: BTreeSet<String>,
}

/// Serializable snapshot of the entire content-addressed graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphSnapshot {
    /// Module name.
    pub module: String,
    /// Deterministic module-level root hash.
    pub root_hash: NodeHash,
    /// All nodes sorted by name.
    pub nodes: Vec<GraphNode>,
}

/// In-memory content-addressed semantic graph store.
#[derive(Debug, Clone, Default)]
pub struct GraphStore {
    module_name: String,
    structs: Vec<StructDef>,
    enums: Vec<EnumDef>,
    consts: Vec<ConstDef>,
    by_name: BTreeMap<String, NodeHash>,
    by_hash: BTreeMap<NodeHash, Function>,
}

impl GraphStore {
    /// Creates an empty graph store for `module_name`.
    #[must_use]
    pub fn new(module_name: impl Into<String>) -> Self {
        Self {
            module_name: module_name.into(),
            ..Self::default()
        }
    }

    /// Creates a graph store populated from an existing parsed [`Module`].
    #[must_use]
    pub fn from_module(module: &Module) -> Self {
        let mut store = Self::new(module.name.clone());
        let _ = store.upsert_module(module);
        store
    }

    fn insert_one(
        &mut self,
        func: Function,
        changed: &mut Vec<String>,
        unchanged: &mut Vec<String>,
    ) {
        let hash = NodeHash::of_function(&func);
        let name = func.name.clone();
        if self.by_name.get(&name) == Some(&hash) {
            unchanged.push(name);
        } else {
            self.by_hash.insert(hash.clone(), func);
            self.by_name.insert(name.clone(), hash);
            changed.push(name);
        }
    }

    /// Upserts every function in `module`, returning changed/unchanged/invalidated names.
    pub fn upsert_module(&mut self, module: &Module) -> PatchSummary {
        self.module_name.clone_from(&module.name);
        self.structs.clone_from(&module.structs);
        self.enums.clone_from(&module.enums);
        self.consts.clone_from(&module.consts);
        let (mut changed, mut unchanged) = (Vec::new(), Vec::new());
        for func in &module.functions {
            self.insert_one(func.clone(), &mut changed, &mut unchanged);
        }
        let (_, _, invalidated) = self.analyze_self_hosted(&changed);
        PatchSummary {
            module: self.module_name.clone(),
            changed,
            unchanged,
            invalidated,
        }
    }

    /// Atomically upserts a single function node into the graph.
    pub fn upsert_function(&mut self, func: Function) -> PatchSummary {
        let (mut changed, mut unchanged) = (Vec::new(), Vec::new());
        self.insert_one(func, &mut changed, &mut unchanged);
        let (_, _, invalidated) = self.analyze_self_hosted(&changed);
        PatchSummary {
            module: self.module_name.clone(),
            changed,
            unchanged,
            invalidated,
        }
    }

    /// Materializes the active graph bindings back into a deterministic [`Module`].
    #[must_use]
    pub fn to_module(&self) -> Module {
        Module {
            name: self.module_name.clone(),
            structs: self.structs.clone(),
            enums: self.enums.clone(),
            consts: self.consts.clone(),
            functions: self
                .by_name
                .values()
                .filter_map(|h| self.by_hash.get(h).cloned())
                .collect(),
        }
    }

    /// Produces a deterministic JSON-serializable snapshot of the graph DAG via `cli.wasm::graph_analyze`.
    #[must_use]
    pub fn snapshot(&self) -> GraphSnapshot {
        let (root_hash, callers_list, _) = self.analyze_self_hosted(&[]);
        let nodes = self
            .by_name
            .iter()
            .zip(callers_list)
            .filter_map(|((name, hash), callers)| {
                self.by_hash.get(hash).map(|func| GraphNode {
                    name: name.clone(),
                    hash: hash.clone(),
                    callees: func.callees.clone(),
                    callers,
                    effects: func.effects.iter().map(ToString::to_string).collect(),
                    contract_count: func.contract_count,
                })
            })
            .collect();
        GraphSnapshot {
            module: self.module_name.clone(),
            root_hash: NodeHash(root_hash),
            nodes,
        }
    }

    fn analyze_self_hosted(
        &self,
        seeds: &[String],
    ) -> (String, Vec<BTreeSet<String>>, BTreeSet<String>) {
        let mut w = TlvWriter::with_capacity(256 + self.by_name.len() * 64);
        w.push_u32_str(&self.module_name);
        w.push_u32(self.by_name.len());
        for (name, hash) in &self.by_name {
            w.push_u32_str(name);
            w.push_u32_str(&hash.0);
            let callees = self.by_hash.get(hash).map(|f| &f.callees);
            w.push_u32(callees.map_or(0, BTreeSet::len));
            if let Some(cs) = callees {
                for c in cs {
                    w.push_u32_str(c);
                }
            }
        }
        w.push_str_list(seeds);
        let fallback = || {
            (
                String::new(),
                vec![BTreeSet::new(); self.by_name.len()],
                BTreeSet::new(),
            )
        };
        let Ok(rest) = call_cli_framed_default(
            "graph_analyze",
            &[WasmArg::Bytes(&w.into_vec())],
            50_000_000,
        ) else {
            return fallback();
        };
        let mut r = TlvReader::new(&rest, "graph_analyze");
        let (Ok(root_hash), Ok(ncnt)) = (r.read_str(), r.read_u32()) else {
            return fallback();
        };
        let Ok(callers) = (0..ncnt)
            .map(|_| r.read_str_list().map(|v| v.into_iter().collect()))
            .collect::<Result<Vec<_>, _>>()
        else {
            return fallback();
        };
        let Ok(inv) = r.read_str_list() else {
            return fallback();
        };
        (root_hash, callers, inv.into_iter().collect())
    }
}
