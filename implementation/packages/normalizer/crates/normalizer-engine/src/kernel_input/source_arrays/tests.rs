use super::{ConcreteLocalArray, LocalIntArray};
use math::builder::{heap_ref, param};
use math::ScalarSymbolType;

#[test]
fn selected_or_unreachable_arrays_do_not_expose_a_concrete_identity() {
    let left = LocalIntArray::Concrete(ConcreteLocalArray::Zeroed {
        length: 2,
        identity: 11,
    });
    let right = LocalIntArray::Concrete(ConcreteLocalArray::Zeroed {
        length: 2,
        identity: 12,
    });
    assert_eq!(left.concrete().unwrap().reference(), heap_ref(11));
    assert_eq!(right.concrete().unwrap().reference(), heap_ref(12));

    let selected =
        LocalIntArray::select_symbolic(param("choose", ScalarSymbolType::Boolean), left, right);
    assert!(selected.concrete().is_none());
    assert!(LocalIntArray::Unreachable.concrete().is_none());
}
