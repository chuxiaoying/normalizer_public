use normalizer_ir::executable::ValueType;
use std::collections::BTreeMap;

#[test]
fn record_type_rejects_malformed_fields_and_unknown_types() {
    let expected = ValueType::Record(BTreeMap::from([
        ("count".to_owned(), ValueType::Integer),
        (
            "items".to_owned(),
            ValueType::Vector(Box::new(ValueType::Text)),
        ),
    ]).into());
    assert_eq!(
        ValueType::parse_wire("record<count:number,items:vector<text?>>").unwrap(),
        expected
    );

    for (input, expected_error) in [
        ("unknown_type", "unsupported type unknown_type"),
        ("record<count>", "record field needs name:type"),
        ("record<count:number>>", "unbalanced record field type"),
        (
            "record<items:vector<number>",
            "unbalanced record field type",
        ),
    ] {
        assert_eq!(
            ValueType::parse_wire(input).unwrap_err(),
            expected_error,
            "input: {input}"
        );
    }
}
