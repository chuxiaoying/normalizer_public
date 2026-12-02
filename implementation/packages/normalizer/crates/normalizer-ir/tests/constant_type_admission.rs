use normalizer_ir::carrier::AdmittedConstant;
use serde_json::{json, Value};

fn constant(typ: &str, value: Value) -> Result<AdmittedConstant, serde_json::Error> {
    serde_json::from_value(json!({ "type": typ, "value": value }))
}

#[test]
fn constant_values_retain_their_declared_type() {
    assert_eq!(
        constant("bool", json!(true)).unwrap().value.as_bool(),
        Some(true)
    );
    assert_eq!(
        constant("number", json!("42"))
            .unwrap()
            .value
            .as_lit()
            .unwrap()
            .as_integer(),
        Some(42.into())
    );
    assert!(constant("ref?", Value::Null).unwrap().value.is_null());
}

#[test]
fn exact_integer_constant_preserves_canonical_decimal_digits() {
    for canonical in ["0", "-42", "123456789012345678901234567890"] {
        let value = constant("number", json!(canonical)).unwrap();
        assert_eq!(
            value
                .value
                .as_lit()
                .unwrap()
                .as_integer()
                .unwrap()
                .to_string(),
            canonical
        );
    }
}

#[test]
fn exact_decimal_constant_checks_token_coefficient_and_power() {
    let number = constant(
        "decimal",
        json!({"digits":"12345", "power":-3, "negative":false}),
    )
    .unwrap();
    assert_eq!(
        number.value,
        math::domains::decimal::literal(12345.into(), 3)
    );
    let negative = constant(
        "decimal",
        json!({"digits":"12345", "power":-3, "negative":true}),
    )
    .unwrap();
    assert_eq!(
        negative.value,
        math::domains::decimal::literal((-12345).into(), 3)
    );
    let integer = constant(
        "decimal",
        json!({"digits":"12", "power":2, "negative":false}),
    )
    .unwrap();
    assert_eq!(integer.value, math::builder::lit_int(1200));

    for invalid in [
        json!({"digits":"", "power":0, "negative":false}),
        json!({"digits":"1x", "power":0, "negative":false}),
        json!({"digits":"1", "power":1000001, "negative":false}),
        json!({"digits":"1", "power":-1000001, "negative":false}),
    ] {
        assert_decimal_invariant(invalid, "within the expansion budget");
    }
    for invalid in [
        json!({"digits":"1", "power":0}),
        json!({"digits":"1", "power":0, "negative":false, "extra":true}),
    ] {
        assert_decimal_invariant(invalid, "complete exact decimal token");
    }
}

fn assert_decimal_invariant(value: Value, reason: &str) {
    let payload = std::panic::catch_unwind(|| constant("decimal", value)).unwrap_err();
    let feedback = payload
        .downcast_ref::<normalizer_feedback::PanicFeedback>()
        .unwrap();
    assert_eq!(feedback.kind, normalizer_feedback::PanicKind::Unreachable);
    assert!(feedback.reason.contains(reason));
}
