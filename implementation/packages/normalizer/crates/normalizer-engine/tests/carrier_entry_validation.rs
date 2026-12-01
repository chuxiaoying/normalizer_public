use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, ExactDecimalOperator, Function, Loaded, Node, Origin, Parameter, Project, Ty,
    KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{
    Action, CallPart, DispatchGroup, EagerBooleanOperator, EntryContext, Port, PublicParameter,
    Record, State, StateKind,
};
use std::collections::{BTreeMap, BTreeSet};

fn probe(
    path: &str,
    parameters: BTreeMap<String, PublicParameter>,
    signature: Vec<Parameter>,
    returns: &str,
) -> Result<String, String> {
    probe_body(
        path,
        parameters,
        signature,
        returns,
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_integer(1),
        }),
    )
}

fn probe_body(
    path: &str,
    parameters: BTreeMap<String, PublicParameter>,
    signature: Vec<Parameter>,
    returns: &str,
    body: Node,
) -> Result<String, String> {
    let function = Function {
        params: signature,
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body,
    };
    let context = EntryContext {
        function: path.into(),
        returns: returns.into(),
        parameters,
        types: BTreeMap::from([(
            "Offer".into(),
            Record {
                fields: BTreeMap::from([("price".into(), "number".into())]),
            },
        )]),
        external_results: BTreeMap::new(),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::new(),
    };
    let entry = "Probe.run".to_string();
    let helper = Function {
        params: vec![],
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(2),
        }),
    };
    let void_helper = Function {
        params: vec![],
        returns: "unit".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::Const(AdmittedConstant {
            ty: Ty::Unit,
            value: math::builder::lit_null(),
        }),
    };
    let method = Function {
        params: vec![Parameter {
            name: "this".into(),
            typ: "ref?".into(),
        }],
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(2),
        }),
    };
    let project = Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec![entry.clone()],
        functions: BTreeMap::from([
            (entry.clone(), function),
            ("Probe.helper".into(), helper),
            ("Probe.void_helper".into(), void_helper),
            ("Probe.method".into(), method),
        ]),
        entry_contexts: BTreeMap::from([(entry.clone(), EngineContext(context))]),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: BTreeMap::new(),
    };
    let loaded = Loaded::from_carrier(project).unwrap();
    loaded.render_entry(&entry)
}

fn project_with_contexts(context_keys: &[&str]) -> Project {
    Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec!["Probe.run".into()],
        functions: BTreeMap::from([(
            "Probe.run".into(),
            Function {
                params: vec![],
                returns: "number".into(),
                origin: Origin {
                    path: "src/Probe.java".into(),
                    excerpt: String::new(),
                },
                body: Node::Const(AdmittedConstant {
                    ty: Ty::Integer,
                    value: math::builder::lit_int(1),
                }),
            },
        )]),
        entry_contexts: context_keys
            .iter()
            .map(|key| {
                (
                    (*key).into(),
                    EngineContext(EntryContext {
                        function: "src/Probe.java#Probe.run".into(),
                        returns: "number".into(),
                        parameters: BTreeMap::new(),
                        types: BTreeMap::new(),
                        external_results: BTreeMap::new(),
                        environment: BTreeMap::new(),
                        filter_state_to_observed: false,
                        dense_state_numbers: false,
                        executable_layouts: BTreeMap::new(),
                        open_references: BTreeSet::new(),
                        bound_port_locations: BTreeMap::new(),
                    }),
                )
            })
            .collect(),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: BTreeMap::new(),
    }
}

#[test]
fn selected_entries_require_matching_business_contexts() {
    for keys in [
        &[][..],
        &["Probe.other"][..],
        &["Probe.run", "Probe.other"][..],
    ] {
        let error = match Loaded::from_carrier(project_with_contexts(keys)) {
            Ok(_) => panic!("unexpectedly accepted contexts: {keys:?}"),
            Err(error) => error.to_string(),
        };
        assert!(
            error.contains("business source contexts must cover each selected entry"),
            "{error}"
        );
    }
    let loaded = Loaded::from_carrier(project_with_contexts(&["Probe.run"])).unwrap();
    assert_eq!(
        loaded.render_entry("Probe.run").unwrap(),
        probe(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number"
        )
        .unwrap()
    );
}

