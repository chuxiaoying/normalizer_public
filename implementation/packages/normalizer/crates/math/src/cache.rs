//! Bounded retention for the math kernel's pure memo tables.
use std::{collections::HashMap, hash::Hash};

pub(crate) const DEFAULT_KEY_LIMIT: usize = 100_000;

/// Apply the shared cache admission gate without preparing rejected entries.
/// A failed run can carry provisional expressions while reporting its original
/// error. Those expressions (or proofs based on them) are not reusable results.
pub(crate) fn with_entry_budget(weight: usize, insert: impl FnOnce()) {
    if !crate::normalize::active_budget_failed() && weight <= crate::profile::cache_entry_limit() {
        insert();
    }
}

pub(crate) fn insert_bounded<K: Eq + Hash + Clone, V>(
    cache: &mut HashMap<K, V>,
    key: K,
    value: V,
    limit: usize,
    category: &str,
) {
    // Every cache stores a pure result. Which keys are dropped cannot affect
    // the result of normalization, only whether a value must be recomputed.
    let before = cache.len();
    if before >= limit {
        let remove = (before / 2).max(1);
        let keys: Vec<K> = cache.keys().take(remove).cloned().collect();
        for key in keys {
            cache.remove(&key);
        }
        crate::profile::cache_eviction(category, before, remove, cache.len());
    }
    cache.insert(key, value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{builder as b, Expr};

    #[test]
    fn disjunction_cache_evicts_without_changing_retained_results() {
        let mut cache: HashMap<Vec<Expr>, Expr> = HashMap::new();
        let entries: Vec<_> = (0..5)
            .map(|n| {
                let left = b::eq(b::row_value("x"), b::lit_int(n));
                let right = b::eq(b::row_value("y"), b::lit_int(n));
                (vec![left.clone(), right.clone()], b::or(left, right))
            })
            .collect();

        for (key, value) in &entries[..4] {
            insert_bounded(
                &mut cache,
                key.clone(),
                value.clone(),
                4,
                "test_disjunction",
            );
        }
        assert_eq!(cache.len(), 4);
        insert_bounded(
            &mut cache,
            entries[4].0.clone(),
            entries[4].1.clone(),
            4,
            "test_disjunction",
        );

        assert_eq!(cache.len(), 3);
        assert_eq!(cache.get(&entries[4].0), Some(&entries[4].1));
        assert_eq!(
            entries[..4]
                .iter()
                .filter(|(key, _)| cache.contains_key(key))
                .count(),
            2
        );
        for (key, value) in &entries {
            if let Some(retained) = cache.get(key) {
                assert_eq!(retained, value);
            }
        }
    }
}
