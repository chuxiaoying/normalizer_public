//! Executes the single checked instruction graph and renders its business result.
mod canonical_names;
pub mod formatting;
pub mod kernel_input;
pub mod preprocess;
mod profile;
mod runtime_heap;
pub use formatting::sql::{format_expr_sql, format_expr_with_ctx, FormatCtx};
pub use normalizer_ir::exception_catalog;
pub use preprocess::AnalysisAbort;