#[test]
fn state_write_requires_a_declared_scalar_path() {
    let run = |target: Vec<&str>| {
        let mut project = project_with_contexts(&["Probe.run"]);
        project
            .entry_contexts
            .get_mut("Probe.run")
            .unwrap()
            .0
            .environment
            .insert(
                "count".into(),
                State {
                    kind: StateKind::State,
                    source: "src/Probe.java#Probe.count".into(),
                    ty: Some("number".into()),
                    fields: BTreeMap::new(),
                },
            );
        let integer = |n| {
            Node::Const(AdmittedConstant {
                ty: Ty::Integer,
                value: math::builder::lit_int(n),
            })
        };
        project.functions.get_mut("Probe.run").unwrap().body = Node::Action {
            returns: Ty::Integer,
            steps: vec![
                Action::WriteState {
                    target: target.into_iter().map(str::to_owned).collect(),
                    value: integer(2),
                },
                Action::Return { value: integer(1) },
            ],
        };
        Loaded::from_carrier(project)
            .unwrap()
            .render_entry("Probe.run")
    };
    for (target, reason) in [
        (vec!["missing"], "undeclared state root"),
        (vec!["count", "missing"], "undeclared state field"),
    ] {
        let error = run(target).unwrap_err();
        assert!(error.contains("NORM-STATE-DECLARATION"), "{error}");
        assert!(error.contains(reason), "{error}");
        assert!(error.contains("result=not-produced"), "{error}");
    }
    let expected = "E:\n  count:\n    kind: state\n    source: src/Probe.java#Probe.count\n    type: number\nP:\n  parameters: {}\nR: '1'\nS:\n- write:\n    target: count\n    value: '2'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    assert_eq!(run(vec!["count"]).unwrap(), expected);
}

#[test]
fn executable_invocations_check_arity_and_argument_types() {
    let run = |function: &str, args| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Invoke {
                function: function.into(),
                args,
            },
        )
    };
    let integer = || {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(1),
        })
    };
    for (function, args, diagnostic) in [
        (
            "Probe.helper",
            vec![integer()],
            "executable argument count mismatch",
        ),
        (
            "Probe.method",
            vec![integer()],
            "executable argument type mismatch",
        ),
    ] {
        let error = run(function, args).unwrap_err();
        assert!(error.contains(diagnostic), "{error}");
        assert!(error.contains("result=not-produced"), "{error}");
    }
    let expected = "P:\n  parameters: {}\nR: '2'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    assert_eq!(run("Probe.helper", vec![]).unwrap(), expected);
}

#[test]
fn widening_accepts_references_and_rejects_scalar_type_erasure() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let run = |value| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps: vec![
                    Action::Discard {
                        value: Node::AsWideValue {
                            value: Box::new(value),
                        },
                    },
                    Action::Return { value: integer(1) },
                ],
            },
        )
    };
    for value in [
        integer(7),
        Node::Const(AdmittedConstant {
            ty: Ty::Bool,
            value: math::builder::lit_bool(true),
        }),
    ] {
        let error = run(value).unwrap_err();
        assert!(
            error.contains("wide carrier conversion cannot erase an acquired type or reference"),
            "{error}"
        );
        assert!(error.contains("result=not-produced"), "{error}");
    }
    let expected = "P:\n  parameters: {}\nR: '1'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    for value in [
        Node::Const(AdmittedConstant {
            ty: Ty::Ref,
            value: math::builder::lit_null(),
        }),
        Node::AllocateClosure {
            function: "Probe.helper".into(),
            captures: vec![],
            arity: 0,
        },
    ] {
        assert_eq!(run(value).unwrap(), expected);
    }
}

#[test]
fn standard_trim_requires_text_and_preserves_null_and_nonbreaking_space() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let text = |value| {
        Node::Const(AdmittedConstant {
            ty: Ty::Text,
            value,
        })
    };
    let run = |input, expected| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::If {
                cond: Box::new(Node::TextEqual {
                    left: Box::new(Node::TrimText {
                        value: Box::new(input),
                    }),
                    right: Box::new(expected),
                }),
                then: Box::new(integer(1)),
                otherwise: Box::new(integer(0)),
            },
        )
    };
    let error = run(integer(7), text(math::builder::lit_str("7"))).unwrap_err();
    assert!(
        error.contains("standard trim requires a nullable text operand"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let expected_output = "P:\n  parameters: {}\nR: '1'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    for (input, expected) in [
        (math::builder::lit_str("  A  "), math::builder::lit_str("A")),
        (
            math::builder::lit_str("\u{00a0}"),
            math::builder::lit_str("\u{00a0}"),
        ),
        (math::builder::lit_null(), math::builder::lit_null()),
    ] {
        assert_eq!(run(text(input), text(expected)).unwrap(), expected_output);
    }
}

#[test]
fn native_text_equality_requires_text_or_null_on_both_sides() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let text = |s: &str| {
        Node::Const(AdmittedConstant {
            ty: Ty::Text,
            value: math::builder::lit_str(s),
        })
    };
    let null = || {
        Node::Const(AdmittedConstant {
            ty: Ty::Text,
            value: math::builder::lit_null(),
        })
    };
    let run = |left, right| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::If {
                cond: Box::new(Node::TextEqual {
                    left: Box::new(left),
                    right: Box::new(right),
                }),
                then: Box::new(integer(1)),
                otherwise: Box::new(integer(0)),
            },
        )
    };
    for (left, right) in [(integer(7), text("seven")), (text("seven"), integer(7))] {
        let error = run(left, right).unwrap_err();
        assert!(
            error.contains("native text comparison requires text or null"),
            "{error}"
        );
        assert!(error.contains("result=not-produced"), "{error}");
    }
    for (left, right, value) in [
        (text("same"), text("same"), 1),
        (text("same"), text("different"), 0),
        (null(), null(), 1),
        (null(), text("same"), 0),
        (text("same"), null(), 0),
    ] {
        let expected = format!("P:\n  parameters: {{}}\nR: '{value}'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n");
        assert_eq!(run(left, right).unwrap(), expected);
    }
}

