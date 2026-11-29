//! On a conjunction's true path, the sign of a witnessed factor can
//! reduce a comparison on its product. Exact polynomial division certifies
//! the factor even when multiplication was distributed across both sides.
use super::{accumulate, collect_for_proof, sum, total_with_temporals, Terms};
use crate::{builder as b, canonical_order_compare, BinOpKind as Op, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::cmp::Ordering;

fn monomial_order(a: &[Expr], b: &[Expr], ctx: &dyn SortContext) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| {
        a.iter()
            .zip(b)
            .map(|(x, y)| canonical_order_compare(x, y, ctx))
            .find(|c| !c.is_eq())
            .unwrap_or(Ordering::Equal)
    })
}

fn divide_monomial(product: &[Expr], divisor: &[Expr], ctx: &dyn SortContext) -> Option<Vec<Expr>> {
    let mut factors = divisor.iter().peekable();
    let mut quotient = Vec::new();
    for factor in product {
        match factors
            .peek()
            .map(|next| canonical_order_compare(factor, next, ctx))
        {
            Some(Ordering::Equal) if Some(&factor) == factors.peek() => {
                factors.next();
            }
            Some(Ordering::Greater | Ordering::Equal) => return None,
            _ => quotient.push(factor.clone()),
        }
    }
    factors.next().is_none().then_some(quotient)
}

pub(super) fn quotient(dividend: &Terms, divisor: &Terms, ctx: &dyn SortContext) -> Option<Terms> {
    let leading = |terms: &Terms| {
        terms
            .keys()
            .max_by(|a, b| monomial_order(a, b, ctx))
            .cloned()
    };
    let head = leading(divisor)?;
    if head.is_empty() {
        return None;
    }
    let leading_coefficient = &divisor[&head];
    let mut rest = dividend.clone();
    let mut result = Terms::new();
    while let Some(m) = leading(&rest) {
        let work = rest
            .len()
            .saturating_add(divisor.len())
            .saturating_mul(m.len() + 1);
        if !super::super::consume_proof_budget(work, dividend.len()) {
            return None;
        }
        let body = divide_monomial(&m, &head, ctx)?;
        let k = &rest[&m];
        if !(k % leading_coefficient).is_zero() {
            return None;
        }
        let scale = k / leading_coefficient;
        for (factors, coefficient) in divisor {
            let mut key = body.clone();
            key.extend_from_slice(factors);
            key.sort_by(|a, b| canonical_order_compare(a, b, ctx));
            accumulate(&mut rest, key, -(&scale * coefficient));
        }
        result.insert(body, scale);
    }
    Some(result)
}

// A factor with one or more possible signs may be removed if the product
// test agrees for every such sign at each possible sign of the quotient.
fn residual(product: Op, factor: Op) -> Option<[bool; 3]> {
    let allows = factor.comparison_test::<i8>()?;
    let test = product.comparison_test::<i8>()?;
    let mut answers = [false; 3];
    for (i, q) in [-1, 0, 1].into_iter().enumerate() {
        let mut values = [-1, 0, 1]
            .into_iter()
            .filter(|f| allows(f, &0))
            .map(|f| test(&(f * q), &0));
        let first = values.next()?;
        if values.any(|v| v != first) {
            return None;
        }
        answers[i] = first;
    }
    Some(answers)
}

fn test_quotient(terms: Terms, truth: [bool; 3], ctx: &dyn SortContext) -> Expr {
    let op = match truth {
        [false, false, false] => return b::lit_bool(false),
        [true, true, true] => return b::lit_bool(true),
        [true, false, false] => Op::Lt,
        [true, true, false] => Op::Le,
        [false, true, false] => Op::Eq,
        [true, false, true] => Op::Ne,
        [false, false, true] => Op::Gt,
        [false, true, true] => Op::Ge,
    };
    let (pos, neg): (Terms, Terms) = terms.into_iter().partition(|(_, k)| k.is_positive());
    let neg = neg.into_iter().map(|(m, k)| (m, -k)).collect();
    crate::normalize_with(b::binop_public(op, sum(pos, ctx), sum(neg, ctx)), ctx)
}

pub(super) fn primitive(terms: &mut Terms) {
    let content = terms
        .values()
        .fold(BigInt::zero(), super::super::integer_equations::gcd);
    if content > BigInt::one() {
        for k in terms.values_mut() {
            *k /= &content;
        }
    }
}

fn presentations(g: &Expr, ctx: &dyn SortContext) -> Vec<(Op, Terms)> {
    let Some((op, l, r)) = g.as_binop() else {
        return vec![];
    };
    if op.comparison().is_none()
        || !total_with_temporals(l, ctx)
        || !total_with_temporals(r, ctx)
        || !crate::canonical_order::comparison_operands_are_bound(g, ctx)
    {
        return vec![];
    }
    let Some(mut terms) = collect_for_proof(&b::sub(l.clone(), r.clone()), true, ctx) else {
        return vec![];
    };
    primitive(&mut terms);
    // Open and closed descriptions of an integer half-line have adjacent
    // endpoints. Either can expose an exact factor.
    let shift = match op {
        Op::Lt => Some((Op::Le, 1)),
        Op::Le => Some((Op::Lt, -1)),
        Op::Gt => Some((Op::Ge, -1)),
        Op::Ge => Some((Op::Gt, 1)),
        _ => None,
    };
    let alternative = shift.map(|(op, k)| {
        let mut shifted = terms.clone();
        accumulate(&mut shifted, vec![], BigInt::from(k));
        primitive(&mut shifted);
        (op, shifted)
    });
    std::iter::once((op, terms)).chain(alternative).collect()
}

pub(in super::super) fn simplify(guards: &[Expr], ctx: &dyn SortContext) -> Option<Expr> {
    let has_non_linear = guards
        .iter()
        .any(|g| super::comparison::difference(g, ctx).is_some());
    let equal_and_unequal = [Op::Eq, Op::Ne].into_iter().all(|op| {
        guards
            .iter()
            .any(|g| g.as_binop().is_some_and(|(kind, _, _)| kind == op))
    });
    if !has_non_linear && !equal_and_unequal {
        return None;
    }
    let polynomials: Vec<_> = guards.iter().map(|g| presentations(g, ctx)).collect();
    let mut best = None;
    for (i, targets) in polynomials.iter().enumerate() {
        for (product, dividend) in targets {
            if dividend.keys().all(|m| m.len() < 2)
                && !(equal_and_unequal && matches!(product, Op::Eq | Op::Ne))
            {
                continue;
            }
            for (_, facts) in polynomials.iter().enumerate().filter(|(j, _)| *j != i) {
                for (factor, divisor) in facts {
                    let Some(test) = residual(*product, *factor) else {
                        continue;
                    };
                    let Some(q) = quotient(dividend, divisor, ctx) else {
                        continue;
                    };
                    let reduced = test_quotient(q, test, ctx);
                    if !crate::canonical_order::canonical_cost_compare(&reduced, &guards[i], ctx)
                        .is_lt()
                    {
                        continue;
                    }
                    let mut next = guards.to_vec();
                    next[i] = reduced;
                    let value = super::super::logical_chain::rebuild_and(&next);
                    if best
                        .as_ref()
                        .is_none_or(|old| canonical_order_compare(&value, old, ctx).is_lt())
                    {
                        best = Some(value);
                    }
                }
            }
        }
    }
    best
}
