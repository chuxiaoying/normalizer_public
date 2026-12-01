use super::add_closed_integer_sum;
use math::builder::{add, lit_int, param};
use math::domains::relation::{relation_sum, RelationExpr};
use math::ScalarSymbolType;

#[test]
fn nested_sum_does_not_reassociate_an_unregistered_initializer_parameter() {
    let foreign = param("foreign", ScalarSymbolType::Integer);
    let initial = add(lit_int(2), foreign);
    let sum = relation_sum(RelationExpr::base("groups", "g"), lit_int(1));

    let actual = add_closed_integer_sum(initial.clone(), sum.clone(), |name| name == "base");
    assert_eq!(actual, add(initial, sum));
}

#[test]
fn nested_sum_does_not_treat_decimal_parameters_as_closed_integer_inputs() {
    let decimal = param("price", ScalarSymbolType::ExactDecimal);
    let initial = add(lit_int(2), decimal);
    let sum = relation_sum(RelationExpr::base("groups", "g"), lit_int(1));

    let actual = add_closed_integer_sum(initial.clone(), sum.clone(), |_| true);
    assert_eq!(actual, add(initial, sum));
}

#[test]
fn same_named_column_from_another_table_is_not_owned_by_this_table() {
    use super::owned_column_domain;
    use std::collections::BTreeMap;

    let columns = BTreeMap::from([("amount".into(), "number".into())]);
    assert_eq!(
        owned_column_domain(&columns, "invoices", ("invoices", "amount")),
        Some("number")
    );
    assert_eq!(
        owned_column_domain(&columns, "invoices", ("payments", "amount")),
        None
    );
    assert_eq!(
        owned_column_domain(&columns, "invoices", ("invoices", "missing")),
        None
    );
}
