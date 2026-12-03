use math::builder::{eq, lit_integer, sql_column};
use math::domains::relation::{
    rebind_join_predicate, relation_sum, BaseOrigin, RelationExpr, TableSource,
};

#[test]
fn join_rebinding_preserves_snapshot_and_rejects_foreign_rows() {
    let table = TableSource {
        name: "invoice".into(),
        snapshot: Some(4),
    };
    let other_snapshot = TableSource {
        name: "invoice".into(),
        snapshot: Some(5),
    };
    let source = |table, slot| sql_column("source", table, slot, "amount", "number");

    let predicate = eq(source(table.clone(), 0), lit_integer(7));
    let expected = eq(
        sql_column("joined", table.clone(), 2, "amount", "number"),
        lit_integer(7),
    );
    assert_eq!(
        rebind_join_predicate(&predicate, &table, 2, "joined"),
        Some(expected)
    );

    for foreign in [source(other_snapshot, 0), source(table.clone(), 1)] {
        let predicate = eq(foreign, lit_integer(7));
        assert_eq!(rebind_join_predicate(&predicate, &table, 2, "joined"), None);
    }
}

#[test]
fn join_rebinding_keeps_closed_aggregate_rows_in_their_scope() {
    let table = TableSource {
        name: "invoice".into(),
        snapshot: Some(4),
    };
    let column = |alias, table, slot| sql_column(alias, table, slot, "amount", "number");
    let source = RelationExpr::distinct(RelationExpr::select(
        eq(column("inner", table.clone(), 0), lit_integer(7)),
        RelationExpr::Base {
            name: table.name.clone(),
            alias: "inner".into(),
            origin: BaseOrigin::Table(table.snapshot),
        },
    ));
    let row = column("outer", table.clone(), 0);
    let joined = column("joined", table.clone(), 1);
    let aggregate = relation_sum(
        source.clone(),
        relation_sum(source.clone(), column("inner", table.clone(), 0)),
    );
    assert_eq!(
        rebind_join_predicate(&eq(row.clone(), aggregate.clone()), &table, 1, "joined"),
        Some(eq(joined, aggregate))
    );

    let later = TableSource {
        snapshot: Some(5),
        ..table.clone()
    };
    for foreign in [
        column("outer", table.clone(), 0),
        column("inner", later, 0),
        column("inner", table.clone(), 1),
    ] {
        let aggregate = relation_sum(source.clone(), foreign);
        assert_eq!(
            rebind_join_predicate(&eq(row.clone(), aggregate), &table, 1, "joined"),
            None
        );
    }
}
