use std::collections::BTreeMap;

use math::{builder, canonical_order_key, DefaultSortContext, SortContext};

struct SlotsOnly(BTreeMap<u64, usize>);

impl SortContext for SlotsOnly {
    fn choice_slots(&self) -> Option<&BTreeMap<u64, usize>> {
        Some(&self.0)
    }
}

#[test]
fn choice_slots_without_temporal_aliases_do_not_share_the_default_key() {
    let value = builder::integer_temporal_result(12);
    let slots = SlotsOnly(BTreeMap::from([(12, 0)]));
    let default_key = canonical_order_key(&value, &DefaultSortContext);
    let slot_key = canonical_order_key(&value, &slots);
    assert!(default_key != slot_key, "the lexical slot must remain in the canonical key");
    assert!(canonical_order_key(&value, &DefaultSortContext) == default_key);
    assert!(canonical_order_key(&value, &slots) == slot_key);
}
