//! Closed immutable state values in the existing typed simulator and math IR.
use super::*;
use math::{domains::composite as data, Primitive};

pub(super) fn primitive_value(ty: &Ty) -> Result<Primitive> {
    Ok(match ty {
        Ty::Bool => Primitive::Boolean,
        Ty::Integer => Primitive::Number,
        // Primitive::Number on a record projection is reserved for the
        // existing proven integer form in the math proof layer.
        Ty::Decimal => Primitive::Composite,
        Ty::Text => Primitive::String,
        Ty::Vector(_) | Ty::Record(_) | Ty::OrderedTextMap => Primitive::Composite,
        _ => return Err(fail("state values cannot erase source sequence contracts")),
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
    if matches!(ty, Ty::Integer | Ty::Decimal) {
        // Nonthrowing ports expose their declared record as the direct
        // completion root. Preserve the declared integer field in math's
        // typed receipt path rather than erase it into a generic Number call.
        // Throwing ports retain their partial completion.value projection.
        // The tagged completion is the only External symbol that carries a
        // checked Record. Scalar receipt paths cannot acquire that type.
        if let Some(math::SymVarOrigin::External { binding_id, .. }) = value.as_sym_var() {
            let number = if ty == Ty::Integer {
                ScalarSymbolType::Integer
            } else {
                ScalarSymbolType::ExactDecimal
            };
            return Ok(Value::Term(
                ty,
                b::sym_e_path(*binding_id, vec![name.into()], number),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_primitive_conversion_rejects_sequence_contract_erasure() {
        for (ty, expected) in [
            (Ty::Bool, Primitive::Boolean),
            (Ty::Integer, Primitive::Number),
            (Ty::Decimal, Primitive::Composite),
            (Ty::Text, Primitive::String),
            (Ty::Vector(Box::new(Ty::Integer)), Primitive::Composite),
            (Ty::Record(BTreeMap::new()), Primitive::Composite),
            (Ty::OrderedTextMap, Primitive::Composite),
        ] {
            assert_eq!(primitive_value(&ty).unwrap(), expected);
        }
        for ty in [
            Ty::Seq(Box::new(Ty::Integer)),
            Ty::Unit,
            Ty::Ref,
            Ty::UnknownInput,
        ] {
            assert!(primitive_value(&ty)
                .unwrap_err()
                .contains("state values cannot erase source sequence contracts"));
        }
    }

    #[test]
    fn external_record_fields_keep_their_exact_numeric_types() {
        let record_type = Ty::Record(BTreeMap::from([
            ("amount".to_owned(), Ty::Decimal),
            ("count".to_owned(), Ty::Integer),
        ]));
        let record = Value::Term(record_type, b::external_completion(41));

        for (name, expected_type, symbol_type) in [
            ("amount", Ty::Decimal, ScalarSymbolType::ExactDecimal),
            ("count", Ty::Integer, ScalarSymbolType::Integer),
        ] {
            let Value::Term(actual_type, actual) = field(record.clone(), name).unwrap() else {
                panic!("numeric record field must produce a term");
            };
            assert_eq!(actual_type, expected_type);
            assert_eq!(
                actual,
                b::sym_e_path(41, vec![name.to_owned()], symbol_type)
            );
        }
        assert!(field(record, "missing")
            .err()
            .unwrap()
            .contains("unknown record field"));
    }
}
