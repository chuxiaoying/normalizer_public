use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Parameter, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{EntryContext, PublicParameter};
use std::collections::{BTreeMap, BTreeSet};

fn run(body: Node, wire_return: &str, source_return: &str) -> Result<String, String> {
    let entry = "Probe.run".to_owned();
    let function = Function {
        params: vec![Parameter {
            name: "value".into(),
            typ: "unknown".into(),
        }],
        returns: wire_return.into(),
        origin: Origin {
            path: "src/Probe.ts".into(),
            excerpt: String::new(),
        },
        body,
    };
    let context = EntryContext {
        function: "src/Probe.ts#Probe.run".into(),
        returns: source_return.into(),
        parameters: BTreeMap::from([(
            "value".into(),
            PublicParameter {
                position: 0,
                ty: "unknown".into(),
            },
        )]),
        types: BTreeMap::new(),
        external_results: BTreeMap::new(),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::new(),
    };
    let project = Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec![entry.clone()],
        functions: BTreeMap::from([(entry.clone(), function)]),
        entry_contexts: BTreeMap::from([(entry.clone(), EngineContext(context))]),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: BTreeMap::new(),
    };
    Loaded::from_carrier(project)?.render_entry(&entry)
}

#[test]
fn unknown_input_rejects_unadmitted_body_and_accepts_original_value() {
    let invalid = Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(1),
    });
    let error = run(invalid, "number", "number").unwrap_err();
    assert!(
        error.contains(
            "unknown slot requires a checked native type guard or the original thrown input"
        ),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");

    let identity = Node::Var {
        name: "value".into(),
    };
    let result = run(identity, "unknown", "unknown").unwrap();
    assert!(result.contains("value"), "{result}");
}