#[test]
fn port_effect_must_be_a_supported_execution_mode() {
    let run = |effect: &str| {
        let mut project = project_with_contexts(&["Probe.run"]);
        let mut port = Port::from_source(
            Origin {
                path: "src/Probe.java".into(),
                excerpt: String::new(),
            },
            "src/Probe.java#Probe.service.call".into(),
            vec![],
            Ty::Integer,
            vec![],
        );
        port.effect = effect.into();
        project.ports.insert("service.call".into(), port);
        Loaded::from_carrier(project)
            .unwrap()
            .render_entry("Probe.run")
    };
    let error = run("unknown").unwrap_err();
    assert!(
        error.contains("unsupported port effect; declare sync or async-barrier"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let expected = "P:\n  parameters: {}\nR: '1'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    for effect in ["sync", "async-barrier"] {
        assert_eq!(run(effect).unwrap(), expected);
    }
}

#[test]
fn selected_entries_require_unique_names_and_executable_bodies() {
    let mut missing = project_with_contexts(&["Probe.run"]);
    missing.functions.clear();
    let mut duplicate = project_with_contexts(&["Probe.run", "Probe.other"]);
    duplicate.entries.push("Probe.run".into());
    for project in [missing, duplicate] {
        let error = match Loaded::from_carrier(project) {
            Ok(_) => panic!("unexpectedly accepted an invalid entry declaration"),
            Err(error) => error.to_string(),
        };
        assert!(
            error.contains("executable program must have one body for every declared entry"),
            "{error}"
        );
    }
    let loaded = Loaded::from_carrier(project_with_contexts(&["Probe.run"])).unwrap();
    let expected = "P:\n  parameters: {}\nR: '1'\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    assert_eq!(loaded.render_entry("Probe.run").unwrap(), expected);
}

#[test]
fn dispatch_rejects_duplicate_labels_and_preserves_fallthrough() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let group = |labels, fallback, falls_through, value| DispatchGroup {
        labels,
        text_labels: vec![],
        fallback,
        falls_through,
        body: vec![Action::AssignLocal {
            name: "x".into(),
            value: integer(value),
        }],
    };
    let run = |selector, groups| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps: vec![
                    Action::Let {
                        name: "x".into(),
                        value: integer(0),
                    },
                    Action::Dispatch {
                        selector: integer(selector),
                        groups,
                    },
                    Action::Return {
                        value: Node::Var { name: "x".into() },
                    },
                ],
            },
        )
    };
    let duplicate = run(
        1,
        vec![
            group(vec![1], false, false, 1),
            group(vec![1], false, false, 2),
        ],
    )
    .unwrap_err();
    assert!(
        duplicate.contains("dispatch label must be unique"),
        "{duplicate}"
    );
    assert!(duplicate.contains("result=not-produced"), "{duplicate}");
    for (selector, result) in [(1, 2), (2, 2), (3, 3)] {
        let actual = run(
            selector,
            vec![
                group(vec![1], false, true, 1),
                group(vec![2], false, false, 2),
                group(vec![], true, false, 3),
            ],
        )
        .unwrap();
        let expected = probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            integer(result),
        )
        .unwrap();
        assert_eq!(actual, expected);
    }
}

#[test]
fn discarded_invocation_requires_a_void_executable_call() {
    let integer = || {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(2),
        })
    };
    let invoke = |name: &str| Node::Invoke {
        function: name.into(),
        args: vec![],
    };
    let run = |call| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps: vec![
                    Action::InvokeDiscard { call },
                    Action::Return { value: integer() },
                ],
            },
        )
    };
    for (call, diagnostic) in [
        (integer(), "void call requires an executable target"),
        (
            invoke("Probe.helper"),
            "discarded invocation requires a void result",
        ),
    ] {
        let error = run(call).unwrap_err();
        assert!(error.contains(diagnostic), "{error}");
        assert!(error.contains("result=not-produced"), "{error}");
    }
    let expected = probe_body(
        "src/Probe.java#Probe.run",
        BTreeMap::new(),
        vec![],
        "number",
        integer(),
    )
    .unwrap();
    assert_eq!(run(invoke("Probe.void_helper")).unwrap(), expected);
}

#[test]
fn unresolved_variable_fails_instead_of_producing_a_result() {
    let error = probe_body(
        "src/Probe.java#Probe.run",
        BTreeMap::new(),
        vec![],
        "number",
        Node::Var {
            name: "missing".into(),
        },
    )
    .unwrap_err();
    assert!(error.contains("unknown variable missing"), "{error}");
    assert!(error.contains("result=not-produced"), "{error}");
    assert!(probe(
        "src/Probe.java#Probe.run",
        BTreeMap::new(),
        vec![],
        "number"
    )
    .is_ok());
}

