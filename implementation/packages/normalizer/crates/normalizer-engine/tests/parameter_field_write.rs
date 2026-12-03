use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Parameter, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, PublicParameter, Record};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn dotted_field_key_requires_a_declared_parameter_path() {
    // The public carrier can name a layout field with a dot. Such a field
    // is not the same as a declared nested parameter path.
    let v = |name: &str| Node::Var { name: name.into() };
    let body = Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::StoreObjectField {
                object: v("root"),
                field: "a.b".into(),
                value: Node::Const(AdmittedConstant {
                    ty: Ty::Integer,
                    value: math::builder::lit_integer(1),
                }),
            },
            Action::Return {
                value: Node::Const(AdmittedConstant {
                    ty: Ty::Integer,
                    value: math::builder::lit_integer(2),
                }),
            },
        ],
    };
    let function = Function {
        params: vec![Parameter {
            name: "root".into(),
            typ: "ref?".into(),
        }],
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
        parameters: BTreeMap::from([(
            "root".into(),
            PublicParameter {
                position: 0,
                ty: "Root".into(),
            },
        )]),
        types: BTreeMap::from([(
            "Root".into(),
            Record {
                fields: BTreeMap::from([("a.b".into(), "number".into())]),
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
    let error = Loaded::from_carrier(project)
        .unwrap()
        .render_entry(&entry)
        .expect_err("missing declared path must be rejected");
    assert!(error.contains("[NORM-PROJECT]"), "{error}");
    assert!(
        error.contains("field write needs a declared parameter path"),
        "{error}"
    );
}
