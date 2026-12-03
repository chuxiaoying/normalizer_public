use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    Function, Loaded, Node, Origin, Parameter, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, PublicParameter, Record};
use normalizer_ir::local::MemberChoiceFallback;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn dotted_fallback_must_have_a_published_parameter_name() {
    // A carrier can declare a dotted name absent from the executable
    // signature. The matching borrowed field is not a published parameter.
    let v = |name: &str| Node::Var { name: name.into() };
    let body = Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::Let {
                name: "fallback".into(),
                value: Node::ObjectField {
                    object: Box::new(v("root")),
                    field: "price".into(),
                    returns: Ty::Integer,
                },
            },
            Action::ChooseIntegerMember {
                binding: "choice".into(),
                members: "offers".into(),
                empty: MemberChoiceFallback::Local("fallback".into()),
            },
            Action::Return { value: v("choice") },
        ],
    };
    let function = Function {
        params: vec![
            Parameter {
                name: "root".into(),
                typ: "ref?".into(),
            },
            Parameter {
                name: "offers".into(),
                typ: "seq<number>".into(),
            },
        ],
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body,
    };
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::from([
            (
                "root".into(),
                PublicParameter {
                    position: 0,
                    ty: "Root".into(),
                },
            ),
            (
                "offers".into(),
                PublicParameter {
                    position: 1,
                    ty: "number[]".into(),
                },
            ),
            (
                "root.price".into(),
                PublicParameter {
                    position: 2,
                    ty: "number".into(),
                },
            ),
        ]),
        types: BTreeMap::from([(
            "Root".into(),
            Record {
                fields: BTreeMap::from([("price".into(), "number".into())]),
            },
        )]),
        external_results: BTreeMap::new(),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        integral_array_components: Default::default(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::new(),
        startup_checks: Vec::new(),
    };
    let entry = "Probe.run".to_string();
    let project = Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec![entry.clone()],
        functions: BTreeMap::from([(entry.clone(), function)]),
        entry_contexts: BTreeMap::from([(entry.clone(), EngineContext(context))]),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: BTreeMap::new(),
    };
    let result = Loaded::from_carrier(project).unwrap().render_entry(&entry);
    let error = result.expect_err("missing published name must be rejected");
    assert!(error.contains("[NORM-PROJECT]"), "{error}");
    assert!(error.contains("invalid temporal input name"), "{error}");
}
