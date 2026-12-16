//! Minimal safe-Rust native host kernel for **Terrane**.
//!
//! All 11 compiler, verification, linking, and docgen passes run from embedded bit-exact
//! fixed-point WebAssembly seeds (`plates/compiler/.trn/bootstrap/*.wasm`), and CLI/MCP
//! routing runs from `plates/cli/.trn/bootstrap/cli.wasm`. This crate provides the
//! native Wasmtime + Cranelift capability runtime, Z3 SMT subprocess bridge, canonical
//! metadata/BLAKE3 graph store, and Executable Markdown verification host harness.

pub mod ir;
pub mod smt;
pub mod spec;
pub mod wasm;
