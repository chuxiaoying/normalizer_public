//! Minimum-cost guard synthesis on a possibly partial truth table. For a
//! binary root enumerate its cheaper child, then solve the exact constraints
//! that child imposes on the other. Rows outside the active set are free.
use super::{b, Expr, Guards, Op, Truth};
use num_traits::Zero;

impl Guards<'_> {
    fn required_axes(&self, active: &Truth, wanted: &Truth) -> usize {
        let mut stride = 1;
        let mut essential = 0usize;
        while stride < self.all.bits() as usize {
            // Pairs distance stride apart must also be in the same coordinate
            // block. Variable masks retain exactly the low half of each block.
            let bit = stride.trailing_zeros() as usize;
            let input = &self.axes[bit];
            let both = active & (active >> stride) & (&self.all ^ input);
            if !((&both & wanted) ^ (&both & (wanted >> stride))).is_zero() {
                essential |= 1 << bit;
            }
            stride *= 2;
        }
        essential
    }

    pub(super) fn lower_bound(&self, active: &Truth, wanted: &Truth) -> usize {
        (self.required_axes(active, wanted).count_ones() as usize).saturating_sub(1)
    }

    fn offer(&self, best: &mut Option<Expr>, candidate: Expr) {
        let candidate = crate::normalize_with(candidate, self.sort);
        if best
            .as_ref()
            .is_none_or(|old| crate::canonical_order_compare(&candidate, old, self.sort).is_lt())
        {
            *best = Some(candidate);
        }
    }

    // Outer Option represents budget exhaustion. An empty inner Option is
    // a proof that no admitted formula fits this cost.
    fn bounded(&mut self, active: &Truth, wanted: &Truth, k: usize) -> Option<Option<Expr>> {
        let key = (active.clone(), wanted.clone(), k);
        if let Some(old) = self.bounded_cache.get(&key) {
            return Some(old.clone());
        }
        if !super::super::require_candidate_budget((active.bits() as usize).div_ceil(64).max(1), k)
        {
            return None;
        }
        let mut best = self.layers[0]
            .iter()
            .filter(|(t, _)| (t & active) == *wanted)
            .map(|(_, v)| v)
            .min_by(|a, b| crate::canonical_order_compare(a, b, self.sort))
            .cloned();
        let required = self.required_axes(active, wanted);
        let count = required.count_ones() as usize;
        if best.is_none() && k > 0 && count == k + 1 {
            if let Some(result) = self.exact_leaf_bound(active, wanted, required) {
                self.bounded_cache.insert(key, result.clone());
                return Some(result);
            }
        }
        if best.is_none() && k > 0 && count.saturating_sub(1) <= k {
            if let Some(inner) = self.bounded(active, &(active ^ wanted), k - 1)? {
                self.offer(&mut best, b::not(inner));
            }
            for i in 0..=(k - 1) / 2 {
                while self.layers.len() <= i {
                    self.expand(true)?;
                }
                let small = self.layers[i].clone();
                for (truth, left) in small {
                    let yes = &truth & active;
                    if yes.is_zero() || yes == *active {
                        continue;
                    }
                    let no = active ^ &yes;
                    for op in [Op::And, Op::Or, Op::Ne, Op::Eq] {
                        let (domain, target) = match op {
                            Op::And if (wanted & &no).is_zero() => (&yes, wanted.clone()),
                            Op::Or if (&yes & wanted) == yes => (&no, wanted ^ &yes),
                            Op::Ne => (active, wanted ^ &yes),
                            Op::Eq => (active, wanted ^ &no),
                            _ => continue,
                        };
                        if let Some(right) = self.bounded(domain, &target, k - i - 1)? {
                            let (l, r) = if crate::canonical_order_compare(&left, &right, self.sort)
                                .is_gt()
                            {
                                (right, left.clone())
                            } else {
                                (left.clone(), right)
                            };
                            self.offer(&mut best, b::binop_public(op, l, r));
                        }
                    }
                }
            }
        }
        self.bounded_cache.insert(key, best.clone());
        Some(best)
    }

    pub(super) fn guard_with_limit(
        &mut self,
        active: &Truth,
        desired: &Truth,
        cap: usize,
    ) -> Option<Option<Expr>> {
        if let Some(known) = self.restricted.get(&(active.clone(), desired.clone())) {
            return Some((super::guard_operations(known) <= cap).then(|| known.clone()));
        }
        for cost in self.lower_bound(active, desired)..=cap {
            if let Some(result) = self.bounded(active, desired, cost)? {
                self.restricted
                    .insert((active.clone(), desired.clone()), result.clone());
                return Some(Some(result));
            }
        }
        Some(None)
    }

    pub(super) fn targeted(&mut self, active: &Truth, desired: &Truth) -> Option<Expr> {
        let low = self.lower_bound(active, desired);
        for cost in low.. {
            if let Some(result) = self.bounded(active, desired, cost)? {
                return Some(result);
            }
        }
        None
    }
}
