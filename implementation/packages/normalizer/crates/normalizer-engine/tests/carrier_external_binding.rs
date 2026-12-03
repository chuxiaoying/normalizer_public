use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, Parameter, Port, PublicParameter, Record};
use std::collections::{BTreeMap, BTreeSet};

fn invoke(has_port: bool, has_binding: bool, invalid_snapshot: bool) -> Result<String, String> {
    invoke_with_argument(
        has_port,
        has_binding,
        invalid_snapshot,
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(3),
        }),
    )
}

fn invoke_with_argument(
    has_port: bool,
    has_binding: bool,
    invalid_snapshot: bool,
    argument: Node,
) -> Result<String, String> {
    invoke_config(has_port, has_binding, invalid_snapshot, argument, false)
}

fn invoke_config(
    has_port: bool,
    has_binding: bool,
    invalid_snapshot: bool,
    argument: Node,
    record: bool,
) -> Result<String, String> {
    let origin = || Origin {
        path: "src/Probe.java".into(),
        excerpt: String::new(),
    };
    let parameter = Parameter {
        name: "count".into(),
        typ: if record {
            Ty::Record(BTreeMap::from([("count".into(), Ty::Integer)]).into())
        } else {
            Ty::Integer
        },
    };
    let port = Port::from_source(
        origin(),
        "Remote.read".into(),
        vec![parameter],
        Ty::Integer,
        vec![],
    );
    let body = Node::ExternalCall {
        contract: "remote".into(),
        endpoint: "Remote.read".into(),
        args: vec![argument],
        record_arguments: if record || invalid_snapshot {
            BTreeMap::from([(0, "Record".to_owned().into())])
        } else {
            BTreeMap::new()
        },
    };
    let entry = "Probe.run".to_owned();
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::new(),
        types: BTreeMap::new(),
        external_results: BTreeMap::from([("remote".into(), "number".into())]),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        integral_array_components: Default::default(),
        open_references: BTreeSet::new(),
        bound_port_locations: if has_binding {
            BTreeMap::from([("remote".into(), "Remote.read".into())])
        } else {
            BTreeMap::new()
        },
        startup_checks: Vec::new(),
    };
    let project = Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec![entry.clone()],
        functions: BTreeMap::from([(
            entry.clone(),
            Function {
                params: vec![],
                returns: "number".into(),
                origin: origin(),
                body,
            },
        )]),
        entry_contexts: BTreeMap::from([(entry.clone(), EngineContext(context))]),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: if has_port {
            BTreeMap::from([("remote".into(), port)])
        } else {
            BTreeMap::new()
        },
    };
    Loaded::from_carrier(project)?.render_entry(&entry)
}

