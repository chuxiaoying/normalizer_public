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

#[test]
fn conditional_text_requires_nonnull_evidence_on_each_returning_arm() {
    use math::builder::{case_when, ne};

    let labels = TableSource {
        name: "label".into(),
        snapshot: None,
    };
    let status = sql_column("l", labels, 0, "status", "text");
    let memo = param("memo", ScalarSymbolType::NullableText);
    let approved = param("approved", ScalarSymbolType::Boolean);
    let present = ne(memo.clone(), lit_null());
    let implies_approval = |guard| {
        let selected = case_when(vec![(guard, memo.clone())], lit_str("ready"));
        let comparison = eq(status.clone(), selected);
        path_implies(&and(comparison, approved.clone()), &approved)
    };

    assert!(!implies_approval(or(approved.clone(), present.clone())));
    assert!(implies_approval(and(approved.clone(), present)));
}

#[test]
fn acquired_text_field_comparisons_respect_the_declared_row_domain() {
    use math::builder::acquired_text_row;

    let flag = param("approved", ScalarSymbolType::Boolean);
    for nullable in [true, false] {
        let field = acquired_text_row("row.memo", nullable);
        let compare = eq(field.clone(), lit_str("ready"));
        assert_eq!(compare.may_observe_sql_unknown(), nullable);
        assert_eq!(path_implies(&and(compare, flag.clone()), &flag), !nullable);
        assert!(!eq(field, lit_null()).may_observe_sql_unknown());
    }
    let field = acquired_text_row("row.status", false);
    let nullable_param = param("memo", ScalarSymbolType::NullableText);
    assert!(eq(field.clone(), nullable_param.clone()).may_observe_sql_unknown());
    assert!(eq(nullable_param, field).may_observe_sql_unknown());
}

#[test]
fn indexing_a_present_row_preserves_its_nullable_text_projection() {
    use math::builder::{case_when, lit_int, ne};
    use math::domains::relation::{order_by, relation_nth_value, RelationExpr};

    let table = TableSource {
        name: "message".into(),
        snapshot: None,
    };
    let field = |name: &str, ty: &'static str| sql_column("m", table.clone(), 0, name, ty);
    let ordered = order_by(
        RelationExpr::base("message", "m"),
        field("id", "number"),
        std::iter::empty(),
    );
    let projected = RelationExpr::project(field("memo", "text?"), "value", ordered);
    let nth = relation_nth_value(projected, lit_int(1));
    let flag = param("flag", ScalarSymbolType::Boolean);
    let implies_flag = |value| {
        let compare = eq(field("status", "text"), value);
        path_implies(&and(compare, flag.clone()), &flag)
    };
    assert!(!implies_flag(nth.clone()));
    let guarded = case_when(vec![(ne(nth.clone(), lit_null()), nth)], lit_str("missing"));
    assert!(implies_flag(guarded));
}
