use super::observation_arm_domains;
use math::builder::{and, eq, lit_null, lit_str, not, param, path_implies, sql_column};
use math::domains::relation::TableSource;
use math::ScalarSymbolType;

#[test]
fn unknown_sql_guard_does_not_exclude_null_from_the_later_arm() {
    let column = sql_column(
        "row",
        TableSource {
            name: "invoice".into(),
            snapshot: Some(3),
        },
        0,
        "memo",
        "text?",
    );
    let remaining = param("eligible", ScalarSymbolType::Boolean);
    let equal_ready = eq(column.clone(), lit_str("ready"));
    let is_null = eq(column, lit_null());

    let (selected, later) = observation_arm_domains(&remaining, &equal_ready);
    assert_eq!(
        selected,
        math::normalize(and(remaining.clone(), equal_ready.clone()))
    );
    assert_eq!(later, remaining);
    assert!(!path_implies(&later, &not(equal_ready)));

    let (_, later_after_null_test) = observation_arm_domains(&remaining, &is_null);
    assert!(path_implies(&later_after_null_test, &not(is_null)));
}

#[test]
fn value_sharing_requires_the_parameter_to_be_registered() {
    use super::{business_value::closed_candidate, FormatCtx};
    use std::collections::BTreeMap;

    let input = param("amount", ScalarSymbolType::Integer);
    let empty = FormatCtx::for_business(BTreeMap::new(), BTreeMap::new(), &BTreeMap::new());
    let registered = FormatCtx::for_business(
        BTreeMap::from([("amount".into(), "amount".into())]),
        BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert!(!closed_candidate(&input, &empty));
    assert!(closed_candidate(&input, &registered));
}

#[test]
fn case_rendering_restores_distinct_outer_and_evaluation_guards() {
    use super::{format_case_when, FormatCtx};
    use math::builder::{lit_bool, lit_int};
    use std::collections::BTreeMap;

    let outer = param("outer", ScalarSymbolType::Boolean);
    let evaluation = param("issued", ScalarSymbolType::Boolean);
    let choose = param("choose", ScalarSymbolType::Boolean);
    let mut ctx = FormatCtx::for_business(
        BTreeMap::from([("choose".into(), "choose".into())]),
        BTreeMap::new(),
        &BTreeMap::new(),
    );
    ctx.relation_scope.active = Some(outer.clone());
    ctx.business_evaluation_guard = Some(evaluation.clone());
    let rendered = format_case_when(
        &[(choose, lit_int(1)), (lit_bool(true), lit_int(2))],
        &mut ctx,
    );

    assert_eq!(rendered, "CASE WHEN choose THEN 1 ELSE 2 END");
    assert_eq!(ctx.relation_scope.active, Some(outer));
    assert_eq!(ctx.business_evaluation_guard, Some(evaluation));
}
