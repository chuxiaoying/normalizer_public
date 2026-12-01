use super::{protected_failure_prefix, FormatCtx};
use math::builder::{
    case_when, eq, external_completion, lit_bool, lit_str, not, param, sql_column,
};
use math::domains::{completion::is_throw, relation::TableSource};
use math::ScalarSymbolType;

#[test]
fn protected_prefix_preserves_earlier_stops_and_completion_guard() {
    let early = param("early", ScalarSymbolType::Boolean);
    let failure = is_throw(external_completion(1), "Unavailable");
    let normal = math::normalize(not(failure.clone()));
    let mut ctx = FormatCtx::new();
    ctx.bind_normal_completion(1, normal.clone());
    let guarded = case_when(vec![(early.clone(), lit_bool(false))], failure);

    assert_eq!(
        protected_failure_prefix(&guarded, None, &ctx),
        Some(vec![early, normal])
    );
}

#[test]
fn protected_prefix_rejects_sql_unknown_as_an_exhaustive_stop() {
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
    let unknown = eq(column, lit_str("ready"));
    let failure = is_throw(external_completion(1), "Unavailable");
    let mut ctx = FormatCtx::new();
    ctx.bind_normal_completion(1, math::normalize(not(failure.clone())));
    let guarded = case_when(vec![(unknown, lit_bool(false))], failure);

    assert_eq!(protected_failure_prefix(&guarded, None, &ctx), None);
}

#[test]
fn protected_prefix_cannot_observe_a_receipt_before_it_is_issued() {
    let issued = param("issued", ScalarSymbolType::Boolean);
    let failure = is_throw(external_completion(1), "Unavailable");
    let mut ctx = FormatCtx::new();
    ctx.business_receipt_guards.insert(1, issued);
    ctx.bind_normal_completion(1, math::normalize(not(failure.clone())));
    let guarded = case_when(vec![(failure.clone(), lit_bool(false))], lit_bool(true));

    assert_eq!(protected_failure_prefix(&guarded, None, &ctx), None);
    assert_eq!(protected_failure_prefix(&failure, None, &ctx), None);
}

#[test]
fn protected_prefix_does_not_equate_one_failure_with_multiple_failure_classes() {
    let receipt = external_completion(1);
    let unavailable = is_throw(receipt.clone(), "Unavailable");
    let invalid = is_throw(receipt, "Invalid");
    let mut ctx = FormatCtx::new();
    ctx.bind_normal_completion(
        1,
        math::normalize(not(math::builder::or(unavailable.clone(), invalid))),
    );

    assert_eq!(protected_failure_prefix(&unavailable, None, &ctx), None);
}

#[test]
fn false_guarded_failure_keeps_the_receipt_issuance_boundary() {
    use super::format_guarded_boolean;
    use math::{builder::and, BinOpKind};
    use std::collections::BTreeMap;

    let active = param("active", ScalarSymbolType::Boolean);
    let failure = is_throw(external_completion(1), "Unavailable");
    let value = and(failure, lit_bool(false));
    let mut ctx = FormatCtx::for_business(
        BTreeMap::from([("active".into(), "active".into())]),
        BTreeMap::new(),
        &BTreeMap::new(),
    );
    ctx.business_receipt_guards.insert(1, active.clone());
    ctx.e_renumber.insert(1, 0);
    let actual = format_guarded_boolean(BinOpKind::And, &active, &value, &mut ctx);
    assert_eq!(
        actual.as_deref(),
        Some(
            "CASE WHEN active THEN completion.is_throw($e_0, Unavailable) AND false ELSE false END"
        )
    );
}
