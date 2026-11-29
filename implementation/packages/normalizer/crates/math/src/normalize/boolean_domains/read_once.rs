//! At n-1 binary operations, a function with n essential inputs must use
//! each exactly once. Its root partitions the coordinates into two disjoint
//! sets. Enumerate those partitions, not unrelated functions of the same cost.
use super::{b, Expr, Guards, Op, Truth};
use num_traits::Zero;
type Pair = [Option<Expr>; 2];

use super::partition::{offsets, split_gate};

fn packed(bits: &[bool]) -> Truth {
    let mut result = Truth::zero();
    for (i, &value) in bits.iter().enumerate() {
        result.set_bit(i as u64, value);
    }
    result
}

impl Guards<'_> {
    pub(super) fn exact_leaf_bound(
        &mut self,
        active: &Truth,
        wanted: &Truth,
        support: usize,
    ) -> Option<Option<Expr>> {
        let positive = offsets(support);
        let missing = offsets(((1usize << self.axes.len()) - 1) ^ support);
        let mut table = Truth::zero();
        for (i, &a) in positive.iter().enumerate() {
            let mut observed = None;
            for b in &missing {
                let row = (a | b) as u64;
                if !active.bit(row) {
                    continue;
                }
                let yes = wanted.bit(row);
                if observed.is_some_and(|old| old != yes) {
                    return Some(None);
                }
                observed = Some(yes);
            }
            // A don't-care completion may have a cheaper representative.
            // Let the caller perform its unrestricted bounded search.
            if observed? {
                table.set_bit(i as u64, true);
            }
        }
        self.disjoint(support, &table).map(|pair| pair[0].clone())
    }

    fn disjoint(&mut self, axes: usize, table: &Truth) -> Option<Pair> {
        let key = (axes, table.clone());
        if let Some(pair) = self.disjoint_cache.get(&key) {
            return Some(pair.clone());
        }
        let count = axes.count_ones();
        let mut best: Pair = [None, None];
        if count == 1 {
            let mask = &self.axes[axes.trailing_zeros() as usize];
            let name = self.layers[0].iter().find(|(t, _)| t == mask)?.1.clone();
            best[usize::from(table.bit(0))] = Some(name);
        } else {
            let compressed = (1usize << count) - 1;
            let original = offsets(axes);
            // One orientation per unordered partition; both possible output
            // polarities of each child are considered below.
            for left in (1..compressed).step_by(2) {
                let arows = offsets(left);
                let brows = offsets(compressed ^ left);
                if !super::super::require_candidate_budget(
                    (arows.len() * brows.len()).div_ceil(64),
                    count as usize,
                ) {
                    return None;
                }
                let Some((a, right, mask)) = split_gate(|i| table.bit(i as u64), &arows, &brows)
                else {
                    continue;
                };
                let l = self.disjoint(original[left], &packed(&a))?;
                let r = self.disjoint(original[compressed ^ left], &packed(&right))?;
                for (i, x) in l.iter().enumerate() {
                    for (j, y) in r.iter().enumerate() {
                        let (Some(x), Some(y)) = (x, y) else {
                            continue;
                        };
                        let m = if i == 0 { 10 } else { 5 };
                        let n = if j == 0 { 12 } else { 3 };
                        for (op, v) in [
                            (Op::And, m & n),
                            (Op::Or, m | n),
                            (Op::Ne, m ^ n),
                            (Op::Eq, 15 ^ (m ^ n)),
                        ] {
                            if v != mask && v != 15 ^ mask {
                                continue;
                            }
                            let (x, y) = if crate::canonical_order_compare(x, y, self.sort).is_gt()
                            {
                                (y, x)
                            } else {
                                (x, y)
                            };
                            let candidate = b::binop_public(op, x.clone(), y.clone());
                            let slot = &mut best[usize::from(v != mask)];
                            if slot.as_ref().is_none_or(|old| {
                                crate::canonical_order_compare(&candidate, old, self.sort).is_lt()
                            }) {
                                *slot = Some(candidate);
                            }
                        }
                    }
                }
            }
        }
        for expr in best.iter_mut().flatten() {
            *expr = crate::normalize_with(expr.clone(), self.sort);
        }
        self.disjoint_cache.insert(key, best.clone());
        Some(best)
    }
}
