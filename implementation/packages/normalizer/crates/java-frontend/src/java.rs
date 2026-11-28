//! Link, admit and lower Java; execution is owned by normalizer-engine.
use math::{builder as b, Expr};
use normalizer_ir::carrier::{
    Action, AdmittedConstant, DispatchGroup, ExactDecimalOperator, Function, HandlerArm,
    LoweredEntry, Node, Origin, Parameter, Port,
};
use normalizer_ir::diagnostic::required;
use normalizer_ir::executable::ValueType as Ty;
use simulator_parser::{
    JavaBinOp as B, JavaExpr as J, JavaLit, JavaMethod, JavaProgram, JavaStatement as S, JavaType,
    JavaUnaryOp as U,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .enumerate()
            .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
}
fn fail(message: impl AsRef<str>) -> String {
    required(
        "NORM-PROJECT",
        "kernel-input/1",
        message.as_ref(),
        "核查类型及预处理边界；若输入符合设计，请报告适配器缺口。",
    )
}
fn need(ok: bool, detail: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(fail(detail))
    }
}
type Result<T> = std::result::Result<T, String>;
mod java_lowering;
mod java_port_contracts;
mod source_entry;
pub(crate) use source_entry::{
    assembly_allocation as inert_data_allocation, inert_instance_method, inert_singleton,
    SourceReceiver,
};

/// Closed source entrance: consume the exact AST validated by the source
/// capability gate. No YAML roundtrip, native stand-in or general executor.
pub fn lower_linked_source(
    program: JavaProgram,
    root: &Path,
    locator: &str,
) -> Result<LoweredEntry> {
    let resolved = source_entry::SourceEntry::resolve(&program, root, locator)?;
    let target = resolved.target.clone();
    admit_source(program, &target, resolved)
}

fn admit_source(
    program: JavaProgram,
    entry: &str,
    source_entry: source_entry::SourceEntry,
) -> Result<LoweredEntry> {
    let receiver = source_entry.receiver.as_ref();
    let crate::normalized::SourceEvidence {
        layouts: source_layouts,
        exception_parents: source_exception_parents,
        exception_bindings: source_exception_bindings,
        ports: source_ports,
        nullable_entry_parameters: source_nullable_entry_parameters,
    } = crate::normalized::validate_with_receiver(
        &program,
        entry,
        receiver,
        Some(source_entry.locator.as_str()),
    )?;
    let ports = java_port_contracts::contracts(&program, &source_ports)?;
    // A Java throws clause binds the exception declaration. A class
    // may contain a field named payload, but that alone does not say
    // what an external transport supplies on this particular call.
    let exceptions = source_exception_parents
        .keys()
        .cloned()
        .map(|name| (name, "unit".into()))
        .collect();
    let heap_fields = source_layouts
        .values()
        .flat_map(|fields| fields.iter())
        // A source array is a bound identity, not a scalar heap slot.
        .filter(|(_, ty)| ty.as_str() != "seq<number>")
        .map(|(field, ty)| (field.clone(), ty.clone()))
        .collect();
    let evidence = java_lowering::Evidence {
        ports: source_ports,
        exception_bindings: source_exception_bindings,
        nullable_parameters: source_nullable_entry_parameters,
        exception_parents: &source_exception_parents,
    };
    let (functions, context) =
        java_lowering::closed_scalar_graph(&program, &source_entry, &evidence)?;
    Ok(LoweredEntry {
        entry: entry.to_owned(),
        functions,
        context,
        heap_fields,
        exceptions,
        ports,
    })
}
