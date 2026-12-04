//! A source port is a proven injected field marked @N.External and a declared
//! external method. Bodylessness alone, including native, never makes a port.
use super::*;
use simulator_parser::{JavaClass, JavaField};

pub(crate) const IMPORT: &str = "normalizer.intrinsics.N.External";

pub(crate) fn marked(class: &JavaClass, field: &JavaField) -> bool {
    official_marker(class, field.annotations(), IMPORT)
}

pub(crate) fn receiver(expr: &E) -> Option<&str> {
    match expr {
        E::Ident(name) => Some(name),
        E::FieldAccess { target, field } if matches!(target.as_ref(),E::Ident(name) if name=="this") => {
            Some(field)
        }
        _ => None,
    }
}

pub(crate) fn declares_bodyless_member(class: &JavaClass, member: &str, arity: usize) -> bool {
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/source_ports.rs:22:95", None, None)
}

fn external_member(class: &JavaClass, method: &simulator_parser::JavaMethod) -> bool {
    method.body().is_none() && !method.is_static() && (class.is_interface() || method.is_native())
}

#[derive(Clone)]
pub(crate) struct SourcePort {
    pub interface: String,
    pub source_path: String,
    pub endpoint: String,
    pub returns: JavaType,
    pub nullable_text_return: bool,
    pub params: Vec<SourcePortParameter>,
    pub throws: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct SourcePortParameter {
    pub java_type: JavaType,
    pub name: String,
    pub nullable_text: bool,
}

/// Resolve the actual source-declared port class before analyzing a
/// receiver's assembly. A malformed declaration must not be diagnosed as
/// merely an incompatible constructor argument.
pub(crate) fn endpoint_declaration<'a>(
    program: &'a JavaProgram,
    field: &JavaField,
) -> Result<&'a JavaClass, String> {
    if field.is_static() || field.has_initializer() {
        return Err(error("NORM-EXTERNAL-FIELD", field.name()));
    }
    let JavaType::Class(endpoint) = field.java_type() else {
        return Err(error("NORM-EXTERNAL-TYPE", field.name()));
    };
    program
        .find_class(endpoint)
        .filter(|class| {
            class.is_interface()
                || class
                    .methods()
                    .iter()
                    .any(|method| external_member(class, method))
        })
        .ok_or_else(|| error("NORM-EXTERNAL-TYPE", endpoint))
}

/// An abstract port signature cannot replace the selected source body
/// of a concrete receiver supplied by startup assembly.
pub(crate) fn validate_assembled_port(
    program: &JavaProgram,
    field: &JavaField,
    allocated: &JavaClass,
) -> Result<(), String> {
    let declared = endpoint_declaration(program, field)?;
    if declared.is_interface()
        && ({
            normalizer_feedback::expect_condition(declared.methods().iter().filter(|method| external_member(declared, method))
            .any(|signature| source_class_chain(program, allocated)
                .flat_map(|owner| owner.methods())
                .any(|implementation| override_matches(signature, implementation))), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/source_ports.rs:95:12");
            true
        })
    {
        return Err(error("NORM-EXTERNAL-FIELD", field.name()));
    }
    Ok(())
}

pub(crate) fn declarations(
    program: &JavaProgram,
    exceptions: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, SourcePort>, String> {
    let mut ports = BTreeMap::new();
    for owner in program.classes() {
        for field in owner.fields().iter().filter(|field| marked(owner, field)) {
            let declaration = endpoint_declaration(program, field)?;
            let interface = declaration.full_name();
            for method in declaration.methods() {
                // Source-bodied helpers and constructors follow ordinary binding.
                // Only a bodyless declaration can introduce an external operation.
                if method.body().is_some() {
                    continue;
                }
                let nullable_text_return = nullable_text_return(declaration, method)
                    && platform_string_type(program, method.return_type());
                if ({
                    normalizer_feedback::expect_condition(!external_member(declaration, method), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/source_ports.rs:122:20");
                    false
                }) || !method.annotations().is_empty() && !nullable_text_return
                {
                    return Err(error("NORM-EXTERNAL-METHOD", method.name()));
                }
                let mut params = Vec::new();
                for (ty, name) in method.params() {
                    let annotations = method.param_annotations(name);
                    let nullable_text = !annotations.is_empty();
                    if nullable_text
                        && !(platform_string_type(program, ty)
                            && official_marker(declaration, annotations, NULLABLE))
                    {
                        return Err(error("NORM-EXTERNAL-METHOD", method.name()));
                    }
                    params.push(SourcePortParameter {
                        java_type: ty.clone(),
                        name: name.clone(),
                        nullable_text,
                    });
                }
                // Resolve before deduplication so two spellings of one
                // declaration describe the same completion.
                let throws = method
                    .throws()
                    .iter()
                    .map(|name| {
                        exception_name(program, name, exceptions)
                            .ok_or_else(|| error("NORM-EXTERNAL-EXCEPTION", name))
                    })
                    .collect::<Result<BTreeSet<_>, _>>()?
                    .into_iter()
                    .collect();
                let endpoint = format!("{}.{}", field.name(), method.name());
                let id = format!("{}.{endpoint}", owner.full_name());
                if ports
                    .insert(
                        id.clone(),
                        SourcePort {
                            interface: interface.clone(),
                            source_path: declaration.source_file().to_owned(),
                            endpoint,
                            returns: method.return_type().clone(),
                            nullable_text_return,
                            params,
                            throws,
                        },
                    )
                    .is_some()
                {
                    return Err(error("NORM-OVERLOAD", &id));
                }
            }
        }
    }
    Ok(ports)
}
