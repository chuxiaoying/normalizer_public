use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Parameter, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, PublicParameter, Record};
use normalizer_ir::local::relation::{Operation, Query, RowLayout, RowOperation};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn record_array_rejects_reference_fields_in_a_scalar_relation() {
    let query = Query {
        binding: "count".into(),
        accumulate: false,
        source: "rows".into(),
        alias: "r".into(),
        clauses: vec![],
        operation: Operation::OnRows(RowOperation::Count { distinct: false }),
    };
    let function = Function {
        params: vec![Parameter {
            name: "rows".into(),
            typ: "seq<ref?>".into(),
        }],
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::Action {
            returns: Ty::Integer,
            steps: vec![
                Action::CheckedRelation {
                    query: Box::new(query),
                    layout: None,
                    source_layout: Some(Box::new(RowLayout {
                        fields: BTreeMap::from([("child".into(), Ty::Ref)]),
                        nullable_text: BTreeSet::new(),
                    })),
                    first_destination: None,
                },
                Action::Return {
                    value: Node::Const(AdmittedConstant {
                        ty: Ty::Integer,
                        value: math::builder::lit_integer(0),
                    }),
                },
            ],
        },
    };
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::from([(
            "rows".into(),
            PublicParameter {
                position: 0,
                ty: "Parcel[]".into(),
            },
        )]),
        types: BTreeMap::from([
            (
                "Parcel".into(),
                Record {
                    fields: BTreeMap::from([("child".into(), "Child".into())]),
                },
            ),
            (
                "Child".into(),
                Record {
                    fields: BTreeMap::from([("id".into(), "number".into())]),
                },
            ),
        ]),
        external_results: BTreeMap::new(),
        environment: BTreeMap::new(),
        filter_state_to_observed: false,
        dense_state_numbers: false,
        executable_layouts: BTreeMap::new(),
        open_references: BTreeSet::new(),
        bound_port_locations: BTreeMap::new(),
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
        .unwrap_err();
    assert!(
        error.contains("unsupported collection row field type"),
        "{error}"
    );
}