#[test]
fn local_assignment_requires_an_existing_slot_of_the_same_type() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let run = |steps| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps,
            },
        )
    };
    let assign = |value| Action::AssignLocal {
        name: "x".into(),
        value,
    };
    let error = run(vec![assign(integer(2))]).unwrap_err();
    assert!(
        error.contains("assignment requires an existing frame slot"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");

    let declaration = || Action::Let {
        name: "x".into(),
        value: integer(1),
    };
    let wrong_type = Node::Const(AdmittedConstant {
        ty: Ty::Bool,
        value: math::builder::lit_bool(true),
    });
    let error = run(vec![declaration(), assign(wrong_type)]).unwrap_err();
    assert!(
        error.contains("assignment value does not match the frame slot type"),
        "{error}"
    );

    let result = run(vec![
        declaration(),
        assign(integer(2)),
        Action::Return {
            value: Node::Var { name: "x".into() },
        },
    ])
    .unwrap();
    let expected = probe_body(
        "src/Probe.java#Probe.run",
        BTreeMap::new(),
        vec![],
        "number",
        integer(2),
    )
    .unwrap();
    assert_eq!(result, expected);
}

#[test]
fn exception_payload_requires_a_supported_text_constructor() {
    let run = |class: &str, payload| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps: vec![Action::Throw {
                    class: class.into(),
                    payload: Some(payload),
                }],
            },
        )
    };
    let text = || {
        Node::Const(AdmittedConstant {
            ty: Ty::Text,
            value: math::builder::lit_str("invalid account"),
        })
    };
    let error = run("java.lang.NullPointerException", text()).unwrap_err();
    assert!(
        error.contains("throw payload requires a declared native text constructor"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let error = run(
        "java.lang.IllegalArgumentException",
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(2),
        }),
    )
    .unwrap_err();
    assert!(
        error.contains("throw payload must be acquired text"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let actual = run("java.lang.IllegalArgumentException", text()).unwrap();
    assert_eq!(
        actual,
        "P:\n  parameters: {}\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\nthrows:\n- payload: '\"invalid account\"'\n  type: java.lang.IllegalArgumentException\n  when: 'true'\n"
    );
}

#[test]
fn throw_requires_a_declared_exception_class() {
    let run = |steps| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps,
            },
        )
    };
    let error = run(vec![Action::Throw {
        class: "example.Unknown".into(),
        payload: None,
    }])
    .unwrap_err();
    assert!(
        error.contains("throw requires a declared exception class"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let integer = Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(2),
    });
    let class = "java.lang.IllegalArgumentException";
    let handled = run(vec![Action::Catch {
        classes: vec![class.into()],
        body: vec![Action::Throw {
            class: class.into(),
            payload: None,
        }],
        handler: vec![Action::Return {
            value: integer.clone(),
        }],
    }])
    .unwrap();
    let expected = probe_body(
        "src/Probe.java#Probe.run",
        BTreeMap::new(),
        vec![],
        "number",
        integer,
    )
    .unwrap();
    assert_eq!(handled, expected);
}

#[test]
fn rethrow_requires_handler_and_preserves_caught_exception() {
    let run = |steps| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            Node::Action {
                returns: Ty::Integer,
                steps,
            },
        )
    };
    let error = run(vec![Action::Rethrow]).unwrap_err();
    assert!(
        error.contains("rethrow requires an enclosing catch handler"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");

    let class = "java.lang.IllegalArgumentException";
    let throw = || Action::Throw {
        class: class.into(),
        payload: None,
    };
    let direct = run(vec![throw()]).unwrap();
    let rethrown = run(vec![Action::Catch {
        classes: vec![class.into()],
        body: vec![throw()],
        handler: vec![Action::Rethrow],
    }])
    .unwrap();
    assert_eq!(rethrown, direct);
    assert!(rethrown.contains(class), "{rethrown}");
}

#[test]
fn executable_calls_require_a_registered_target() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let expected = run(Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(2),
    }))
    .unwrap();
    let forms: Vec<Box<dyn Fn(&str) -> Node>> = vec![
        Box::new(|target| Node::Invoke {
            function: target.into(),
            args: vec![],
        }),
        Box::new(|target| Node::InvokeArguments {
            function: target.into(),
            arguments: vec![],
            defaults: vec![],
        }),
    ];
    for form in forms {
        let error = run(form("Probe.missing")).unwrap_err();
        assert!(error.contains("unknown executable call target"), "{error}");
        assert!(error.contains("result=not-produced"), "{error}");
        assert_eq!(run(form("Probe.helper")).unwrap(), expected);
    }
    let object = |target: &str| Node::InvokeObject {
        function: target.into(),
        args: vec![],
    };
    assert!(run(object("Probe.missing"))
        .unwrap_err()
        .contains("unknown executable call target"));
    assert!(run(object("Probe.helper"))
        .unwrap_err()
        .contains("method needs its acquired receiver"));
}

