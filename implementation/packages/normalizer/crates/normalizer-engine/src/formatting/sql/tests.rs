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
