use math::builder::{and, eq, lit_bool, lit_null, lit_str, not, or, param, path_implies, sql_column};
use math::domains::relation::TableSource;
use math::ScalarSymbolType;

#[test]
fn nullable_sql_comparison_cannot_supply_a_two_valued_proof() {
    let table = TableSource {
        name: "invoice".into(),
        snapshot: Some(3),
    };
    let column = sql_column("row", table, 0, "memo", "text?");
    let unknown = eq(column.clone(), lit_str("ready"));
    let flag = param("flag", ScalarSymbolType::Boolean);

    assert!(unknown.may_observe_sql_unknown());
    assert!(!path_implies(&unknown, &flag));
    assert!(!path_implies(&flag, &unknown));
    // Negating an unknown SQL comparison does not make it a total Boolean.
    let opposite = not(unknown.clone());
    assert!(opposite.may_observe_sql_unknown());
    assert!(!path_implies(&unknown, &opposite));
    assert!(!path_implies(&opposite, &unknown));

    // Both implications would succeed from the Boolean flag alone. The SQL
    // comparison in either operand still requires the proof to decline.
    assert!(!path_implies(&and(unknown.clone(), flag.clone()), &flag));
    assert!(!path_implies(&flag, &or(flag.clone(), unknown.clone())));

    let is_null = eq(column, lit_null());
    assert!(!is_null.may_observe_sql_unknown());
    assert!(path_implies(&is_null, &is_null));
    assert!(path_implies(&flag, &lit_bool(true)));
    assert!(!path_implies(&flag, &not(flag.clone())));
}

#[test]
fn first_text_nullability_depends_on_the_projection_and_empty_default() {
    use math::domains::relation::{order_by, relation_first_value, RelationExpr};

    let table = TableSource {
        name: "message".into(),
        snapshot: None,
    };
    let field = |name: &str, ty: &'static str| sql_column("m", table.clone(), 0, name, ty);
    let memo = field("memo", "text?");
    let rows = RelationExpr::select(
        eq(field("tag", "text?"), lit_str("published")),
        RelationExpr::base("message", "m"),
    );
    let ordered = order_by(rows, field("id", "number"), std::iter::empty());
    let flag = param("approved", ScalarSymbolType::Boolean);
    let implies_flag = |selected, fallback| {
        let first = relation_first_value(ordered.clone(), selected, fallback);
        let predicate = eq(field("status", "text"), first);
        path_implies(&and(predicate, flag.clone()), &flag)
    };
    assert!(!implies_flag(memo, lit_str("missing")));
    assert!(!implies_flag(field("status", "text"), lit_null()));
    assert!(implies_flag(field("status", "text"), lit_str("missing")));
}
