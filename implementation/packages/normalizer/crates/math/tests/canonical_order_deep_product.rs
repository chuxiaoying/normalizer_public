use std::collections::BTreeMap;

use math::{builder, canonical_order_key, ScalarSymbolType, SortContext};

struct SlotsOnly(BTreeMap<u64, usize>);
impl SortContext for SlotsOnly {
    fn choice_slots(&self) -> Option<&BTreeMap<u64, usize>> {
        Some(&self.0)
    }
}

#[test]
fn deep_integer_product_gets_a_scoped_key_without_exhausting_the_stack() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut value = builder::param("a", ScalarSymbolType::Integer);
            for _ in 0..5000 {
                value = builder::mul(value, builder::param("b", ScalarSymbolType::Integer));
            }
            let context = SlotsOnly(BTreeMap::new());
            let key = canonical_order_key(&value, &context);
            assert!(key == canonical_order_key(&value, &context));
            drop(key);
            drop(value);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn binary_key_keeps_operand_order_and_structural_equality() {
    let a = builder::param("a", ScalarSymbolType::Integer);
    let b = builder::param("b", ScalarSymbolType::Integer);
    let left = builder::mul(a.clone(), b.clone());
    let same = builder::mul(a.clone(), b.clone());
    let reversed = builder::mul(b, a);
    let context = SlotsOnly(BTreeMap::new());
    let left_key = canonical_order_key(&left, &context);
    assert!(left_key == canonical_order_key(&same, &context));
    assert!(left_key != canonical_order_key(&reversed, &context));
}

#[test]
fn deep_unary_chain_gets_a_key_without_exhausting_the_stack() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut value = builder::param("a", ScalarSymbolType::Integer);
            for _ in 0..900 {
                value = builder::neg(value);
            }
            let context = SlotsOnly(BTreeMap::new());
            drop(canonical_order_key(&value, &context));
            drop(value);
        })
        .unwrap()
        .join()
        .unwrap();
}
