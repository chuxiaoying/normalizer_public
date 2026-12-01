use normalizer_ir::carrier::AdmittedConstant;
use serde_json::{json, Value};

fn constant(typ: &str, value: Value) -> Result<AdmittedConstant, serde_json::Error> {
    serde_json::from_value(json!({ "type": typ, "value": value }))
}

#[test]
fn constant_value_must_match_the_declared_type() {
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

    for (typ, value) in [
        ("bool", json!("true")),
        ("number", json!(42)),
        ("number", Value::Null),
        ("ref?", json!(1)),
    ] {
        assert_eq!(
            constant(typ, value).unwrap_err().to_string(),
            "invalid constant"
        );
    }
}

#[test]
fn exact_integer_constant_requires_canonical_decimal_digits() {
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

    for invalid in ["", "-", "-0", "00", "-01", "+1", "1.0", " 1", "١"] {
        assert_eq!(
            constant("number", json!(invalid)).unwrap_err().to_string(),
            "invalid exact integer constant",
            "input: {invalid:?}"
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
        assert_eq!(
            constant("decimal", invalid).unwrap_err().to_string(),
            "invalid exact decimal coefficient or power"
        );
    }
    for invalid in [
        json!({"digits":"1", "power":0}),
        json!({"digits":"1", "power":0, "negative":false, "extra":true}),
    ] {
        assert_eq!(
            constant("decimal", invalid).unwrap_err().to_string(),
            "invalid exact decimal token"
        );
    }
}
