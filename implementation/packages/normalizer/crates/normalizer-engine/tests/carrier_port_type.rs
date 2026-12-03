use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{EntryContext, Port};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn port_output_domain_mismatch() {
    let function = Function {
        params: vec![],
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::ExternalCall {
            contract: "remote".into(),
            endpoint: "Remote.read".into(),
            args: vec![],
            record_arguments: BTreeMap::new(),
        },
    };
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::new(),
        types: BTreeMap::new(),
        external_results: BTreeMap::from([("remote".into(), "bool".into())]),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        integral_array_components: Default::default(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::from([("remote".into(), "Remote.read".into())]),
        startup_checks: Vec::new(),
    };
    let port = Port::from_source(
        Origin {
            path: "src/Remote.java".into(),
            excerpt: String::new(),
        },
        "Remote.read".into(),
        vec![],
        Ty::Integer,
        vec![],
    );
    let entry = "Probe.run".to_string();
    let project = Project {
        schema: KERNEL_INPUT_SCHEMA.into(),
        entries: vec![entry.clone()],
        functions: BTreeMap::from([(entry.clone(), function)]),
        entry_contexts: BTreeMap::from([(entry.clone(), EngineContext(context))]),
        heap_fields: BTreeMap::new(),
        exceptions: BTreeMap::new(),
        ports: BTreeMap::from([("remote".into(), port)]),
    };
    let loaded = Loaded::from_carrier(project).unwrap();
    let error = loaded
        .render_entry(&entry)
        .expect_err("mismatched external return must be rejected");
    assert!(
        error.contains("external business result disagrees with port type"),
        "{error}"
    );
}
