//! Link, admit and lower Java; execution is owned by normalizer-engine.
use normalizer_ir::carrier::{
    Action, DispatchGroup, ExactDecimalOperator, Function, HandlerArm, LoweredEntry, Node, Origin,
    Parameter, Port, RecordSnapshot,
};
use normalizer_ir::diagnostic::required;
use normalizer_ir::executable::{source_identifier, ValueType as Ty};
use normalizer_ir::source_literals::{self as b, LiteralOperand};
use simulator_parser::{
    JavaBinOp as B, JavaExpr as J, JavaLit, JavaMethod, JavaProgram, JavaStatement as S, JavaType,
    JavaUnaryOp as U,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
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
mod emit;
use crate::admission::entry_binding;
mod port_binding;

/// Closed source entrance: consume the exact AST validated by the source
/// capability gate. No YAML roundtrip, native stand-in or general executor.
pub fn lower_linked_source(
    program: JavaProgram,
    root: &Path,
    locator: &str,
) -> Result<LoweredEntry> {
    let (resolved, instance) = entry_binding::SourceEntry::resolve(&program, root, locator)?;
    let target = resolved.target.clone();
    admit_source(&program, &target, resolved, instance)
}

fn admit_source(
    program: &JavaProgram,
    entry: &str,
    source_entry: entry_binding::SourceEntry,
    instance: Option<entry_binding::ResolvedInstanceEntry<'_>>,
) -> Result<LoweredEntry> {
    let receiver = source_entry.receiver.as_ref();
    let crate::admission::SourceEvidence {
        layouts: source_layouts,
        static_constants,
        call_site_bindings,
        product_constructor_bindings,
        exception_parents: source_exception_parents,
        exception_bindings: source_exception_bindings,
        ports: source_ports,
        nullable_entry_parameters: source_nullable_entry_parameters,
    } = crate::admission::validate_with_receiver(
        program,
        entry,
        receiver,
        &source_entry.locator,
        instance,
    )?;
    // A Java throws clause binds the exception declaration. A class
    // may contain a field named payload, but that alone does not say
    // what an external transport supplies on this particular call.
    let exceptions = source_exception_parents
        .keys()
        .map(|name| {
            let contract = if program
                .find_class(name)
                .is_some_and(|class| crate::admission::transparent_text_failure(program, class))
            {
                "text"
            } else {
                "unit"
            };
            (name.clone(), contract.into())
        })
        .collect();
    let heap_fields = source_layouts
        .values()
        .flat_map(|fields| fields.iter())
        // A source array is a bound identity, not a scalar heap slot.
        .filter(|(_, ty)| !matches!(ty.as_str(), "seq<number>" | "seq<text?>"))
        .map(|(field, ty)| (field.clone(), ty.clone()))
        .collect();
    let evidence = emit::Evidence {
        static_constants,
        call_site_bindings,
        product_constructor_bindings,
        ports: source_ports,
        exception_bindings: source_exception_bindings,
        nullable_parameters: source_nullable_entry_parameters,
        exception_parents: &source_exception_parents,
    };
    let emit::LoweredGraph {
        functions,
        mut context,
        ports,
    } = emit::closed_scalar_graph(program, &source_entry, &evidence)?;
    // A local, allocated exception can publish its acquired scalar fields.
    // This layout does not grant the same payload to a port's throws clause.
    for (class, layout) in &source_layouts {
        if !source_exception_parents.contains_key(class) || layout.is_empty() {
            continue;
        }
        let Some(declaration) = program.find_class(class) else {
            continue;
        };
        let fields = crate::admission::source_fields(program, declaration)
            .filter(|(_, field)| !field.is_static() && !field.is_private())
            .map(|(_, field)| {
                let ty = match layout.get(field.name())?.as_str() {
                    "number" | "decimal" => "number",
                    "bool" => "bool",
                    "text?" => "text?",
                    _ => return None,
                };
                Some((field.name().to_owned(), ty.into()))
            })
            .collect::<Option<Vec<_>>>();
        if let Some(fields) = fields.filter(|fields| !fields.is_empty()) {
            context.declare_nominal_type(class.clone(), fields);
        }
    }
    Ok(LoweredEntry {
        entry: entry.to_owned(),
        functions,
        context,
        heap_fields,
        exceptions,
        ports,
    })
}