#[test]
fn array_length_requires_an_acquired_array() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let length = |array| Node::ArrayLength {
        array: Box::new(array),
    };

    let error = run(length(integer(2))).unwrap_err();
    assert!(
        error.contains("length requires an acquired dense array"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let array = Node::NewIntegerArray {
        values: vec![integer(4), integer(5)],
    };
    assert_eq!(run(length(array)).unwrap(), run(integer(2)).unwrap());
}

#[test]
fn spread_argument_requires_an_acquired_numeric_tuple() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let call = |value| Node::InvokeArguments {
        function: "Probe.helper".into(),
        arguments: vec![CallPart::Spread { value }],
        defaults: vec![],
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };

    let error = run(call(integer(1))).unwrap_err();
    assert!(
        error.contains("spread requires an acquired numeric tuple"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let text_vector = Node::Const(AdmittedConstant {
        ty: Ty::Vector(Box::new(Ty::Text)),
        value: math::builder::array_lit(vec![math::builder::lit_str("not numeric")]),
    });
    let error = run(call(text_vector)).unwrap_err();
    assert!(
        error.contains("spread requires an acquired numeric tuple"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    assert_eq!(
        run(call(Node::NumberVector { items: vec![] })).unwrap(),
        run(integer(2)).unwrap()
    );
}

#[test]
fn presence_test_requires_a_reference_like_value() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let branch = |value| Node::If {
        cond: Box::new(Node::ReferencePresent {
            value: Box::new(value),
        }),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };

    let error = run(branch(integer(42))).unwrap_err();
    assert!(
        error.contains("presence requires an acquired reference-like value"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    for (value, expected) in [
        (math::builder::lit_str("ready"), 1),
        (math::builder::lit_null(), 0),
    ] {
        let text = Node::Const(AdmittedConstant {
            ty: Ty::Text,
            value,
        });
        assert_eq!(run(branch(text)).unwrap(), run(integer(expected)).unwrap());
    }
}

#[test]
fn increment_requires_an_existing_integer_slot_and_returns_the_selected_version() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let update = |yields_new| Node::UpdateIntegerLocal {
        name: "x".into(),
        delta: 1,
        yields_new,
    };
    let error = run(update(true)).unwrap_err();
    assert!(
        error.contains("increment needs an acquired local slot"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");

    for (yields_new, expected) in [(true, 2), (false, 1)] {
        let action = Node::Action {
            returns: Ty::Integer,
            steps: vec![
                Action::Let {
                    name: "x".into(),
                    value: integer(1),
                },
                Action::Return {
                    value: update(yields_new),
                },
            ],
        };
        assert_eq!(run(action).unwrap(), run(integer(expected)).unwrap());
    }
}

#[test]
fn callback_requires_an_acquired_closure_and_preserves_null_failure() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let invoke = |callee| Node::InvokeClosure {
        callee: Box::new(callee),
        missing: "java.lang.NullPointerException".into(),
        returns: Ty::Integer,
    };
    let reference = |value| Node::Const(AdmittedConstant { ty: Ty::Ref, value });
    let error = run(invoke(reference(math::builder::heap_ref(99)))).unwrap_err();
    assert!(
        error.contains("callback must use a closed acquired closure"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");

    let closure = Node::AllocateClosure {
        function: "Probe.helper".into(),
        captures: vec![],
        arity: 0,
    };
    let expected = Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(2),
    });
    assert_eq!(run(invoke(closure)).unwrap(), run(expected).unwrap());
    let null_result = run(invoke(reference(math::builder::lit_null()))).unwrap();
    assert!(
        null_result.contains("java.lang.NullPointerException"),
        "{null_result}"
    );
}

#[test]
fn eager_projection_requires_a_bound_record_array() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let project = || Action::ProjectEagerIntegerField {
        binding: "prices".into(),
        source: "offers".into(),
        link: "".into(),
        leaf: "price".into(),
        optional: false,
    };
    let action = |prefix: Vec<Action>| {
        let mut steps = prefix;
        steps.push(project());
        steps.push(Action::Return { value: integer(1) });
        Node::Action {
            returns: Ty::Integer,
            steps,
        }
    };
    let run = |params, signature, body| {
        probe_body(
            "src/Probe.java#Probe.run",
            params,
            signature,
            "number",
            body,
        )
    };
    let missing = run(BTreeMap::new(), vec![], action(vec![])).unwrap_err();
    assert!(
        missing.contains("eager projection needs an acquired input array"),
        "{missing}"
    );
    let wrong = run(
        BTreeMap::new(),
        vec![],
        action(vec![Action::Let {
            name: "offers".into(),
            value: integer(3),
        }]),
    )
    .unwrap_err();
    assert!(
        wrong.contains("eager projection needs its bound record array"),
        "{wrong}"
    );
    for error in [&missing, &wrong] {
        assert!(error.contains("result=not-produced"), "{error}");
    }

    let params = BTreeMap::from([(
        "offers".into(),
        PublicParameter {
            position: 0,
            ty: "Offer[]".into(),
        },
    )]);
    let signature = vec![Parameter {
        name: "offers".into(),
        typ: "seq<ref?>".into(),
    }];
    assert!(run(params, signature, action(vec![])).is_ok());
}

#[test]
fn local_object_write_requires_a_declared_layout_field() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let object = || Node::NewObject {
        nominal: "Box".into(),
        fields: BTreeMap::from([(
            "count".into(),
            AdmittedConstant {
                ty: Ty::Integer,
                value: math::builder::lit_int(1),
            },
        )]),
        initializers: vec![],
    };
    let variable = || Node::Var { name: "box".into() };
    let action = |field: &str| Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::Let {
                name: "box".into(),
                value: object(),
            },
            Action::StoreObjectField {
                object: variable(),
                field: field.into(),
                value: integer(2),
            },
            Action::Return {
                value: Node::ObjectField {
                    object: Box::new(variable()),
                    field: "count".into(),
                    returns: Ty::Integer,
                },
            },
        ],
    };
    let error = run(action("missing")).unwrap_err();
    assert!(
        error.contains("write must use a field from the local object's layout"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    assert_eq!(run(action("count")).unwrap(), run(integer(2)).unwrap());
}

#[test]
fn virtual_dispatch_requires_receiver_mapping_and_executable_body() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let call = |targets| Node::InvokeVirtual {
        targets,
        receiver: Box::new(Node::NewObject {
            nominal: "Box".into(),
            fields: BTreeMap::new(),
            initializers: vec![],
        }),
        args: vec![],
        returns: Ty::Integer,
    };

    for (targets, expected) in [
        (
            BTreeMap::new(),
            "dispatch target missing from checked receiver layout",
        ),
        (
            BTreeMap::from([("Box".into(), "Probe.missing".into())]),
            "virtual target has no checked executable body",
        ),
    ] {
        let error = run(call(targets)).unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("result=not-produced"), "{error}");
    }
    let actual = run(call(BTreeMap::from([(
        "Box".into(),
        "Probe.method".into(),
    )])))
    .unwrap();
    let expected = run(Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(2),
    }))
    .unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn abrupt_operands_preserve_exception_and_skip_remaining_work() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let abort = || Node::InvokeClosure {
        callee: Box::new(Node::Const(AdmittedConstant {
            ty: Ty::Ref,
            value: math::builder::lit_null(),
        })),
        missing: "java.lang.NullPointerException".into(),
        returns: Ty::Integer,
    };
    let unreachable = || Node::Var {
        name: "must_not_be_read".into(),
    };
    let text_comparison = Node::If {
        cond: Box::new(Node::WideTextLiteralEqual {
            value: Box::new(abort()),
            literal: Box::new(unreachable()),
        }),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };
    let affine = Node::AffineRecurrence {
        value: Box::new(abort()),
        boundary: 0,
        base: 0,
        step: 1,
        increment: 1,
    };
    let initial = Node::RectangularCount {
        initial: Box::new(abort()),
        increment: 1,
        bounds: vec![(unreachable(), false)],
    };
    let bound = Node::RectangularCount {
        initial: Box::new(integer(0)),
        increment: 1,
        bounds: vec![(abort(), false), (unreachable(), false)],
    };
    let expected = run(abort()).unwrap();
    assert!(
        expected.contains("java.lang.NullPointerException"),
        "{expected}"
    );
    for expression in [text_comparison, affine, initial, bound] {
        assert_eq!(run(expression).unwrap(), expected);
    }
}

