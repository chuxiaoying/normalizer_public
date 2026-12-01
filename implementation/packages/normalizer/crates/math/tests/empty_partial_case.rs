#[test]
fn empty_partial_case_remains_a_partial_case() {
    let expr = math::builder::normal_return_case_when(
        vec![],
        (
            math::builder::lit_bool(false),
            math::builder::lit_integer(1),
        ),
    );
    let result = math::normalize(expr.clone());
    assert!(
        result == expr,
        "an unreachable normal return must not acquire a value"
    );
}
