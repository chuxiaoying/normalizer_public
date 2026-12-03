use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::EntryContext;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn void_entry_with_non_null_carrier_value() {
    let function = Function {
        params: vec![],
        returns: "unit".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::Const(AdmittedConstant {
            ty: Ty::Unit,
            value: math::builder::lit_integer(1),
        }),
    };
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "void".into(),
        parameters: BTreeMap::new(),
        types: BTreeMap::new(),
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
    let loaded = Loaded::from_carrier(project).unwrap();
    let error = loaded
        .render_entry(&entry)
        .expect_err("void result must be null");
    assert!(error.contains("non-void return for void entry"), "{error}");
}
