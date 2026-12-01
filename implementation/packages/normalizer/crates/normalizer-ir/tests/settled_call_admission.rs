use normalizer_ir::carrier::SettledSteps;
use serde_json::{json, Value};

fn steps(action: Value) -> Result<SettledSteps, serde_json::Error> {
    serde_json::from_value(json!([action]))
}

#[test]
fn settled_calls_accept_only_closed_arguments() {
    let closed = json!({ "op": "var", "name": "arg" });
    let unclosed = json!({ "op": "value.undefined" });
    let invoke = |arg: Value| {
        json!({
            "op": "invoke_discard",
            "call": { "op": "invoke", "function": "helper", "args": [arg] }
        })
    };
    let detached = |arg: Value| {
        json!({
            "op": "start_detached", "port": "events", "site": "send", "args": [arg]
        })
    };

    for action in [invoke(closed.clone()), detached(closed)] {
        assert_eq!(steps(action).unwrap().as_slice().len(), 1);
    }
    for action in [invoke(unclosed.clone()), detached(unclosed)] {
        assert_eq!(
            steps(action).unwrap_err().to_string(),
            "unclosed operation in settled entry"
        );
    }
}
