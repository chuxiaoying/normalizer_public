use math::domains::{decimal, relation::TableSource};
use math::{builder as b, let_arithmetic_needs_swap, DefaultSortContext, Expr, ScalarSymbolType};

fn rounded_sum_swaps(condition: Expr) -> [bool; 2] {
    let scale = b::case_when(vec![(condition, b::lit_int(1))], b::lit_int(0));
    let amount = decimal::literal(12345.into(), 2);
    let rounded = decimal::round_at(amount, scale, decimal::Mode::HalfUp);
    let offset = b::lit_int(7);
    let sums = [
        b::add(rounded.clone(), offset.clone()),
        b::add(offset, rounded.clone()),
    ];
    let bindings = std::slice::from_ref(&rounded);
    sums.map(|sum| let_arithmetic_needs_swap(&sum, bindings, &DefaultSortContext))
}

#[test]
fn let_order_preserves_both_operand_orders_when_round_scale_can_observe_sql_unknown() {
    let bill = TableSource {
        name: "bill".into(),
        snapshot: None,
    };
    let memo = b::sql_column("row", bill, 0, "memo", "text?");
    let nullable = b::eq(memo.clone(), b::lit_str("ready"));
    assert_eq!(rounded_sum_swaps(nullable), [false, false]);

    // IS NOT NULL has a Boolean result even when the column is nullable.
    let [left, right] = rounded_sum_swaps(b::ne(memo, b::lit_null()));
    assert_ne!(left, right);

    // With a total scale condition the two spellings share one canonical order.
    let [left, right] = rounded_sum_swaps(b::param("enabled", ScalarSymbolType::Boolean));
    assert_ne!(left, right);
}

#[test]
fn a_decimal_choice_needs_numeric_results_and_a_total_domain_to_order_its_sum() {
    let base = b::param("balance", ScalarSymbolType::ExactDecimal);
    let fee = b::param("fee", ScalarSymbolType::ExactDecimal);
    let enabled = b::param("enabled", ScalarSymbolType::Boolean);
    let fallback = decimal::literal(5.into(), 1);
    let swaps = |choice: Expr| {
        let sums = [
            b::add(base.clone(), choice.clone()),
            b::add(choice.clone(), base.clone()),
        ];
        sums.map(|sum| {
            let_arithmetic_needs_swap(&sum, std::slice::from_ref(&choice), &DefaultSortContext)
        })
    };
    let total = b::case_when(vec![(enabled.clone(), fee.clone())], fallback.clone());
    let [left, right] = swaps(total);
    assert_ne!(left, right);

    let partial = b::normal_return_case_when(vec![], (enabled.clone(), fee.clone()));
    assert_eq!(swaps(partial), [false, false]);
    let nullable = b::case_when(vec![(enabled, fee.clone())], b::lit_null());
    assert_eq!(swaps(nullable), [false, false]);

    let bill = TableSource {
        name: "bill".into(),
        snapshot: None,
    };
    let memo = b::sql_column("row", bill, 0, "memo", "text?");
    let unknown = b::eq(memo, b::lit_str("ready"));
    let observable = b::case_when(vec![(unknown, fee)], fallback);
    assert_eq!(swaps(observable), [false, false]);
}
