//! Compare two total ring values by their difference. Terms can cancel on
//! opposite sides. A positive weighted sum of squares vanishes exactly when
//! every monomial contains a zero factor.
use super::{collect, expansion_can_collect, sum, total_with_temporals, Terms};
use crate::{builder as b, canonical_order_compare, BinOpKind as B, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};

use super::quadratic::SignedSquares;

fn monomial_squares(terms: &Terms) -> Option<SignedSquares> {
    let offset = terms.get(&vec![]).cloned().unwrap_or_default();
    let mut sign = None;
    let mut zeros = Vec::new();
    for (factors, weight) in terms {
        if factors.is_empty() || weight.is_zero() {
            continue;
        }
        if sign
            .replace(weight.is_positive())
            .is_some_and(|old| old != weight.is_positive())
        {
            return None;
        }
        if !factors.chunks_exact(2).remainder().is_empty()
            || factors.chunks_exact(2).any(|pair| pair[0] != pair[1])
        {
            return None;
        }
        let mut bases = factors.clone();
        bases.dedup();
        zeros.push(
            bases
                .into_iter()
                .map(|x| b::eq(x, b::lit_int(0)))
                .reduce(b::or)?,
        );
    }
    Some(SignedSquares {
        negative: sign == Some(false),
        offset,
        zeros,
    })
}

fn square_guard(terms: &Terms, mut op: B, ctx: &dyn SortContext) -> Option<Expr> {
    let SignedSquares {
        negative,
        mut offset,
        mut zeros,
    } = monomial_squares(terms).or_else(|| super::quadratic::decompose(terms, ctx))?;
    if negative {
        offset = -offset;
        op = op.swapped_comparison()?;
    }
    let test = op.comparison_test::<BigInt>()?;
    let at_zero = test(&offset, &BigInt::zero());
    if zeros.is_empty() {
        return Some(b::lit_bool(at_zero));
    }
    // For integer N>0, N+offset ranges above offset. Only use a truth
    // value known throughout that ray; equality can have an interior root.
    let at_positive = match op {
        B::Eq | B::Ne if offset >= BigInt::zero() => op == B::Ne,
        B::Gt | B::Ge | B::Lt | B::Le => {
            let first = test(&(offset + BigInt::one()), &BigInt::zero());
            if first != matches!(op, B::Gt | B::Ge) {
                return None;
            }
            first
        }
        _ => return None,
    };
    if at_zero == at_positive {
        return Some(b::lit_bool(at_zero));
    }
    zeros.sort_by(|a, b| canonical_order_compare(a, b, ctx));
    zeros.dedup();
    let zero = zeros.into_iter().reduce(b::and)?;
    // Price the proven zero locus after simplifying its linear equations
    // and Boolean complement. An unreduced proof can cost more than its answer.
    Some(crate::normalize_with(
        if at_zero { zero } else { b::not(zero) },
        ctx,
    ))
}

pub(super) fn difference(expr: &Expr, ctx: &dyn SortContext) -> Option<(B, Expr)> {
    let (op, l, r) = expr.as_binop()?;
    op.comparison()?;
    if ![l, r].iter().any(|e| {
        let mut nonlinear = false;
        e.walk_pruned(&mut |v| {
            if let Some((B::Mul, a, b)) = v.as_binop() {
                nonlinear |= a.as_lit().is_none() && b.as_lit().is_none();
            }
            !nonlinear
        });
        nonlinear
    }) || !total_with_temporals(l, ctx)
        || !total_with_temporals(r, ctx)
        || !crate::canonical_order::comparison_operands_are_bound(expr, ctx)
    {
        return None;
    }
    Some((op, b::sub(l.clone(), r.clone())))
}

// Obtain the truth cells even when printing them alone would cost more than
// the original guard. A surrounding condition may remove entire cells.
pub(in super::super) fn partition(
    expr: &Expr,
    ctx: &dyn SortContext,
) -> Option<(Expr, Vec<super::super::integer_ranges::Segment>)> {
    let (op, diff) = difference(expr, ctx)?;
    let terms = super::collect_for_proof(&diff, false, ctx)?;
    if let Some(cells) = super::univariate::partition(&terms, op, ctx) {
        return Some(cells);
    }
    if needs_expansion(&terms, &diff) {
        return super::univariate::partition(&super::collect_for_proof(&diff, true, ctx)?, op, ctx);
    }
    None
}

fn needs_expansion(terms: &Terms, diff: &Expr) -> bool {
    terms
        .keys()
        .flatten()
        .any(|x| matches!(x.as_binop(), Some((B::Add | B::Sub, _, _))))
        && expansion_can_collect(diff)
}

pub(in super::super) fn simplify(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    let (op, diff) = difference(expr, ctx)?;
    let mut best = expr.clone();
    let mut offer = |candidate: Expr| {
        if crate::canonical_order::canonical_cost_compare(&candidate, expr, ctx).is_lt()
            && canonical_order_compare(&candidate, &best, ctx).is_lt()
        {
            best = candidate;
        }
    };
    let mut terms = collect(&diff, false, ctx)?;
    let expand = needs_expansion(&terms, &diff);
    for pass in 0..=usize::from(expand) {
        if pass == 1 {
            terms = collect(&diff, true, ctx)?;
        }
        // Expanding overlapping factors preserves their shared coordinates. A
        // residue search over the independent placeholders could spend its
        // budget on combinations that the source inputs can never reach.
        if (!expand || pass == 1)
            && matches!(op, B::Eq | B::Ne)
            && super::residues::excludes(&terms, ctx)
        {
            return Some(b::lit_bool(op == B::Ne));
        }
        if let Some(candidate) = square_guard(&terms, op, ctx) {
            offer(candidate);
        }
        if let Some(candidate) =
            super::univariate::partition(&terms, op, ctx).and_then(|(subject, parts)| {
                super::super::integer_ranges::render_partition(&subject, &parts, ctx)
            })
        {
            offer(candidate);
        }
        if let Some(candidate) = super::quadratic_factors::zero_guard(&terms, op, ctx) {
            offer(candidate);
        }
        if let Some(candidate) = super::separable::guard(&terms, op, ctx) {
            offer(candidate);
        }
        let (pos, neg): (Terms, Terms) = terms
            .iter()
            .map(|(k, n)| (k.clone(), n.clone()))
            .partition(|(_, n)| n.is_positive());
        let neg = neg.into_iter().map(|(k, n)| (k, -n)).collect();
        offer(b::binop_public(op, sum(pos, ctx), sum(neg, ctx)));
    }
    (best != *expr).then_some(best)
}
