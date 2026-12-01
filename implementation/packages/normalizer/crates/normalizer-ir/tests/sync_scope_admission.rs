use normalizer_ir::carrier::Node;
use serde_json::{json, Value};

fn sync_scope(action: Value) -> Result<Node, serde_json::Error> {
    serde_json::from_value(json!({ "op": "action", "returns": "unit", "steps": [action] }))
}

#[test]
fn nested_sync_scopes_reject_tasks_in_each_child_scope() {
    let dispatch = |body: Value| {
        json!({
            "op": "dispatch", "selector": {"op":"var", "name":"x"},
            "groups": [{"labels":[1], "fallback":false, "falls_through":false, "body":[body]}]
        })
    };
    let loop_part = |part: &str, child: Value| {
        let mut action = json!({"op":"bounded_loop", "max_iterations":2,
            "setup":[], "condition":{"op":"var","name":"x"}, "update":[], "body":[]});
        action[part] = json!([child]);
        action
    };
    let unwind_part = |part: &str, child: Value| {
        let mut action = json!({"op":"unwind", "protected":[], "cleanup":[]});
        action[part] = json!([child]);
        action
    };
    let handle_body = |child: Value| json!({"op":"handle", "body":[child], "handlers":[]});
    let handle_handler = |child: Value| {
        json!({"op":"handle", "body":[],
        "handlers":[{"classes":["Error"], "body":[child]}]})
    };

    let wrappers: Vec<Box<dyn Fn(Value) -> Value>> = vec![
        Box::new(dispatch),
        Box::new(|child| loop_part("setup", child)),
        Box::new(|child| loop_part("update", child)),
        Box::new(|child| loop_part("body", child)),
        Box::new(|child| unwind_part("protected", child)),
        Box::new(|child| unwind_part("cleanup", child)),
        Box::new(handle_body),
        Box::new(handle_handler),
    ];
    for wrap in wrappers {
        assert!(sync_scope(wrap(json!({"op":"rethrow"}))).is_ok());
        let task = json!({"op":"task_invoke", "name":"t", "port":"p", "site":"s", "args":[]});
        assert_eq!(
            sync_scope(wrap(task)).unwrap_err().to_string(),
            "synchronous scope contains a task or an unadmitted operation"
        );
    }
}
