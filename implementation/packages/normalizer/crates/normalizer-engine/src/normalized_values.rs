//! Closed immutable state values in the existing typed simulator and math IR.
use super::*;
use math::{domains::composite as data, Primitive};
use normalizer_feedback::{raise, PanicKind::Unexpected};

pub(super) fn primitive_value(ty: &Ty) -> Result<Primitive> {
    Ok(match ty {
        Ty::Bool => Primitive::Boolean,
        Ty::Integer => Primitive::Number,
        Ty::CalendarDate => Primitive::CalendarDate,
        // Primitive::Number on a record projection is reserved for the
        // existing proven integer form in the math proof layer.
        Ty::Decimal => Primitive::Composite,
        Ty::Text => Primitive::String,
        Ty::Vector(_) | Ty::Record(_) | Ty::OrderedTextMap => Primitive::Composite,
        _ => raise(
            Unexpected,
            format_args!("closed structural observation has a supported field type"),
            None,
            None,
        ),
    })
}

pub(super) fn field(record: Value, name: &str) -> Result<Value> {
    let Value::Term(Ty::Record(fields), value) = record else {
        return Err(fail("field requires immutable record"));
    };
    let ty = fields
        .get(name)
        .ok_or_else(|| fail("unknown record field"))?
        .clone();
    if ty == Ty::UnknownInput {
        return Ok(Value::Term(ty, data::opaque_field(value, name)));
    }
    if matches!(ty, Ty::Integer | Ty::Decimal) {
        // Nonthrowing ports expose their declared record as the direct
        // completion root. Preserve the declared integer field in math's
        // typed receipt path rather than erase it into a generic Number call.
        // Throwing ports retain their partial completion.value projection.
        // The tagged completion is the only External symbol that carries a
        // checked Record. Scalar receipt paths cannot acquire that type.
        if let Some(math::SymVarOrigin::External { binding_id, .. }) = value.as_sym_var() {
            if ty != Ty::Integer {
                normalizer_feedback::unreachable!(
                    "direct source record receipts have integer numeric fields"
                );
            }
            return Ok(Value::Term(
                ty,
                b::sym_e_path(*binding_id, vec![name.into()], ScalarSymbolType::Integer),
            ));
        }
    }
    let result_type = primitive_value(&ty)?;
    let expr = if ty == Ty::Decimal {
        data::decimal_field(value, name)
    } else {
        data::field(value, name, result_type)
    };
    Ok(Value::Term(ty, expr))
}

pub(super) fn number_vector(items: Vec<Expr>) -> Result<Value> {
    let value = data::number_vector(items);
    Ok(Value::Term(Ty::Vector(Box::new(Ty::Decimal)), value))
}
