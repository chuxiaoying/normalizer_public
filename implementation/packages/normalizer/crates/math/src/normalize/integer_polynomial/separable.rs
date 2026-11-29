//! Exact extrema of a sum of univariate integer polynomials. Forward
//! differences locate lattice minima, including ties between consecutive
//! integers. A bounded equality can also be disproved by adding the
//! attainable nonnegative offsets of the individual coordinates.
use super::super::{consume_proof_budget, integer_ranges::render_partition};
use super::univariate::{evaluate, sign_cells};
use super::Terms;
use crate::{builder as b, BinOpKind as Op, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::collections::{BTreeSet, HashMap};

fn minimum(p: &[BigInt]) -> Option<BigInt> {
    // Translate p(t) to p(t+1) by Horner shifts and subtract p(t).
    let degree = p.len() - 1;
    if !consume_proof_budget(degree.saturating_mul(degree), degree) {
        return None;
    }
    let mut diff = p.to_vec();
    for i in (0..degree).rev() {
        for j in i..degree {
            let (a, b) = diff.split_at_mut(j + 1);
            a[j] += &b[0];
        }
    }
    diff.pop();
    for (d, c) in diff.iter_mut().zip(p) {
        *d -= c;
    }
    let descent = sign_cells(diff, Op::Lt)?;
    // The even positive leading term makes the left tail descend and the
    // right tail ascend. Every minimum is reached at the end of a descent.
    descent
        .into_iter()
        .filter(|s| s.truth)
        .filter_map(|s| s.high)
        .map(|end| evaluate(p, &(end + 1)))
        .min()
}

fn attainable(components: &[(Expr, Vec<BigInt>)], target: &BigInt) -> Option<bool> {
    let mut sums = BTreeSet::from([BigInt::zero()]);
    for (_, p) in components {
        let mut bounded = p.clone();
        bounded[0] -= target;
        let parts = sign_cells(bounded, Op::Le)?;
        let mut values = BTreeSet::new();
        for part in parts.into_iter().filter(|s| s.truth) {
            let (mut x, hi) = (part.low?, part.high?);
            let count = (&hi - &x + BigInt::one()).to_usize()?;
            if !consume_proof_budget(count.saturating_mul(p.len()), p.len()) {
                return None;
            }
            while x <= hi {
                values.insert(evaluate(p, &x));
                x += 1;
            }
        }
        if !consume_proof_budget(sums.len().saturating_mul(values.len()), p.len()) {
            return None;
        }
        let mut next = BTreeSet::new();
        for a in &sums {
            for b in &values {
                let v = a + b;
                if &v > target {
                    break;
                }
                next.insert(v);
            }
        }
        sums = next;
    }
    Some(sums.contains(target))
}

pub(super) fn guard(terms: &Terms, mut op: Op, ctx: &dyn SortContext) -> Option<Expr> {
    let mut grouped = HashMap::<Expr, Vec<BigInt>>::new();
    let mut offset = BigInt::zero();
    for (m, k) in terms {
        let Some(subject) = m.first() else {
            offset = k.clone();
            continue;
        };
        if m.last() != Some(subject) {
            return None;
        }
        let p = grouped.entry(subject.clone()).or_default();
        if p.len() <= m.len() {
            p.resize(m.len() + 1, BigInt::zero());
        }
        p[m.len()] = k.clone();
    }
    if grouped.len() < 2 {
        return None;
    }
    let mut components: Vec<_> = grouped.into_iter().collect();
    components.sort_by(|(a, _), (b, _)| crate::canonical_order_compare(a, b, ctx));
    let negative = components.first()?.1.last()?.is_negative();
    if components
        .iter()
        .any(|(_, p)| p.len() % 2 == 0 || p.last().is_none_or(|c| c.is_negative() != negative))
    {
        return None;
    }
    if negative {
        op = op.swapped_comparison()?;
        offset = -offset;
        for (_, p) in &mut components {
            for c in p {
                *c = -std::mem::take(c);
            }
        }
    }
    for (_, p) in &mut components {
        let min = minimum(p)?;
        p[0] -= &min;
        offset += min;
    }
    let test = op.comparison_test::<BigInt>()?;
    let at_min = test(&offset, &BigInt::zero());
    if offset.is_negative() {
        if !matches!(op, Op::Eq | Op::Ne) {
            return None;
        }
        let impossible = match attainable(&components, &(-offset)) {
            Some(reachable) => !reachable,
            None => super::residues::local_obstruction(terms, ctx),
        };
        return impossible.then(|| b::lit_bool(op == Op::Ne));
    }
    let above = test(&(offset + 1), &BigInt::zero());
    if above == at_min {
        return Some(b::lit_bool(above));
    }
    let mut zeros = Vec::new();
    for (v, p) in components {
        zeros.push(render_partition(&v, &sign_cells(p, Op::Eq)?, ctx)?);
    }
    let minimal = zeros.into_iter().reduce(b::and)?;
    Some(crate::normalize_with(
        if at_min { minimal } else { b::not(minimal) },
        ctx,
    ))
}