#[test]
fn abrupt_identity_operands_skip_checks_and_preserve_exception() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let abort = || Node::InvokeClosure {
        callee: Box::new(Node::Const(AdmittedConstant {
            ty: Ty::Ref,
            value: math::builder::lit_null(),
        })),
        missing: "java.lang.NullPointerException".into(),
        returns: Ty::Integer,
    };
    let branch = |cond| Node::If {
        cond: Box::new(cond),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };
    let undefined = branch(Node::IsUndefined {
        value: Box::new(abort()),
    });
    let closure = branch(Node::SameClosure {
        left: Box::new(abort()),
        right: Box::new(Node::Var {
            name: "must_not_be_read".into(),
        }),
    });
    let cell = branch(Node::ReferencePresent {
        value: Box::new(Node::ReadCell {
            cell: Box::new(abort()),
        }),
    });
    let expected = run(abort()).unwrap();
    assert!(
        expected.contains("java.lang.NullPointerException"),
        "{expected}"
    );
    for expression in [undefined, closure, cell] {
        assert_eq!(run(expression).unwrap(), expected);
    }
}

#[test]
fn record_parameter_integer_field_keeps_its_declared_path() {
    let params = BTreeMap::from([(
        "offer".into(),
        PublicParameter {
            position: 0,
            ty: "Offer".into(),
        },
    )]);
    let signature = vec![Parameter {
        name: "offer".into(),
        typ: "record<price:number>".into(),
    }];
    let field = |name: &str| Node::Field {
        value: Box::new(Node::Var {
            name: "offer".into(),
        }),
        name: name.into(),
    };
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            params.clone(),
            signature.clone(),
            "number",
            body,
        )
    };
    let result = run(field("price")).unwrap();
    assert!(result.contains("offer.price"), "{result}");
    let error = run(field("missing")).unwrap_err();
    assert!(error.contains("unknown record field"), "{error}");
    assert!(error.contains("result=not-produced"), "{error}");
}

