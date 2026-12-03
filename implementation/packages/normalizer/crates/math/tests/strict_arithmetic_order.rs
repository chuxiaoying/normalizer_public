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
    let nullable = b::eq(memo, b::lit_str("ready"));
    assert_eq!(rounded_sum_swaps(nullable), [false, false]);

    // With a total scale condition the two spellings share one canonical order.
    let [left, right] = rounded_sum_swaps(b::param("enabled", ScalarSymbolType::Boolean));
    assert_ne!(left, right);
}
