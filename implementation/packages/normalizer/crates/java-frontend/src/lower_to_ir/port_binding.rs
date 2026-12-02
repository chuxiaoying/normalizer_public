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
        t if crate::admission::calendar_date_type(t) => Ok(Ty::CalendarDate),
        t if crate::admission::native_decimal_type(t) || crate::admission::exact_decimal_type(t) => {
            Ok(Ty::Decimal)
        }
        JavaType::Class(name) => {
            let class = program
                .find_class(name)
                .ok_or_else(|| fail("unknown external result domain"))?;
            need(
                !class.is_interface()
                    && class.fields().iter().any(|field| !field.is_static()),
                "port data needs source-declared instance fields",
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

pub(super) fn contract(program: &JavaProgram, p: &SourcePort) -> Result<Port> {
    let params = p
        .params
        .iter()
        .map(|parameter| {
            let source_type = &parameter.java_type;
            let ty = domain(source_type, program)?;
            let immutable_value = matches!(source_type, JavaType::Class(name)
                if program.find_class(name).is_some_and(|class| class.is_record()));
            need(
                matches!(ty, Ty::Integer | Ty::Decimal | Ty::CalendarDate | Ty::Bool | Ty::Text)
                    || matches!(ty, Ty::Record(_)) && immutable_value,
                "source port arguments must be immutable scalars or immutable records; a mutable object does not declare when its request fields are read",
            )?;
            Ok(Parameter {
                name: parameter.name.clone(),
                typ: ty,
            })
        })
        .collect::<Result<_>>()?;
    let origin = Origin {
        path: p.source_path.clone(),
        excerpt: p.endpoint.rsplit('.').next().unwrap_invariant().into(),
    };
    Ok(Port::from_source(
        origin,
        p.endpoint.clone(),
        params,
        domain(&p.returns, program)?,
        p.throws.clone(),
    ))
}
