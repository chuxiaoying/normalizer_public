//! Java link, admission and lowering to Normalizer’s executable IR.
mod admission;
mod decimal_bindings;
mod error;
mod lower_to_ir;
mod sequence_bindings;
mod text_bindings;
pub use normalizer_ir::diagnostic as preprocess;
mod stages;
/// Compile a prepared source tree without executing it. The caller never receives an AST.
pub fn lower(
    root: &std::path::Path,
    locator: &str,
) -> Result<normalizer_ir::carrier::LoweredEntry, String> {
    let program = stages::load::parse_source_directory(root).map_err(|error| error.to_string())?;
    lower_to_ir::lower_linked_source(program, root, locator)
}
