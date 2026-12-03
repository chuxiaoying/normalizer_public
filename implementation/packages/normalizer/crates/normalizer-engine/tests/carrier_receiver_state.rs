use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, State, StateKind};
use std::collections::{BTreeMap, BTreeSet};

fn write_entry_field() -> Result<String, String> {
    let integer = |n| {
        Node::Const(AdmittedConstant {
            ty: Ty::Integer,
            value: math::builder::lit_int(n),
        })
    };
    let body = Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::StoreObjectField {
                object: Node::EntryReceiverReference {
                    nominal: "Counter".into(),
                    fields: BTreeMap::new(),
                },
                field: "count".into(),
                value: integer(2),
            },
            Action::Return { value: integer(1) },
        ],
    };
    let entry = "Counter.run".to_owned();
    let context = EntryContext {
        function: "src/Counter.java#Counter.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::new(),
        types: BTreeMap::new(),
        external_results: BTreeMap::new(),
        environment: BTreeMap::from([(
            "count".into(),
            State {
                exact_decimal: false,
                kind: StateKind::State,
                source: "Counter.count".into(),
                ty: Some("number".into()),
                fields: BTreeMap::new(),
            },
        )]),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        integral_array_components: Default::default(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::new(),
        startup_checks: Vec::new(),
    };
    let function = Function {
        params: vec![],
        returns: "number".into(),
        origin: Origin {
            path: "src/Counter.java".into(),
            excerpt: String::new(),
        },
        body,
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
fn entry_receiver_write_records_the_bound_scalar_state() {
    let result = write_entry_field().unwrap();
    assert!(result.contains("count") && result.contains("2"), "{result}");
}