#[test]
fn certified_induction_rejects_abrupt_or_ambiguous_completion() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let boolean = |b| {
        Node::Const(AdmittedConstant {
            ty: Ty::Bool,
            value: math::builder::lit_bool(b),
        })
    };
    let loop_body = |condition, body| Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::ClosedInductionLoop {
                max_iterations: 1,
                setup: vec![],
                condition,
                update: vec![],
                body,
            },
            Action::Return { value: integer(2) },
        ],
    };
    let abort = Node::InvokeClosure {
        callee: Box::new(Node::Const(AdmittedConstant {
            ty: Ty::Ref,
            value: math::builder::lit_null(),
        })),
        missing: "java.lang.NullPointerException".into(),
        returns: Ty::Bool,
    };
    let empty_run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let abrupt = empty_run(loop_body(abort, vec![])).unwrap_err();
    assert!(
        abrupt.contains("certified induction test has an abrupt completion"),
        "{abrupt}"
    );
    let transfer = empty_run(loop_body(
        boolean(true),
        vec![Action::Return { value: integer(3) }],
    ))
    .unwrap_err();
    assert!(
        transfer.contains("certified induction body has an unmodeled transfer"),
        "{transfer}"
    );

    let params = BTreeMap::from([(
        "flag".into(),
        PublicParameter {
            position: 0,
            ty: "bool".into(),
        },
    )]);
    let signature = vec![Parameter {
        name: "flag".into(),
        typ: "bool".into(),
    }];
    let guarded = Action::Guarded {
        condition: Node::Var {
            name: "flag".into(),
        },
        body: vec![Action::Return { value: integer(3) }],
    };
    let ambiguous = probe_body(
        "src/Probe.java#Probe.run",
        params,
        signature,
        "number",
        loop_body(boolean(true), vec![guarded]),
    )
    .unwrap_err();
    assert!(
        ambiguous.contains("certified induction must have one acquired body outcome"),
        "{ambiguous}"
    );
    for error in [&abrupt, &transfer, &ambiguous] {
        assert!(error.contains("result=not-produced"), "{error}");
    }
    assert_eq!(
        empty_run(loop_body(boolean(false), vec![])).unwrap(),
        empty_run(integer(2)).unwrap()
    );
}

#[test]
fn eager_boolean_requires_boolean_operands_and_evaluates_both() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let boolean = |value| {
        Node::Const(AdmittedConstant {
            ty: Ty::Bool,
            value: math::builder::lit_bool(value),
        })
    };
    let eager = |left, right| Node::EagerBoolean {
        operator: EagerBooleanOperator::And,
        left: Box::new(left),
        right: Box::new(right),
    };
    let branch = |cond| Node::If {
        cond: Box::new(cond),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };
    for expr in [
        eager(integer(3), boolean(true)),
        eager(boolean(true), integer(3)),
    ] {
        let error = run(branch(expr)).unwrap_err();
        assert!(
            error.contains("eager Boolean operation requires two Boolean operands"),
            "{error}"
        );
        assert!(error.contains("result=not-produced"), "{error}");
    }
    assert_eq!(
        run(branch(eager(boolean(true), boolean(true)))).unwrap(),
        run(integer(1)).unwrap()
    );
    let abort = || Node::InvokeClosure {
        callee: Box::new(Node::Const(AdmittedConstant {
            ty: Ty::Ref,
            value: math::builder::lit_null(),
        })),
        missing: "java.lang.NullPointerException".into(),
        returns: Ty::Bool,
    };
    let result = run(branch(eager(boolean(false), abort()))).unwrap();
    assert!(
        result.contains("java.lang.NullPointerException"),
        "{result}"
    );
}

#[test]
fn ordered_comparison_requires_integers_but_boolean_equality_is_allowed() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let boolean = |b| {
        Node::Const(AdmittedConstant {
            ty: Ty::Bool,
            value: math::builder::lit_bool(b),
        })
    };
    let branch = |cond| Node::If {
        cond: Box::new(cond),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };
    let less = |left, right| Node::Lt {
        left: Box::new(left),
        right: Box::new(right),
    };
    let equal = |left, right| Node::Eq {
        left: Box::new(left),
        right: Box::new(right),
    };

    let error = run(branch(less(boolean(false), boolean(true)))).unwrap_err();
    assert!(
        error.contains("ordered comparison requires numbers"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let expected = run(integer(1)).unwrap();
    assert_eq!(run(branch(less(integer(1), integer(2)))).unwrap(), expected);
    assert_eq!(
        run(branch(equal(boolean(true), boolean(true)))).unwrap(),
        expected
    );
}

#[test]
fn nullable_array_parameter_retains_its_null_guard() {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let body = || Node::If {
        cond: Box::new(Node::ArrayNullTest {
            array: Box::new(Node::Var {
                name: "values".into(),
            }),
            present: false,
        }),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };
    let run = |domain: &str, expression| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::from([(
                "values".into(),
                PublicParameter {
                    position: 0,
                    ty: domain.into(),
                },
            )]),
            vec![Parameter {
                name: "values".into(),
                typ: "seq<number>".into(),
            }],
            "number",
            expression,
        )
    };
    let nonnull = run("number[]", body()).unwrap();
    assert_eq!(nonnull, run("number[]", integer(0)).unwrap());
    let nullable = run("number[]?", body()).unwrap();
    assert_ne!(nullable, run("number[]?", integer(0)).unwrap());
    assert!(
        nullable.contains("null") && nullable.contains("values"),
        "{nullable}"
    );
    let vector = probe_body(
        "src/Probe.java#Probe.run",
        BTreeMap::from([(
            "values".into(),
            PublicParameter {
                position: 0,
                ty: "number[]?".into(),
            },
        )]),
        vec![Parameter {
            name: "values".into(),
            typ: "vector<number>".into(),
        }],
        "number",
        integer(0),
    );
    assert!(vector.is_ok(), "{:?}", vector.err());
}

