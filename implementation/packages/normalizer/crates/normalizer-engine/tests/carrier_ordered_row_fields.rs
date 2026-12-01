use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext};
use normalizer_ir::local::relation::{Clause, Operation, Query, RowLayout, RowOperation, Scalar};
use std::collections::{BTreeMap, BTreeSet};

fn select_row(rows: Node, field_name: &str) -> Result<String, String> {
    let field = |name: &str| Scalar::Path(vec!["r".into(), name.into()]);
    let query = Query {
        binding: "rows".into(),
        accumulate: false,
        source: "items".into(),
        alias: "r".into(),
        clauses: vec![Clause::Order(vec![field("id")])],
        operation: Operation::OnRows(RowOperation::Project(vec![("id".into(), field("id"))])),
    };
    let var = |name: &str| Node::Var { name: name.into() };
    let function = Function {
        params: vec![],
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
                    layout: Some(Box::new(RowLayout {
                        fields: BTreeMap::from([("id".into(), Ty::Integer)]),
                        nullable_text: BTreeSet::new(),
                    })),
                    source_layout: None,
                    first_destination: None,
                },
                Action::Let {
                    name: "selected".into(),
                    value: Node::OrderedRowIndex {
                        rows: Box::new(rows),
                        index: Box::new(Node::Const(AdmittedConstant {
                            ty: Ty::Integer,
                            value: math::builder::lit_integer(0),
                        })),
                    },
                },
                Action::Return {
                    value: Node::OrderedRowField {
                        row: Box::new(var("selected")),
                        field: field_name.into(),
                        returns: Ty::Integer,
                    },
                },
            ],
        },
    };
    let context = EntryContext {
        function: "src/Probe.java#Probe.run".into(),
        returns: "number".into(),
        parameters: BTreeMap::new(),
        types: BTreeMap::new(),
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
    Loaded::from_carrier(project)?.render_entry(&entry)
}

#[test]
fn selected_row_rejects_a_field_not_in_its_acquired_layout() {
    let error = select_row(
        Node::Var {
            name: "rows".into(),
        },
        "missing",
    )
    .unwrap_err();
    assert!(error.contains("unknown selected field"), "{error}");
}

#[test]
fn row_index_requires_a_bound_relation() {
    let scalar = Node::Const(AdmittedConstant {
        ty: Ty::Integer,
        value: math::builder::lit_int(3),
    });
    let error = select_row(scalar, "id").unwrap_err();
    assert!(
        error.contains("row indexing requires a bound relation"),
        "{error}"
    );
    assert!(error.contains("result=not-produced"), "{error}");
    let output = select_row(
        Node::Var {
            name: "rows".into(),
        },
        "id",
    )
    .unwrap();
    assert!(
        output.contains("items") && output.contains("id"),
        "{output}"
    );
}
