use normalizer_ir::carrier::Port;
use serde_json::{json, Value};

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
