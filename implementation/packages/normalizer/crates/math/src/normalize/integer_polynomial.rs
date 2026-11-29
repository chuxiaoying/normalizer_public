//! Ring laws for already acquired, total mathematical integers (MA-01).
//! Keep products factored for the first candidate. A temporary distributed
//! form can expose cancellations, but is never published at a higher cost.
pub(super) mod comparison;
mod direction;
pub(super) mod factor_sign;
mod periodic;
mod quadratic;
mod quadratic_factors;
pub(super) mod remainder;
pub(super) mod residues;
mod separable;
mod univariate;
use super::integer_ac::total_with_temporals;
use crate::{
    builder as b, canonical_order_compare, BinOpKind as B, Expr, SortContext, UnaryOpKind,
};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::collections::{HashMap, HashSet};

type Factors = Vec<Expr>;
type Terms = HashMap<Factors, BigInt>;

fn accumulate(terms: &mut Terms, factors: Factors, coefficient: BigInt) {
    use std::collections::hash_map::Entry;
    if coefficient.is_zero() {
        return;
    }
    match terms.entry(factors) {
        Entry::Vacant(entry) => {
            entry.insert(coefficient);
        }
        Entry::Occupied(mut entry) => {
            *entry.get_mut() += coefficient;
            if entry.get().is_zero() {
                entry.remove();
            }
        }
    }
}

fn collect(value: &Expr, distribute: bool, ctx: &dyn SortContext) -> Option<Terms> {
    collect_with(value, distribute, ctx, super::require_candidate_budget)
}

fn collect_for_proof(value: &Expr, distribute: bool, ctx: &dyn SortContext) -> Option<Terms> {
    collect_with(value, distribute, ctx, super::consume_proof_budget)
}

fn collect_with(
    value: &Expr,
    distribute: bool,
    ctx: &dyn SortContext,
    charge: fn(usize, usize) -> bool,
) -> Option<Terms> {
    if let Some(n) = value.as_lit().and_then(crate::Lit::as_integer) {
        let mut terms = Terms::new();
        accumulate(&mut terms, vec![], n);
        return Some(terms);
    }
    if let Some((UnaryOpKind::Neg, operand)) = value.as_unary_op() {
        let mut terms = collect_with(operand, distribute, ctx, charge)?;
        for n in terms.values_mut() {
            *n = -&*n;
        }
        return Some(terms);
    }
    match value.as_binop() {
        Some((op @ (B::Add | B::Sub), left, right)) => {
            let mut terms = collect_with(left, distribute, ctx, charge)?;
            for (factors, n) in collect_with(right, distribute, ctx, charge)? {
                accumulate(&mut terms, factors, if op == B::Add { n } else { -n });
            }
            Some(terms)
        }
        Some((B::Mul, left, right)) => {
            let operand = |v: &Expr| {
                if !distribute && matches!(v.as_binop(), Some((B::Add | B::Sub, _, _))) {
                    Some(Terms::from([(vec![v.clone()], BigInt::one())]))
                } else {
                    collect_with(v, distribute, ctx, charge)
                }
            };
            let left = operand(left)?;
            let right = operand(right)?;
            let mut terms = Terms::new();
            for (a, k) in &left {
                for (b, n) in &right {
                    let work = 1 + a.len() + b.len();
                    if !charge(work, work) {
                        return None;
                    }
                    let mut factors = a.clone();
                    factors.extend_from_slice(b);
                    factors.sort_by(|a, b| canonical_order_compare(a, b, ctx));
                    accumulate(&mut terms, factors, k * n);
                }
            }
            Some(terms)
        }
        _ => Some(Terms::from([(vec![value.clone()], BigInt::one())])),
    }
}

fn product(factors: Factors, n: BigInt) -> Expr {
    let Some(body) = factors.into_iter().reduce(b::mul) else {
        return b::lit_integer(n);
    };
    if n.is_one() {
        body
    } else if n == -BigInt::one() {
        b::neg(body)
    } else {
        b::mul(body, b::lit_integer(n))
    }
}

fn sum(terms: Terms, ctx: &dyn SortContext) -> Expr {
    let mut signed: Vec<_> = terms.into_iter().filter(|(_, n)| !n.is_zero()).collect();
    // Start with a positive term when possible so that a-b needs no unary minus.
    signed.sort_by(|(a, n), (b, m)| {
        n.is_negative().cmp(&m.is_negative()).then_with(|| {
            a.iter()
                .zip(b)
                .map(|(a, b)| canonical_order_compare(a, b, ctx))
                .find(|order| !order.is_eq())
                .unwrap_or_else(|| a.len().cmp(&b.len()))
        })
    });
    let mut iter = signed.into_iter();
    let Some((factors, n)) = iter.next() else {
        return b::lit_int(0);
    };
    iter.fold(product(factors, n), |s, (factors, n)| {
        if n.is_negative() {
            b::sub(s, product(factors, -n))
        } else {
            b::add(s, product(factors, n))
        }
    })
}

