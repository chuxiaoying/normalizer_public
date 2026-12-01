use math::builder::{add, lit_int, lt, mul, row_value};
use math::domains::relation::positional::integer_polynomial;

#[test]
fn positional_polynomial_rejects_non_arithmetic_and_cubic_rows() {
    let row = row_value("i");
    let plus_one = add(row.clone(), lit_int(1));
    let quadratic = mul(plus_one.clone(), plus_one);
    assert_eq!(
        integer_polynomial(&quadratic, "i"),
        Some([lit_int(1), lit_int(2), lit_int(1)])
    );

    let comparison = lt(row.clone(), lit_int(3));
    assert_eq!(integer_polynomial(&comparison, "i"), None);

    let cubic = mul(mul(row.clone(), row.clone()), row);
    assert_eq!(integer_polynomial(&cubic, "i"), None);
}
