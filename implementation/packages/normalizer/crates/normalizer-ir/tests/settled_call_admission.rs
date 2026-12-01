use normalizer_ir::carrier::{Action, SettledSteps};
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

#[test]
fn settled_entry_preserves_synchronous_call_binding_and_site() {
    for port in [Some("audit"), None] {
        let parsed = steps(json!({
            "op": "call_sync", "port": port, "target": "submit", "site": "site-1"
        }))
        .unwrap();
        let [Action::CallSync {
            port: actual_port,
            target,
            site,
        }] = parsed.as_slice()
        else {
            panic!("synchronous call must remain in the settled entry");
        };
        assert_eq!(actual_port.as_deref(), port);
        assert_eq!(target, "submit");
        assert_eq!(site, "site-1");
    }
}
