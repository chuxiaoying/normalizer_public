//! Java admission binds source declarations into checked immutable port types.
use super::*;
use crate::admission::source_ports::SourcePort;
use normalizer_feedback::Invariant as _;

fn scalar_domain(ty: &JavaType, program: &JavaProgram) -> Option<Ty> {
    match ty {
        t if crate::admission::integral(t) => Some(Ty::Integer),
        JavaType::Primitive(n) if n == "boolean" => Some(Ty::Bool),
        t if crate::admission::platform_string_type(program, t) => Some(Ty::Text),
        _ => None,
    }
}

fn domain(
    ty: &JavaType,
    program: &JavaProgram,
    mut receipt_ancestors: Option<&mut BTreeSet<String>>,
) -> Result<Ty> {
    if let Some(ty) = scalar_domain(ty, program) {
        return Ok(ty);
    }
    match ty {
        JavaType::Void => Ok(Ty::Unit),
        t if crate::admission::calendar_date_type(t) => Ok(Ty::CalendarDate),
        t if crate::admission::native_decimal_type(t) || crate::admission::exact_decimal_type(t) => {
            Ok(Ty::Decimal)
        }
        JavaType::Class(name) => {
            let class = program
                .find_class(name)
                .ok_or_else(|| fail("unknown external result domain"))?;
            (need(
                ({ normalizer_feedback::expect_condition(!class.is_interface(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/port_binding.rs:34:17"); true })
                    && class.fields().iter().any(|field| !field.is_static()),
                "port data needs source-declared instance fields",
            )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/port_binding.rs:33:13", None, None));
            if let Some(ancestors) = receipt_ancestors.as_deref_mut() {
                need(
                    ancestors.insert(name.clone()),
                    "recursive external record cannot be expanded into a finite value layout",
                )?;
            }
            let fields: BTreeMap<_, _> = class
                .fields()
                .iter()
                .filter(|field| !field.is_static())
                .map(|field| {
                    let ty = match (field.java_type(), receipt_ancestors.as_deref_mut()) {
                        (child @ JavaType::Class(name), Some(ancestors))
                            if program.find_class(name).is_some()
                                && ({ normalizer_feedback::expect_condition(!crate::admission::source_nullable_field(class, field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/port_binding.rs:52:36"); true }) =>
                        {
                            domain(child, program, Some(ancestors))?
                        }
                        (ty, _) => scalar_domain(ty, program)
                            .ok_or_else(|| fail("port record field requires a supported scalar"))?,
                    };
                    Ok((field.name().to_owned(), ty))
                })
                .collect::<Result<_>>()?;
            if let Some(ancestors) = receipt_ancestors {
                ancestors.remove(name);
            }
            Ok(Ty::Record(normalizer_ir::executable::RecordFields::required(fields)))
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/port_binding.rs:67:14", None, None),
    }
}

fn interface_request(
    program: &JavaProgram,
    java_type: &JavaType,
    interface: &simulator_parser::JavaClass,
) -> Result<(Ty, RecordSnapshot)> {
    let members =
        crate::admission::effective_interface_members(program, [interface]).unwrap_or_default();
    need(
        !members.is_empty(),
        "external request interface needs observable components",
    )?;
    let mut fields = BTreeMap::new();
    for (_, _, member) in &members {
        let ty = scalar_domain(member.return_type(), program)
            .filter(|_| member.arity() == 0)
            .ok_or_else(|| {
                fail("external request components require scalar, zero-argument accessors")
            })?;
        fields.insert(member.name().to_owned(), ty);
    }

    let mut projections = BTreeMap::new();
    for owner in program.classes().iter().filter(|owner| {
        !owner.is_interface()
            && crate::admission::implements_specialization(program, owner, java_type)
    }) {
        let names: Option<BTreeMap<_, _>> = members
            .iter()
            .map(|(_, _, signature)| {
                let (name, _) =
                    crate::admission::source_record_accessor(owner, signature.name(), 0)?;
                let field = owner
                    .fields()
                    .iter()
                    .find(|field| field.name() == name && field.is_final())?;
                Some((signature.name().to_owned(), field.name().to_owned()))
            })
            .collect();
        if let Some(names) = names {
            projections.insert(owner.full_name(), names);
        }
    }
    Ok((
        Ty::Record(normalizer_ir::executable::RecordFields::required(fields)),
        RecordSnapshot::Projected(projections),
    ))
}

pub(super) fn contract(
    program: &JavaProgram,
    p: &SourcePort,
) -> Result<(Port, BTreeMap<usize, RecordSnapshot>)> {
    let mut params = Vec::with_capacity(p.params.len());
    let mut record_arguments = BTreeMap::new();
    for (index, parameter) in p.params.iter().enumerate() {
        let source_type = &parameter.java_type;
        let class = match source_type {
            JavaType::Class(name) => program.find_class(name),
            _ => None,
        };
        let ty = if let Some(interface) = class.filter(|class| class.is_interface()) {
            let (ty, snapshot) = interface_request(program, source_type, interface)?;
            record_arguments.insert(index, snapshot);
            ty
        } else {
            let ty = domain(source_type, program, None)?;
            if let Ty::Record(_) = ty {
                let owner =
                    class.expect_invariant("a request record was bound from a source class");
                need(
                    owner.fields().iter().all(|field| ({ normalizer_feedback::expect_condition(field.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/port_binding.rs:124:55"); false }) || field.is_final()),
                    "source port arguments must be immutable scalars or immutable records; a mutable object does not declare when its request fields are read",
                )?;
                record_arguments.insert(index, owner.full_name().into());
            }
            ty
        };
        params.push(Parameter {
            name: parameter.name.clone(),
            typ: ty,
        });
    }
    let origin = Origin {
        path: p.source_path.clone(),
        excerpt: p.endpoint.rsplit('.').next().unwrap_invariant().into(),
    };
    let port = Port::from_source(
        origin,
        p.endpoint.clone(),
        params,
        domain(&p.returns, program, Some(&mut BTreeSet::new()))?,
        p.throws.clone(),
    );
    Ok((port, record_arguments))
}
