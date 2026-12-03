use math::builder;
use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Parameter, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, PublicParameter, Record};
use std::collections::{BTreeMap, BTreeSet};

// `AdmittedConstant` is part of the public carrier API.  A carrier can retain
// a temporal term that was not produced by this entry's choice action; when
// the entry also has a real choice, publication must reject that missing
// definition instead of silently rendering an unbound selected member.
#[test]
fn carrier_rejects_returned_temporal_without_a_definition() {
    let v = |name: &str| Node::Var { name: name.into() };
    let params = vec![
        Parameter { name: "root".into(), typ: "ref?".into() },
        Parameter { name: "offers".into(), typ: "seq<ref?>".into() },
    ];
    let layout = BTreeMap::from([("price".into(), Ty::Integer)]);
    let body = Node::Action {
        returns: Ty::Integer,
        steps: vec![
            Action::Let {
                name: "fallback".into(),
                value: Node::ObjectField {
                    object: Box::new(v("root")),
                    field: "field".into(),
                    returns: Ty::Ref,
                },
            },
            Action::ChooseRecordMember {
                binding: "choice".into(),
                members: "offers".into(),
                empty: "fallback".into(),
                nominal: "Offer".into(),
                layout,
            },
            Action::Return {
                value: Node::Const(AdmittedConstant {
                    ty: Ty::Integer,
                    value: builder::integer_temporal_result(7),
                }),
            },
        ],
    };
    let entry = "Probe.run".to_string();
    let function = Function {
        params,
        returns: "number".into(),
        origin: Origin { path: "src/Probe.java".into(), excerpt: String::new() },
        body,
    };
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::from([
            ("root".into(), PublicParameter { position: 0, ty: "Root".into() }),
            ("offers".into(), PublicParameter { position: 1, ty: "Offer[]".into() }),
            ("root.field".into(), PublicParameter { position: 2, ty: "Offer".into() }),
        ]),
        types: BTreeMap::from([
            ("Root".into(), Record { fields: BTreeMap::from([("field".into(), "Offer".into())]) }),
            ("Offer".into(), Record { fields: BTreeMap::from([("price".into(), "number".into())]) }),
        ]),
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
    let error = result.expect_err("an undefined returned temporal must be rejected");
    assert!(error.contains("[NORM-PROJECT]"), "{error}");
    assert!(error.contains("undefined temporal definition"), "{error}");
}
