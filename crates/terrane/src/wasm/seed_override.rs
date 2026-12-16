//! Scoped thread-local override for Terrane's 12 self-hosted bootstrap `.wasm` seeds.
//!
//! Enables 1-step `terrane bootstrap` (including syntax-changing compiler updates) by letting
//! downstream steps such as `plates/cli` linking execute against freshly compiled Stage-3 seeds
//! in memory before the Rust binary is rebuilt.

use crate::wasm::bootstrap::BOOTSTRAP_PASSES;
use std::borrow::Cow;
use std::cell::RefCell;

/// Pass index for `sexpr_lexer.wasm`.
pub(crate) const PASS_LEXER: usize = 0;
/// Pass index for `sexpr_parser.wasm`.
pub(crate) const PASS_PARSER: usize = 1;
/// Pass index for `ir_checker.wasm`.
pub(crate) const PASS_CHECKER: usize = 2;
/// Pass index for `smt_vcgen.wasm`.
pub(crate) const PASS_VCGEN: usize = 3;
/// Pass index for `wasm_emit.wasm`.
pub(crate) const PASS_EMITTER: usize = 4;
/// Pass index for `spec_parser.wasm`.
pub(crate) const PASS_SPEC_PARSER: usize = 5;
/// Pass index for `plate_linker.wasm`.
pub(crate) const PASS_PLATE_LINKER: usize = 6;
/// Pass index for `orchestrator.wasm`.
pub(crate) const PASS_ORCHESTRATOR: usize = 7;
/// Pass index for `doc_emit.wasm`.
pub(crate) const PASS_DOC_EMIT: usize = 8;
/// Pass index for `spec_values.wasm`.
pub(crate) const PASS_SPEC_VALUES: usize = 9;
/// Pass index for `spec_verify.wasm`.
pub(crate) const PASS_SPEC_VERIFY: usize = 10;
/// Pass index for `ir_opt.wasm`.
pub(crate) const PASS_IR_OPT: usize = 11;

thread_local! {
    static ACTIVE_OVERRIDE: RefCell<Option<Vec<Vec<u8>>>> = const { RefCell::new(None) };
}

/// Returns the active WebAssembly bytes for compiler pass `pass_idx`: either the thread-local
/// in-memory Stage-3 override (if installed via [`with_bootstrap_override`]) or the embedded
/// fixed-point seed from [`BOOTSTRAP_PASSES`].
#[must_use]
pub(crate) fn active_seed(pass_idx: usize) -> Cow<'static, [u8]> {
    ACTIVE_OVERRIDE.with(|cell| {
        if let Some(ref seeds) = *cell.borrow()
            && let Some(bytes) = seeds.get(pass_idx)
        {
            return Cow::Owned(bytes.clone());
        }
        Cow::Borrowed(BOOTSTRAP_PASSES[pass_idx].1)
    })
}

struct OverrideGuard {
    prev: Option<Vec<Vec<u8>>>,
}

impl Drop for OverrideGuard {
    fn drop(&mut self) {
        ACTIVE_OVERRIDE.with(|cell| {
            *cell.borrow_mut() = self.prev.take();
        });
    }
}

/// Executes `f` with all `*_self_hosted` compiler calls on the current thread routed to `seeds`
/// (in [`BOOTSTRAP_PASSES`] order) instead of the compiled-in embedded `.wasm` bytes.
pub fn with_bootstrap_override<T>(seeds: &[Vec<u8>], f: impl FnOnce() -> T) -> T {
    let prev = ACTIVE_OVERRIDE.with(|cell| cell.borrow_mut().replace(seeds.to_vec()));
    let _guard = OverrideGuard { prev };
    f()
}
