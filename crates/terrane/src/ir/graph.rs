//! BLAKE3 content-addressed semantic graph store for Terrane functions,
//! backed by Terrane's self-hosted `cli.wasm::{graph_node_hash, graph_analyze}`
//! (`cli/workspace/graph`).

use crate::ir::ast::{ConstDef, EnumDef, Function, Module, StructDef};
use crate::ir::module_meta::format_function;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, RunConfig, run_wasm_with_bytes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Short hex BLAKE3 content hash identifying a canonical Terrane function node.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeHash(pub String);

impl NodeHash {
    /// Computes the deterministic content hash of a function's canonical IR via
    /// self-hosted `cli.wasm::graph_node_hash`.
    #[must_use]
    pub fn of_function(func: &Function) -> Self {
        let canonical = format_function(func);
        let cfg = RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        };
        let hex = run_wasm_with_bytes(
            BOOTSTRAP_CLI_WASM,
            "graph_node_hash",
            canonical.as_bytes(),
            &[],
            OutputKind::Bytes,
            &cfg,
        )
        .ok()
        .and_then(|r| r.output_bytes)
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
        Self(hex)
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
            structs: Vec::new(),
            enums: Vec::new(),
            consts: Vec::new(),
            by_name: BTreeMap::new(),
            by_hash: BTreeMap::new(),
        }
    }

    /// Creates a graph store populated from an existing parsed [`Module`].
    #[must_use]
    pub fn from_module(module: &Module) -> Self {
        let mut store = Self::new(module.name.clone());
        let _ = store.upsert_module(module);
        store
    }

    /// Upserts every function in `module`, returning which hashes changed and which dependents
    /// require incremental re-verification.
    pub fn upsert_module(&mut self, module: &Module) -> PatchSummary {
        self.module_name.clone_from(&module.name);
        self.structs.clone_from(&module.structs);
        self.enums.clone_from(&module.enums);
        self.consts.clone_from(&module.consts);
        let mut changed = Vec::new();
        let mut unchanged = Vec::new();
        for func in &module.functions {
            let hash = NodeHash::of_function(func);
            if self.by_name.get(&func.name) == Some(&hash) {
                unchanged.push(func.name.clone());
            } else {
                self.by_hash.insert(hash.clone(), func.clone());
                self.by_name.insert(func.name.clone(), hash);
                changed.push(func.name.clone());
            }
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
        let name = func.name.clone();
        let hash = NodeHash::of_function(&func);
        let mut changed = Vec::new();
        let mut unchanged = Vec::new();
        if self.by_name.get(&name) == Some(&hash) {
            unchanged.push(name);
        } else {
            self.by_hash.insert(hash.clone(), func);
            self.by_name.insert(name.clone(), hash);
            changed.push(name);
        }
        let (_, _, invalidated) = self.analyze_self_hosted(&changed);
        PatchSummary {
            module: self.module_name.clone(),
            changed,
            unchanged,
            invalidated,
        }
    }

    /// Looks up the active function bound to `name`.
    #[must_use]
    pub fn get_by_name(&self, name: &str) -> Option<&Function> {
        let hash = self.by_name.get(name)?;
        self.by_hash.get(hash)
    }

    /// Looks up a historical or active function by its content hash.
    #[must_use]
    pub fn get_by_hash(&self, hash: &NodeHash) -> Option<&Function> {
        self.by_hash.get(hash)
    }

    /// Materializes the active graph bindings back into a deterministic [`Module`].
    #[must_use]
    pub fn to_module(&self) -> Module {
        let functions = self
            .by_name
            .values()
            .filter_map(|h| self.by_hash.get(h).cloned())
            .collect();
        Module {
            name: self.module_name.clone(),
            structs: self.structs.clone(),
            enums: self.enums.clone(),
            consts: self.consts.clone(),
            functions,
        }
    }

    /// Produces a deterministic JSON-serializable snapshot of the graph DAG via
    /// self-hosted `cli.wasm::graph_analyze`.
    #[must_use]
    pub fn snapshot(&self) -> GraphSnapshot {
        let (root_hash, callers_list, _) = self.analyze_self_hosted(&[]);
        let mut nodes = Vec::with_capacity(self.by_name.len());
        for ((name, hash), callers) in self.by_name.iter().zip(callers_list) {
            if let Some(func) = self.by_hash.get(hash) {
                nodes.push(GraphNode {
                    name: name.clone(),
                    hash: hash.clone(),
                    callees: func.callees.clone(),
                    callers,
                    effects: func.effects.iter().map(ToString::to_string).collect(),
                    contract_count: func.contract_count,
                });
            }
        }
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
            if let Some(func) = self.by_hash.get(hash) {
                w.push_u32(func.callees.len());
                for c in &func.callees {
                    w.push_u32_str(c);
                }
            } else {
                w.push_u32(0);
            }
        }
        w.push_u32(seeds.len());
        for s in seeds {
            w.push_u32_str(s);
        }

        let cfg = RunConfig {
            fuel_limit: 50_000_000,
            ..RunConfig::default()
        };
        let raw = run_wasm_with_bytes(
            BOOTSTRAP_CLI_WASM,
            "graph_analyze",
            &w.into_vec(),
            &[],
            OutputKind::Bytes,
            &cfg,
        )
        .ok()
        .and_then(|r| r.output_bytes)
        .unwrap_or_default();

        decode_graph_analysis(&raw, self.by_name.len())
    }
}

fn decode_graph_analysis(
    raw: &[u8],
    expected_nodes: usize,
) -> (String, Vec<BTreeSet<String>>, BTreeSet<String>) {
    let fallback = || {
        (
            String::new(),
            vec![BTreeSet::new(); expected_nodes],
            BTreeSet::new(),
        )
    };
    let Some((&0, rest)) = raw.split_first() else {
        return fallback();
    };
    let mut r = TlvReader::new(rest, "graph_analyze");
    let Ok(root_hash) = r.read_str() else {
        return fallback();
    };
    let Ok(ncnt) = r.read_u32() else {
        return fallback();
    };
    let mut callers = Vec::with_capacity(ncnt);
    for _ in 0..ncnt {
        let Ok(list) = r.read_str_list() else {
            return fallback();
        };
        callers.push(list.into_iter().collect());
    }
    let Ok(inv_list) = r.read_str_list() else {
        return fallback();
    };
    (root_hash, callers, inv_list.into_iter().collect())
}
