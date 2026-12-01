use math::domains::composite::{decimal_field, field, field_projection, input};
use math::Primitive;

#[test]
fn field_factories_keep_checked_arity_and_literal_name() {
    let record = input("offer");
    for (projection, expected) in [
        (field(record.clone(), "price", Primitive::Number), "price"),
        (decimal_field(record.clone(), "rate"), "rate"),
    ] {
        let (source, name, _) = field_projection(&projection).expect("field projection");
        assert!(source == &record);
        assert_eq!(name, expected);
    }
}
