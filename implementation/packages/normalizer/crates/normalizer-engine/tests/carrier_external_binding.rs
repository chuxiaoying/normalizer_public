use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{EntryContext, Parameter, Port};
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
            Ty::Record(BTreeMap::from([("count".into(), Ty::Integer)]))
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
            BTreeMap::from([(0, "Record".into())])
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
        open_references: BTreeSet::new(),
        bound_port_locations: if has_binding {
            BTreeMap::from([("remote".into(), "Remote.read".into())])
        } else {
            BTreeMap::new()
        },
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
fn external_call_requires_contract_binding_and_matching_record_snapshot() {
    for (port, binding, snapshot, expected) in [
        (false, true, false, "external call contract is absent"),
        (
            true,
            false,
            false,
            "external endpoint requires its lowered source binding",
        ),
        (
            true,
            true,
            true,
            "bound record snapshot must match a record argument",
        ),
    ] {
        let error = invoke(port, binding, snapshot).unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("result=not-produced"), "{error}");
    }
    let result = invoke(true, true, false).unwrap();
    assert!(result.contains("Remote.read"), "{result}");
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