fn factor(mut terms: Terms, ctx: &dyn SortContext) -> Option<Expr> {
    let work = terms.keys().map(|factors| factors.len() + 1).sum::<usize>();
    if !super::require_candidate_budget(work, work) {
        return None;
    }
    let mut frequency = HashMap::<Expr, usize>::new();
    for factors in terms.keys() {
        let mut previous = None;
        for x in factors {
            if previous != Some(x) {
                *frequency.entry(x.clone()).or_default() += 1;
            }
            previous = Some(x);
        }
    }
    let shared = frequency
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .max_by(|(x, a), (y, b)| a.cmp(b).then_with(|| canonical_order_compare(y, x, ctx)));
    let Some((shared, _)) = shared else {
        // An extracted numeric coefficient only saves multiplications if
        // at least two terms lose theirs. Include any other divisible terms.
        let mut counts = HashMap::<BigInt, usize>::new();
        for n in terms.values() {
            if n.abs() > BigInt::one() {
                *counts.entry(n.abs()).or_default() += 1;
            }
        }
        let coefficient = counts
            .into_iter()
            .filter(|(_, count)| *count >= 2)
            .max_by(|(x, a), (y, b)| a.cmp(b).then_with(|| y.cmp(x)));
        let Some((k, _)) = coefficient else {
            return Some(sum(terms, ctx));
        };
        let mut reduced = Terms::new();
        terms.retain(|factors, n| {
            if (&*n % &k).is_zero() {
                reduced.insert(factors.clone(), &*n / &k);
                false
            } else {
                true
            }
        });
        let scaled = b::mul(b::lit_integer(k), factor(reduced, ctx)?);
        return if terms.is_empty() {
            Some(scaled)
        } else {
            Some(b::add(factor(terms, ctx)?, scaled))
        };
    };

    let mut reduced = Terms::new();
    terms.retain(|factors, n| {
        let Some(i) = factors.iter().position(|x| x == &shared) else {
            return true;
        };
        let mut rest = factors.clone();
        rest.remove(i);
        reduced.insert(rest, n.clone());
        false
    });
    let group = b::mul(shared, factor(reduced, ctx)?);
    if terms.is_empty() {
        return Some(group);
    }
    Some(b::add(factor(terms, ctx)?, group))
}

// In a read-once product of sums over disjoint variables, distribution
// creates distinct monomials. It cannot expose like terms to collect.
// Repeated literal offsets may interact even with disjoint symbols.
fn expansion_can_collect(value: &Expr) -> bool {
    let mut symbols = HashSet::new();
    let mut literal = false;
    let mut overlap = false;
    value.walk_pruned(&mut |node| {
        if overlap {
            return false;
        }
        if node.as_binop().is_some() || node.as_unary_op().is_some() {
            return true;
        }
        if node.as_lit().is_some() {
            overlap = literal;
            literal = true;
        } else {
            overlap = !symbols.insert(node.clone());
        }
        false
    });
    overlap
}

pub(super) fn simplify(expr: &Expr, ctx: &dyn SortContext) -> Expr {
    if !(matches!(expr.as_binop(), Some((B::Add | B::Sub, _, _)))
        || matches!(expr.as_unary_op(), Some((UnaryOpKind::Neg, _))))
        || (expr.as_binop().is_some() && expr.size() <= 3)
        || !total_with_temporals(expr, ctx)
        || !crate::canonical_order::comparison_operands_are_bound(expr, ctx)
    {
        return expr.clone();
    }

    let mut best = expr.clone();
    let mut consider = |candidate: Expr| {
        // In this binary integer fragment each application costs one operation.
        // Require a strict improvement over the input. For competing improvements
        // the shared comparator also breaks ties independently of source order.
        if crate::canonical_order::canonical_cost_compare(&candidate, expr, ctx).is_lt()
            && crate::canonical_order_compare(&candidate, &best, ctx).is_lt()
        {
            best = candidate;
        }
    };
    let Some(terms) = collect(expr, false, ctx) else {
        return expr.clone();
    };
    let needs_distribution = terms
        .keys()
        .flatten()
        .any(|x| matches!(x.as_binop(), Some((B::Add | B::Sub, _, _))));
    consider(sum(terms.clone(), ctx));
    if let Some(candidate) = factor(terms, ctx) {
        consider(candidate);
    }
    if needs_distribution && expansion_can_collect(expr) {
        if let Some(expanded) = collect(expr, true, ctx) {
            consider(sum(expanded.clone(), ctx));
            if let Some(candidate) = factor(expanded, ctx) {
                consider(candidate);
            }
        }
    }
    best
}
