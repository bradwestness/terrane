//! BLAKE3 content-addressed semantic graph store for Terrane functions.

use crate::ir::ast::{ConstDef, EnumDef, Function, Module, StructDef};
use crate::ir::module_meta::format_function;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Short hex BLAKE3 content hash identifying a canonical Terrane function node.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeHash(pub String);

impl NodeHash {
    /// Computes the deterministic content hash of a function's canonical IR.
    #[must_use]
    pub fn of_function(func: &Function) -> Self {
        let canonical = format_function(func);
        let digest = blake3::hash(canonical.as_bytes());
        Self(digest.to_hex()[..16].to_owned())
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
        let invalidated = self.transitive_callers(&changed);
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
        let invalidated = self.transitive_callers(&changed);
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

    /// Produces a deterministic JSON-serializable snapshot of the graph DAG.
    #[must_use]
    pub fn snapshot(&self) -> GraphSnapshot {
        let mut outgoing_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut incoming_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for (name, hash) in &self.by_name {
            if let Some(func) = self.by_hash.get(hash) {
                for callee in &func.callees {
                    incoming_map
                        .entry(callee.clone())
                        .or_default()
                        .insert(name.clone());
                }
                outgoing_map.insert(name.clone(), func.callees.clone());
            }
        }

        let mut root_hasher = blake3::Hasher::new();
        root_hasher.update(self.module_name.as_bytes());

        let mut nodes = Vec::with_capacity(self.by_name.len());
        for (name, hash) in &self.by_name {
            root_hasher.update(name.as_bytes());
            root_hasher.update(hash.0.as_bytes());
            if let Some(func) = self.by_hash.get(hash) {
                nodes.push(GraphNode {
                    name: name.clone(),
                    hash: hash.clone(),
                    callees: outgoing_map.remove(name).unwrap_or_default(),
                    callers: incoming_map.remove(name).unwrap_or_default(),
                    effects: func.effects.iter().map(ToString::to_string).collect(),
                    contract_count: func.contract_count,
                });
            }
        }

        let root_hash = NodeHash(root_hasher.finalize().to_hex()[..16].to_owned());
        GraphSnapshot {
            module: self.module_name.clone(),
            root_hash,
            nodes,
        }
    }

    fn transitive_callers(&self, seeds: &[String]) -> BTreeSet<String> {
        let mut callers_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (name, hash) in &self.by_name {
            if let Some(func) = self.by_hash.get(hash) {
                for callee in &func.callees {
                    callers_map
                        .entry(callee.clone())
                        .or_default()
                        .insert(name.clone());
                }
            }
        }
        let mut visited: BTreeSet<String> = seeds.iter().cloned().collect();
        let mut stack: Vec<String> = seeds.to_vec();
        while let Some(cur) = stack.pop() {
            if let Some(callers) = callers_map.get(&cur) {
                for caller in callers {
                    if visited.insert(caller.clone()) {
                        stack.push(caller.clone());
                    }
                }
            }
        }
        visited
    }
}
