use math::builder::{eq, lit_integer, sql_column};
use math::domains::relation::{rebind_join_predicate, TableSource};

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
