use normalizer_engine::kernel_input::business_entry::EntryContext as EngineContext;
use normalizer_engine::kernel_input::{
    AdmittedConstant, Function, Loaded, Node, Origin, Project, Ty, KERNEL_INPUT_SCHEMA,
};
use normalizer_ir::carrier::{Action, EntryContext};
use normalizer_ir::local::{ScalarOperand, SqlOperation, SqlWrite};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn sql_failure_declared_as_text_error() {
    // The public carrier can declare native Error as text while a SQL
    // write uses the same class as a type-only failure.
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
                Action::WriteSql {
                    statement: Box::new(SqlWrite {
                        binding: "r".into(),
                        table: "items".into(),
                        operation: SqlOperation::Insert,
                        assignments: vec![("amount".into(), ScalarOperand::Integer(1.into()))],
                        exception: "Error".into(),
                    }),
                },
                Action::Return {
                    value: Node::Const(AdmittedConstant {
                        ty: Ty::Integer,
                        value: math::builder::lit_integer(1),
                    }),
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
        exceptions: BTreeMap::from([("Error".into(), "text".into())]),
        ports: BTreeMap::new(),
    };
    let result = Loaded::from_carrier(project).unwrap().render_entry(&entry);
    let error = result.expect_err("SQL type-only throw must be rejected");
    assert!(error.contains("[NORM-PROJECT]"), "{error}");
    assert!(error.contains("undeclared type-only exception"), "{error}");
}