#[test]
fn external_argument_must_match_the_bound_parameter_domain() {
    let wrong = Node::Const(AdmittedConstant {
        ty: Ty::Bool,
        value: math::builder::lit_bool(true),
    });
    let error = invoke_with_argument(true, true, false, wrong).unwrap_err();
    assert!(
        error.contains("external argument disagrees with its bound domain"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let expected = "P:\n  parameters: {}\nR: $e_0\nS:\n- call:\n    args:\n    - '3'\n    external: Remote.read\n    result: $e_0\n    returns: number\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    assert_eq!(invoke(true, true, false).unwrap(), expected);
}

#[test]
fn external_record_snapshot_checks_each_field_against_the_contract() {
    let object = |ty, value| Node::NewObject {
        nominal: "Record".into(),
        fields: BTreeMap::from([("count".into(), AdmittedConstant { ty, value })]),
        initializers: vec![],
    };
    let error = invoke_config(
        true,
        true,
        false,
        object(Ty::Bool, math::builder::lit_bool(true)),
        true,
    )
    .unwrap_err();
    assert!(
        error.contains("record snapshot field type disagrees with port contract"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let output = invoke_config(
        true,
        true,
        false,
        object(Ty::Integer, math::builder::lit_int(3)),
        true,
    )
    .unwrap();
    let expected = "P:\n  parameters: {}\nR: $e_0\nS:\n- call:\n    args:\n    - |-\n      {\n        count: 3\n      }\n    external: Remote.read\n    result: $e_0\n    returns: number\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number\nschema: normalizer.pers/1\n";
    assert_eq!(output, expected);
}

#[test]
fn wire_call_keeps_the_nominal_record_argument() {
    let call: Node = serde_yaml::from_str(
        "op: external_call\ncontract: remote\nendpoint: Remote.read\nargs: []\nrecord_arguments: {0: Record}\n",
    ).unwrap();
    assert!(matches!(
        call, Node::ExternalCall { record_arguments, .. }
        if matches!(record_arguments.get(&0), Some(normalizer_ir::carrier::RecordSnapshot::Nominal(owner)) if owner == "Record")
    ));
}

#[test]
fn external_snapshot_rejects_an_unrelated_object_with_the_same_field() {
    let object = Node::NewObject {
        nominal: "Other".into(),
        fields: BTreeMap::from([(
            "count".into(),
            AdmittedConstant { ty: Ty::Integer, value: math::builder::lit_int(3) },
        )]),
        initializers: vec![],
    };
    let error = invoke_config(true, true, false, object, true).unwrap_err();
    assert!(error.contains("record snapshot requires its acquired nominal object"), "{error}");
}

fn vector_with_receipt(record: bool) -> String {
    let origin = || Origin {
        path: "src/Probe.java".into(),
        excerpt: String::new(),
    };
    let port = Port::from_source(
        origin(),
        "Remote.read".into(),
        vec![],
        if record {
            Ty::Record(BTreeMap::from([("count".into(), Ty::Integer)]).into())
        } else {
            Ty::Decimal
        },
        vec![],
    );
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let number = |n| Node::WidenInteger {
        value: Box::new(integer(n)),
    };
    let vector = |n| Node::NumberVector {
        items: vec![
            if record {
                Node::WidenInteger {
                    value: Box::new(Node::Var {
                        name: "count".into(),
                    }),
                }
            } else {
                Node::Var {
                    name: "count".into(),
                }
            },
            number(n),
        ],
    };
    let body = Node::Action {
        returns: Ty::Vector(Box::new(Ty::Decimal)),
        steps: vec![
            Action::Let {
                name: "reply".into(),
                value: Node::ExternalCall {
                    contract: "remote".into(),
                    endpoint: "Remote.read".into(),
                    args: vec![],
                    record_arguments: BTreeMap::new(),
                },
            },
            Action::Let {
                name: "count".into(),
                value: if record {
                    Node::Field {
                        value: Box::new(Node::Var {
                            name: "reply".into(),
                        }),
                        name: "count".into(),
                    }
                } else {
                    Node::Var {
                        name: "reply".into(),
                    }
                },
            },
            Action::Return {
                value: Node::If {
                    cond: Box::new(Node::Var {
                        name: "flag".into(),
                    }),
                    then: Box::new(vector(1)),
                    otherwise: Box::new(vector(2)),
                },
            },
        ],
    };
    let entry = "Probe.run".to_string();
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number[]".into(),
        parameters: BTreeMap::from([(
            "flag".into(),
            PublicParameter {
                position: 0,
                ty: "bool".into(),
            },
        )]),
        types: if record {
            BTreeMap::from([(
                "Reply".into(),
                Record {
                    fields: BTreeMap::from([("count".into(), "number".into())]),
                },
            )])
        } else {
            BTreeMap::new()
        },
        external_results: BTreeMap::from([(
            "remote".into(),
            if record { "Reply" } else { "number" }.into(),
        )]),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        integral_array_components: Default::default(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::from([("remote".into(), "Remote.read".into())]),
        startup_checks: Vec::new(),
    };
    let project = Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec![entry.clone()],
        functions: BTreeMap::from([(
            entry.clone(),
            Function {
                params: vec![normalizer_engine::kernel_input::Parameter {
                    name: "flag".into(),
                    typ: "bool".into(),
                }],
                returns: "vector<decimal>".into(),
                origin: origin(),
                body,
            },
        )]),
        entry_contexts: BTreeMap::from([(entry.clone(), EngineContext(context))]),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: BTreeMap::from([("remote".into(), port)]),
    };
    Loaded::from_carrier(project)
        .unwrap()
        .render_entry(&entry)
        .unwrap()
}

#[test]
fn vector_branches_reuse_an_acquired_record_field() {
    // The acquired count is shared by both vectors; only the second slot varies.
    let expected = "P:\n  parameters:\n    flag:\n      position: 0\n      type: bool\nR: '[$e_0.count, (CASE WHEN flag THEN 1 ELSE 2 END)]'\nS:\n- call:\n    args: []\n    external: Remote.read\n    result: $e_0\n    returns: Reply\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number[]\nschema: normalizer.pers/1\ntypes:\n  Reply:\n    fields:\n      count: number\n";
    assert_eq!(vector_with_receipt(true), expected);
}

#[test]
fn vector_branches_reuse_an_acquired_decimal_receipt() {
    let expected = "P:\n  parameters:\n    flag:\n      position: 0\n      type: bool\nR: '[$e_0, (CASE WHEN flag THEN 1 ELSE 2 END)]'\nS:\n- call:\n    args: []\n    external: Remote.read\n    result: $e_0\n    returns: number\nentry:\n  function: src/Probe.java#Probe.run\n  returns: number[]\nschema: normalizer.pers/1\n";
    assert_eq!(vector_with_receipt(false), expected);
}
