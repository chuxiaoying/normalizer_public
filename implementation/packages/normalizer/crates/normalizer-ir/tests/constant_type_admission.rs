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