#[test]
fn decimal_product_requires_two_exact_decimal_operands() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let decimal = |coefficient: i64, scale: u32| {
        Node::Const(AdmittedConstant {
            ty: Ty::Decimal,
            value: math::domains::decimal::literal(coefficient.into(), scale),
        })
    };
    let product = |left, right| Node::DecimalProduct {
        left: Box::new(left),
        right: Box::new(right),
    };
    let branch = |value| Node::If {
        cond: Box::new(Node::ExactDecimalBinary {
            operator: ExactDecimalOperator::Eq,
            left: Box::new(value),
            right: Box::new(integer(3)),
        }),
        then: Box::new(integer(1)),
        otherwise: Box::new(integer(0)),
    };
    for value in [
        product(integer(2), decimal(15i64, 1)),
        product(decimal(15i64, 1), integer(2)),
    ] {
        let error = run(branch(value)).unwrap_err();
        assert!(
            error.contains("decimal product requires two exact decimals"),
            "{error}"
        );
        assert!(error.contains("result=not-produced"), "{error}");
    }
    assert_eq!(
        run(branch(product(decimal(15i64, 1), decimal(2i64, 0)))).unwrap(),
        run(integer(1)).unwrap()
    );
}

#[test]
fn lexical_cell_requires_a_known_allocation_and_retains_closure() {
    let run = |body| {
        probe_body(
            "src/Probe.java#Probe.run",
            BTreeMap::new(),
            vec![],
            "number",
            body,
        )
    };
    let call = |cell| Node::InvokeClosure {
        callee: Box::new(Node::ReadCell {
            cell: Box::new(cell),
        }),
        missing: "java.lang.NullPointerException".into(),
        returns: Ty::Integer,
    };
    let unknown = Node::Const(AdmittedConstant {
        ty: Ty::Ref,
        value: math::builder::heap_ref(99),
    });
    let error = run(call(unknown)).unwrap_err();
    assert!(
        error.contains("lexical cell requires a known allocation"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");

    let cell = || Node::Var {
        name: "cell".into(),
    };
    let body = Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::Let {
                name: "cell".into(),
                value: Node::NewCell,
            },
            Action::StoreCell {
                cell: cell(),
                value: Node::AllocateClosure {
                    function: "Probe.helper".into(),
                    captures: vec![],
                    arity: 0,
                },
            },
            Action::Return {
                value: call(cell()),
            },
        ],
    };
    let expected = Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(2),
    });
    assert_eq!(run(body).unwrap(), run(expected).unwrap());
}
#[test]
fn invalid_carrier_entry_bindings_return_diagnostics() {
    for path in [
        "src\\Probe.java#Probe.run",
        "src//Probe.java#Probe.run",
        "src/../Probe.java#Probe.run",
        "src/Probe.java#",
        "src/Probe.java#Probe#run",
    ] {
        let r = probe(path, BTreeMap::new(), vec![], "number").expect_err(path);
        assert!(
            r.contains(
                "business entry needs an unambiguous project-relative source path and invocation"
            ),
            "{path}: {r}"
        );
    }
    let gap = BTreeMap::from([(
        "x".into(),
        PublicParameter {
            position: 1,
            ty: "number".into(),
        },
    )]);
    assert!(probe("src/Probe.java#Probe.run", gap, vec![], "number")
        .unwrap_err()
        .contains("invalid business parameter positions"));
    let mismatch = BTreeMap::from([(
        "x".into(),
        PublicParameter {
            position: 0,
            ty: "bool".into(),
        },
    )]);
    let sig = vec![Parameter {
        name: "x".into(),
        typ: "number".into(),
    }];
    assert!(probe("src/Probe.java#Probe.run", mismatch, sig, "number")
        .unwrap_err()
        .contains("adapter parameter x disagrees with its declared domain bool"));
    assert!(
        probe("src/Probe.java#Probe.run", BTreeMap::new(), vec![], "bool")
            .unwrap_err()
            .contains("adapter result disagrees with declared domain bool")
    );
}
