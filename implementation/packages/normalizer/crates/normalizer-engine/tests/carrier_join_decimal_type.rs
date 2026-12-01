use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Parameter, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext, PublicParameter};
use normalizer_ir::local::relation::{Op, Operation, Query, RowLayout, RowOperation, Scalar};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn join_rejects_decimal_projection_simplified_to_a_physical_integer_column() {
    let path = |root: &str, field: &str| Scalar::Path(vec![root.into(), field.into()]);
    let layout = || {
        Some(Box::new(RowLayout {
            fields: BTreeMap::from([("id".into(), Ty::Integer)]),
            nullable_text: BTreeSet::new(),
        }))
    };
    let table = |binding: &str, source: &str| Action::CheckedRelation {
        query: Box::new(Query {
            binding: binding.into(),
            accumulate: false,
            source: source.into(),
            alias: "r".into(),
            clauses: vec![],
            operation: Operation::OnRows(RowOperation::Project(vec![(
                "id".into(),
                path("r", "id"),
            )])),
        }),
        layout: layout(),
        source_layout: None,
        first_destination: None,
    };
    let price = Scalar::Path(vec!["price".into()]);
    let zero = Scalar::Binary(Op::Sub, Box::new(price.clone()), Box::new(price));
    let projected = Action::LocalIr {
        query: Box::new(Query {
            binding: "derived".into(),
            accumulate: false,
            source: "first".into(),
            alias: "r".into(),
            clauses: vec![],
            operation: Operation::OnRows(RowOperation::Project(vec![(
                "id".into(),
                Scalar::Binary(Op::Add, Box::new(path("r", "id")), Box::new(zero)),
            )])),
        }),
    };
    let joined = Action::LocalIr {
        query: Box::new(Query {
            binding: "count".into(),
            accumulate: false,
            source: "derived".into(),
            alias: "a".into(),
            clauses: vec![],
            operation: Operation::JoinCount {
                source: "second".into(),
                alias: "b".into(),
                on: Scalar::Binary(Op::Eq, Box::new(path("a", "id")), Box::new(path("b", "id"))),
                filters: vec![],
            },
        }),
    };
    let function = Function {
        params: vec![Parameter {
            name: "price".into(),
            typ: "decimal".into(),
        }],
        returns: "number".into(),
        origin: Origin {
            path: "src/Probe.java".into(),
            excerpt: String::new(),
        },
        body: Node::Action {
            returns: Ty::Integer,
            steps: vec![
                table("first", "invoices"),
                projected,
                table("second", "payments"),
                joined,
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
            "price".into(),
            PublicParameter {
                position: 0,
                ty: "number".into(),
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
    let error = result.expect_err("a decimal projection is not a declared integer table column");
    assert!(
        error.contains("join column type differs from its physical declaration"),
        "{error}"
    );
}
