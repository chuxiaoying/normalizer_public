use normalizer_ir::carrier::{Origin, Parameter, Port};
use normalizer_ir::executable::ValueType;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn port(observation: Value) -> Result<Port, serde_json::Error> {
    serde_json::from_value(json!({
        "origin": { "path": "service.ts", "excerpt": "send" },
        "endpoint": "send",
        "params": [],
        "returns": "unit",
        "throws": [],
        "heap_effect": "none",
        "argument_observation": observation,
        "effect": "sync"
    }))
}

#[test]
fn port_requires_immutable_argument_observation() {
    let accepted = port(json!("immutable_value")).unwrap();
    assert_eq!(accepted.endpoint, "send");
    for unsupported in ["mutable_reference", "", "IMMUTABLE_VALUE"] {
        assert_eq!(
            port(json!(unsupported)).unwrap_err().to_string(),
            "unsupported port observation contract"
        );
    }
    assert!(port(json!(true))
        .unwrap_err()
        .to_string()
        .contains("expected a string"));
}

#[test]
fn source_port_record_requires_valid_field_names_and_state_types() {
    let record = |name: &str, ty| ValueType::Record(BTreeMap::from([(name.to_owned(), ty)]));
    let build = |ty| {
        Port::from_source(
            Origin {
                path: "service.ts".into(),
                excerpt: "send".into(),
            },
            "send".into(),
            vec![Parameter {
                name: "item".into(),
                typ: ty,
            }],
            ValueType::Unit,
            vec![],
        )
    };
    let valid = record("count", ValueType::Integer);
    assert_eq!(build(valid.clone()).parameter_type(0).unwrap(), valid);
    for invalid in [
        record("bad.name", ValueType::Integer),
        record("task", ValueType::Task(Box::new(ValueType::Integer))),
    ] {
        assert_eq!(
            build(invalid).parameter_type(0).unwrap_err(),
            "invalid/duplicate record field"
        );
    }
}
