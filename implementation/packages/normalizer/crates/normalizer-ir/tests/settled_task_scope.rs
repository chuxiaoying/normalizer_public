use normalizer_ir::carrier::SettledSteps;
use serde_json::json;

#[test]
fn nested_scopes_only_inherit_tasks_started_before_the_scope() {
    let call = json!({"op": "task_invoke", "name": "pending", "port": "read",
        "site": "read_once", "args": []});
    let wait = json!({"op": "task_wait", "name": "result",
        "task": {"op": "var", "name": "pending"}});
    let condition = json!({"op": "const", "type": "bool", "value": true});

    let enclosed_wait = json!({"op": "guarded", "condition": condition, "body": [wait]});
    assert!(serde_json::from_value::<SettledSteps>(json!([call, enclosed_wait])).is_ok());

    for steps in [
        json!([enclosed_wait, call]),
        json!([
            {"op": "guarded", "condition": condition, "body": [call]},
            wait
        ]),
        json!([{"op": "branch", "condition": condition, "yes": [call], "no": [wait]}]),
        json!([{"op": "catch", "classes": [], "body": [call], "handler": [wait]}]),
    ] {
        let error = serde_json::from_value::<SettledSteps>(steps).unwrap_err();
        assert!(error
            .to_string()
            .contains("wait requires a locally started task"));
    }
}
