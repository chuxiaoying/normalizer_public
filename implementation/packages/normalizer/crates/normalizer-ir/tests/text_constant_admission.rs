use normalizer_ir::carrier::AdmittedConstant;
use serde_json::{json, Value};

fn text_constant(value: Value) -> Result<AdmittedConstant, serde_json::Error> {
    serde_json::from_value(json!({ "type": "text?", "value": value }))
}

#[test]
fn nullable_text_accepts_strings_and_utf16_units_but_rejects_other_values() {
    let plain = text_constant(json!("ok")).unwrap();
    assert_eq!(
        plain.value.as_lit().unwrap().text_units(),
        Some(vec![111, 107])
    );

    let unpaired_surrogate = text_constant(json!([55296])).unwrap();
    assert_eq!(
        unpaired_surrogate.value.as_lit().unwrap().text_units(),
        Some(vec![55296])
    );
    assert!(text_constant(Value::Null).unwrap().value.is_null());

    for invalid in [json!(true), json!([65536]), json!([-1]), json!(["x"])] {
        let error = text_constant(invalid).unwrap_err();
        assert_eq!(error.to_string(), "invalid text constant");
    }
}
