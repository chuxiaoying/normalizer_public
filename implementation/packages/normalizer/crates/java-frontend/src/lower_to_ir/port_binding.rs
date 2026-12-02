//! Java admission binds source declarations into checked immutable port types.
use super::*;
use crate::admission::source_ports::SourcePort;
use normalizer_feedback::Invariant as _;

fn scalar_domain(ty: &JavaType) -> Option<Ty> {
    match ty {
        t if crate::admission::integral(t) => Some(Ty::Integer),
        JavaType::Primitive(n) if n == "boolean" => Some(Ty::Bool),
        JavaType::Class(n) if matches!(n.as_str(), "String" | "java.lang.String") => Some(Ty::Text),
        _ => None,
    }
}

fn domain(ty: &JavaType, program: &JavaProgram) -> Result<Ty> {
    if let Some(ty) = scalar_domain(ty) {
        return Ok(ty);
    }
    match ty {
        JavaType::Void => Ok(Ty::Unit),
        JavaType::Class(name) => {
            let class = program
                .find_class(name)
                .ok_or_else(|| fail("unknown external result domain"))?;
            need(
                !class.is_interface()
                    && class.fields().iter().any(|field| !field.is_static())
                    && class
                        .methods()
                        .iter()
                        .all(|method| crate::admission::plain_source_data_method(class, method)),
                "port data needs source-declared fields and closed accessors",
            )?;
            let fields = class
                .fields()
                .iter()
                .filter(|field| !field.is_static())
                .map(|field| {
                    let ty = scalar_domain(field.java_type())
                        .ok_or_else(|| fail("port record field requires a supported scalar"))?;
                    Ok((field.name().to_owned(), ty))
                })
                .collect::<Result<_>>()?;
            Ok(Ty::Record(fields))
        }
        _ => Err(fail("unsupported source port type")),
    }
}

pub(super) fn contracts(
    program: &JavaProgram,
    ports: &BTreeMap<String, SourcePort>,
) -> Result<BTreeMap<String, Port>> {
    ports
        .iter()
        .map(|(id, p)| {
            let params = p
                .params
                .iter()
                .map(|(source_type, name)| {
                    let ty = domain(source_type, program)?;
                    let immutable_value = matches!(source_type, JavaType::Class(name)
                        if program.find_class(name).is_some_and(|class| class.is_record()));
                    need(
                        matches!(ty, Ty::Integer | Ty::Bool | Ty::Text)
                            || matches!(ty, Ty::Record(_)) && immutable_value,
                        "source port arguments must be immutable scalars or immutable records; a mutable object does not declare when its request fields are read",
                    )?;
                    Ok(Parameter {
                        name: name.clone(),
                        typ: ty,
                    })
                })
                .collect::<Result<_>>()?;
            let origin = Origin {
                path: p.source_path.clone(),
                excerpt: p.endpoint.rsplit('.').next().unwrap_invariant().into(),
            };
            let port = Port::from_source(
                origin,
                p.endpoint.clone(),
                params,
                domain(&p.returns, program)?,
                p.throws.clone(),
            );
            Ok((id.clone(), port))
        })
        .collect()
}
