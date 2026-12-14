//! Static type, ownership mode (`val`/`mv`/`mut`/`ref`), region, and capability/effect
//! checker for Terrane modules, returning structured JSON diagnostics and typed-hole reports.

mod checker;
pub mod diag;
mod expr_check;
mod struct_check;

pub use checker::check_module;
pub use diag::{BindingInfo, CheckReport, Diagnostic, HoleReport, Severity};
